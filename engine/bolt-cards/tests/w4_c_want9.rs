//! Push 4 core, lane want9: scripts in src/scripts/w4_c_want9.rs, the engine piece is
//! bolt-core/src/game/w4c_want9.rs. Every card is played at two and at four seats.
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

const SEATS: [usize; 2] = [2, 4];

fn fresh(n: usize, lands: usize) -> Game {
    let mut g = game_with(n, lands);
    g.multi_combat = n > 2;
    g
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library) // on top
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&l| g.types_of(l).land && ob(g, l).tapped)
        .count()
}

/// The turn after seat 0's turn 3 in which seat 0 is next active.
fn next_own(n: usize) -> u32 {
    3 + n as u32
}

/// Whether `viewer` keeps knowing which card `c` is, over some redeals of what they can't see.
fn knows(g: &Game, viewer: usize, c: ObjId) -> bool {
    (0..12).all(|seed| {
        let mut h = g.clone();
        h.determinize(viewer, seed);
        ob(&h, c).def == ob(g, c).def
    })
}

/// Ends choosing targets early.
fn stop(g: &Game) -> Action {
    let legal = g.legal_actions();
    let done = legal.into_iter().find(|a| !matches!(a, Action::Target(_)));
    done.expect("may stop choosing targets")
}

fn obj_target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

#[test]
fn every_want9_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_WANT9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn south_wind_avatar_gains_the_toughness_and_drains() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let avatar = put(&mut g, 0, "South Wind Avatar");
        assert!(g.keywords(avatar).has(Keywords::DEATHTOUCH));
        let mine = put(&mut g, 0, "Grizzly Bears");
        g.objects[mine.0 as usize].counters = 1; // 3/3 as it last existed
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, pick(vec![Target::Object(theirs)]));
        assert_eq!(life(&g), vec![40; n], "not one you control");
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, pick(vec![Target::Object(mine)]));
        let mut want = vec![39; n];
        want[0] = 43;
        assert_eq!(life(&g), want);
        let kill = hand(&mut g, 0, "Murder");
        cast_with(&mut g, kill, pick(vec![Target::Object(avatar)]));
        assert_eq!(life(&g), want, "another creature");
    }
}

#[test]
fn bloodline_recollector_is_prepared_after_three_deaths() {
    let name = "Bloodline Recollector // Ancestral Craving";
    for n in SEATS {
        for deaths in [2, 3] {
            let mut g = fresh(n, 5);
            for i in 0..deaths {
                put(&mut g, i % n, "Grizzly Bears");
            }
            let wrath = hand(&mut g, 0, "Day of Judgment");
            cast_with(&mut g, wrath, first);
            let r = put(&mut g, 0, name);
            assert!(!g.is_prepared(r));
            advance(&mut g, |g| {
                g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(0)
            });
            assert_eq!(g.is_prepared(r), deaths == 3);
            assert_eq!(can(&g, Action::CastOmen(r)), deaths == 3);
            if deaths == 2 {
                continue;
            }
            let (cards, q) = (hand_len(&g, n - 1), n - 1);
            act(&mut g, Action::CastOmen(r));
            run(&mut g, pick(vec![Target::Player(q)]));
            assert_eq!((hand_len(&g, q), g.players[q].life), (cards + 3, 37));
            assert!(!g.is_prepared(r) && at(&g, r) == Zone::Battlefield);
        }
    }
}

#[test]
fn bloodline_recollector_looks_at_each_end_step() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let r = put(&mut g, 0, "Bloodline Recollector // Ancestral Craving");
        turn_of(&mut g, 4, 1);
        assert!(!g.is_prepared(r));
        for _ in 0..3 {
            let bears = put(&mut g, 1, "Grizzly Bears");
            let kill = hand(&mut g, 1, "Lightning Bolt");
            cast_with(&mut g, kill, pick(vec![Target::Object(bears)]));
            assert_eq!(at(&g, bears), Zone::Graveyard);
        }
        advance(&mut g, |g| {
            g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        assert!(g.is_prepared(r), "an opponent's end step");
    }
}

#[test]
fn winter_trades_a_creature_or_planeswalker_for_one_of_each_opponents() {
    let name = "Winter, Tormented Loner";
    for n in SEATS {
        for walker in [false, true] {
            let mut g = fresh(n, 5);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let jace = put(&mut g, 0, "Jace Beleren");
            g.objects[jace.0 as usize].loyalty = 3;
            let ring = put(&mut g, 0, "Sol Ring");
            let theirs: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
            graveyard(&mut g, 0, "Lightning Bolt");
            graveyard(&mut g, 0, "Savannah Lions");
            graveyard(&mut g, 1, "Savannah Lions");
            let winter = hand(&mut g, 0, name);
            let mut no = g.clone();
            let paid = if walker { jace } else { bears };
            act(&mut g, Action::Cast(winter));
            run(&mut g, |g| {
                assert!(!can(g, Action::Pick(ring)), "a creature or planeswalker");
                let wanted = [Action::Pick(paid), Action::Yes];
                let yes = wanted.into_iter().find(|&a| can(g, a));
                yes.unwrap_or_else(|| first(g))
            });
            assert_eq!(at(&g, paid), Zone::Graveyard);
            for &t in &theirs {
                assert_eq!(at(&g, t), Zone::Graveyard, "each opponent");
            }
            assert_eq!(pt(&g, winter), (2, 3), "two such cards in your graveyard");
            cast_with(&mut no, winter, no_or_first);
            assert_eq!(at(&no, bears), Zone::Battlefield);
            assert!(theirs.iter().all(|&t| at(&no, t) == Zone::Battlefield));
            assert_eq!(pt(&no, winter), (1, 3));
        }
    }
}

#[test]
fn mathemagics_draws_two_to_the_x() {
    for n in SEATS {
        for (x, cards) in [(0, 1), (1, 2), (3, 8)] {
            let mut g = fresh(n, 5);
            let m = hand(&mut g, 0, "Mathemagics");
            let q = n - 1;
            let before = hand_len(&g, q);
            act(&mut g, Action::CastX(m, x));
            run(&mut g, pick(vec![Target::Player(q)]));
            assert_eq!(hand_len(&g, q), before + cards, "X is {x}");
        }
    }
}

#[test]
fn mathemagics_decks_a_player() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let m = hand(&mut g, 0, "Mathemagics");
        act(&mut g, Action::CastX(m, 11)); // 2048 cards
        let mut guard = 0;
        while !g.players[1].lost {
            guard += 1;
            assert!(guard < 20, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert!(g.players[1].lost, "drew from an empty library (CR 704.5b)");
        assert!(!g.players[0].lost);
    }
}

#[test]
fn harsh_annotation_leaves_its_controller_an_inkling() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let q = n - 1;
        let theirs = put(&mut g, q, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, "Harsh Annotation");
        cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
        assert_eq!(at(&g, theirs), Zone::Graveyard);
        let made = tokens(&g, q, "Inkling");
        assert_eq!((made.len(), tokens(&g, 0, "Inkling").len()), (1, 0));
        assert_eq!(pt(&g, made[0]), (1, 1));
        assert!(g.keywords(made[0]).has(Keywords::FLYING));
        let colors = g.colors_of(made[0]);
        assert_eq!(colors, [true, false, true, false, false], "white and black");
    }
}

#[test]
fn krang_and_shredder_exile_to_a_nonland_and_cast_after_a_loss() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let mut exiled = Vec::new();
        for q in 1..n {
            let bolt = library(&mut g, q, "Lightning Bolt");
            let bears = library(&mut g, q, "Grizzly Bears");
            let land = library(&mut g, q, "Plains");
            exiled.push((bolt, bears, land));
        }
        let own = library_len(&g, 0);
        let k = hand(&mut g, 0, "Krang & Shredder");
        cast_with(&mut g, k, first);
        for &(bolt, bears, land) in &exiled {
            assert_eq!((at(&g, land), at(&g, bears)), (Zone::Exile, Zone::Exile));
            assert_eq!(at(&g, bolt), Zone::Library, "it stops at a nonland card");
        }
        assert_eq!(library_len(&g, 0), own, "opponents only");
        // Nothing left the battlefield: no offer.
        let mut quiet = g.clone();
        advance(&mut quiet, |g| {
            assert!(!matches!(g.pending, Pending::FreeCast(_)));
            g.turn == 4
        });
        let lions = put(&mut g, 0, "Savannah Lions");
        let kill = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, kill, pick(vec![Target::Object(lions)]));
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        assert_eq!((g.turn, g.step), (3, Step::End));
        for &(_, bears, land) in &exiled {
            assert!(can(&g, Action::Cast(bears)));
            assert!(!can(&g, Action::Cast(land)) && !can(&g, Action::PlayLand(land)));
        }
        let taken = exiled[n - 2].1;
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(taken));
        settle(&mut g);
        assert_eq!((at(&g, taken), ob(&g, taken).controller), (Zone::Battlefield, 0));
        assert_eq!(tapped_lands(&g, 0), lands, "without paying its mana cost");
        for &(_, bears, _) in &exiled[..n - 2] {
            assert_eq!(at(&g, bears), Zone::Exile, "one card");
        }
    }
}

#[test]
fn krang_and_shredder_exile_as_they_attack() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let k = put(&mut g, 0, "Krang & Shredder");
        let tops: Vec<ObjId> = (1..n).map(|q| library(&mut g, q, "Grizzly Bears")).collect();
        attack(&mut g, 1, &[k]);
        settle(&mut g);
        assert!(tops.iter().all(|&c| at(&g, c) == Zone::Exile));
    }
}

/// Uses Planetarium's scry, keeps both cards on top and resolves its trigger.
fn stargaze(g: &mut Game, planetarium: ObjId) {
    act(g, Action::Activate(planetarium, 0));
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_))
        && !(g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)))
    {
        guard += 1;
        assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match (&g.decision, g.pending) {
            (_, Pending::Priority(_)) => Action::PassPriority,
            (Some(Decision::ScryOrder { kept, .. }), _) => Action::Pick(kept[0]),
            _ => Action::No,
        };
        act(g, a);
    }
}

#[test]
fn planetarium_offers_the_top_card_once_each_turn() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let p = put(&mut g, 0, "Planetarium of Wan Shi Tong");
        library(&mut g, 0, "Grizzly Bears");
        library(&mut g, 0, "Grizzly Bears");
        let size = library_len(&g, 0);
        stargaze(&mut g, p);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let top = *g.players[0].library.last().unwrap();
        assert!(can(&g, Action::Cast(top)));
        let offered = g.legal_actions();
        assert_eq!(offered.len(), 2, "that card or nothing: {offered:?}");
        // Only its player sees it.
        assert!(knows(&g, 0, top));
        for q in 1..n {
            assert!(!knows(&g, q, top), "seat {q}");
        }
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.players[0].library.last(), Some(&top), "it stays on top");
        assert_eq!(library_len(&g, 0), size);
        assert!(!ob(&g, top).cast_free);
        // Not cast yet this turn, so the next scry offers one again.
        g.objects[p.0 as usize].tapped = false;
        stargaze(&mut g, p);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let top = *g.players[0].library.last().unwrap();
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(top));
        settle(&mut g);
        assert_eq!(at(&g, top), Zone::Battlefield);
        assert_eq!((tapped_lands(&g, 0), library_len(&g, 0)), (lands, size - 1));
        library(&mut g, 0, "Grizzly Bears");
        library(&mut g, 0, "Grizzly Bears");
        g.objects[p.0 as usize].tapped = false;
        stargaze(&mut g, p);
        assert!(matches!(g.pending, Pending::Priority(_)), "once each turn");
    }
}

#[test]
fn planetarium_doesnt_play_lands() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let p = put(&mut g, 0, "Planetarium of Wan Shi Tong");
        let size = library_len(&g, 0);
        stargaze(&mut g, p); // Plains on top
        settle(&mut g);
        assert_eq!(library_len(&g, 0), size);
        assert!(matches!(g.pending, Pending::Priority(0)));
        assert!(g.free_casts.is_empty() && !g.free_casts_from_library);
    }
}

#[test]
fn spirit_water_revival_draws_two_or_seven() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let s = hand(&mut g, 0, "Spirit Water Revival");
        let old = graveyard(&mut g, 0, "Lightning Bolt");
        let familiar = put(&mut g, 0, "Lullmage's Familiar");
        g.objects[familiar.0 as usize].tapped = true;
        let mut plain = g.clone();
        let cards = hand_len(&g, 0);
        cast_with(&mut plain, s, first);
        assert_eq!(hand_len(&plain, 0), cards + 1);
        assert_eq!((at(&plain, s), at(&plain, old)), (Zone::Exile, Zone::Graveyard));

        let helpers = [
            put(&mut g, 0, "Ornithopter"),
            put(&mut g, 0, "Grizzly Bears"),
            put(&mut g, 0, "Grizzly Bears"),
        ];
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let size = library_len(&g, 0);
        act(&mut g, Action::CastKicked(s));
        assert!(can(&g, Action::Yes), "lands can pay it all");
        assert!(!can(&g, Action::Pick(theirs)) && !can(&g, Action::Pick(familiar)));
        assert!(helpers.iter().all(|&h| can(&g, Action::Pick(h))));
        act(&mut g, Action::Pick(helpers[0]));
        assert!(!can(&g, Action::Pick(helpers[0])));
        act(&mut g, Action::Pick(helpers[1]));
        act(&mut g, Action::Yes);
        run(&mut g, first);
        assert!(ob(&g, helpers[0]).tapped && ob(&g, helpers[1]).tapped);
        assert!(!ob(&g, helpers[2]).tapped);
        assert_eq!(tapped_lands(&g, 0), 7, "nine less two");
        assert_eq!(hand_len(&g, 0), cards - 1 + 7);
        assert_eq!(library_len(&g, 0), size + 1 - 7, "the graveyard was shuffled in");
        assert_eq!((g.players[0].graveyard.len(), at(&g, s)), (0, Zone::Exile));
        assert_eq!(life(&g), vec![40; n], "a waterbend cost isn't kicker");
        // No maximum hand size for the rest of the game.
        let kept = hand_len(&g, 0);
        assert!(kept > 7);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(hand_len(&g, 0), kept);
    }
}

#[test]
fn waterbend_helps_pay_only_its_own_six() {
    for n in SEATS {
        for (islands, bears, ok) in [(3, 6, true), (2, 7, false), (3, 5, false), (4, 5, true)] {
            let mut g = fresh(n, 0);
            for _ in 0..islands {
                put(&mut g, 0, "Island");
            }
            let bears: Vec<ObjId> = (0..bears).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
            let s = hand(&mut g, 0, "Spirit Water Revival");
            assert_eq!(can(&g, Action::CastKicked(s)), ok, "{islands} Islands");
            if !ok {
                continue;
            }
            act(&mut g, Action::CastKicked(s));
            let mut asked = 0;
            run(&mut g, |g| {
                if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                    asked += 1;
                    assert!(!can(g, Action::Yes), "mana doesn't pay the rest");
                }
                first(g)
            });
            assert_eq!(asked, bears.len());
            assert!(bears.iter().all(|&b| ob(&g, b).tapped));
            assert_eq!(tapped_lands(&g, 0), islands);
            assert_eq!(at(&g, s), Zone::Exile);
        }
    }
}

#[test]
fn waterbender_ascension_draws_from_the_fourth_counter() {
    for n in SEATS {
        for (had, drawn) in [(0, 0), (2, 0), (3, 1), (5, 1)] {
            let mut g = fresh(n, 5);
            let a = put(&mut g, 0, "Waterbender Ascension");
            g.objects[a.0 as usize].quest = had;
            let bears = put(&mut g, 0, "Grizzly Bears");
            let cards = hand_len(&g, 0);
            attack(&mut g, n - 1, &[bears]);
            advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
            assert_eq!(g.players[n - 1].life, 38);
            assert_eq!(ob(&g, a).quest, had + 1);
            assert_eq!(hand_len(&g, 0), cards + drawn, "{had} counters before");
        }
    }
}

#[test]
fn waterbender_ascension_waterbends_for_evasion() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let a = put(&mut g, 0, "Waterbender Ascension");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let helper = put(&mut g, 0, "Ornithopter");
        act(&mut g, Action::Activate(a, 0));
        let wanted = [obj_target(bears), Action::Pick(helper), Action::Yes];
        run(&mut g, |g| {
            let next = wanted.into_iter().find(|&a| can(g, a));
            next.unwrap_or_else(|| first(g))
        });
        assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
        assert!(!g.keywords(helper).has(Keywords::UNBLOCKABLE));
        assert!(ob(&g, helper).tapped);
        assert_eq!(tapped_lands(&g, 0), 3);
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(bears).has(Keywords::UNBLOCKABLE));
    }
}

#[test]
fn gwenom_plays_from_the_top_for_life() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let w = put(&mut g, 0, "Gwenom, Remorseless");
        let k = g.keywords(w);
        assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::LIFELINK));
        let forest = library(&mut g, 0, "Forest");
        let bears = library(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(bears)));
        assert!(!knows(&g, 0, bears), "not before the attack");
        attack(&mut g, n - 1, &[w]);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.players[0].life, 44, "lifelink");
        assert!(knows(&g, 0, bears));
        for q in 1..n {
            assert!(!knows(&g, q, bears), "seat {q} can't look");
        }
        assert!(!can(&g, Action::PlayLand(forest)), "only the top card");
        // Life is paid, so two life can't be paid with one (CR 119.4).
        let mut poor = g.clone();
        poor.players[0].life = 1;
        assert!(!can(&poor, Action::Cast(bears)));
        act(&mut g, Action::Cast(bears));
        settle(&mut g);
        assert_eq!(at(&g, bears), Zone::Battlefield);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (42, 0));
        act(&mut g, Action::PlayLand(forest));
        assert_eq!((at(&g, forest), g.players[0].life), (Zone::Battlefield, 42));
        // Until end of turn.
        let lions = library(&mut g, 0, "Savannah Lions");
        assert!(can(&g, Action::Cast(lions)));
        advance(&mut g, |g| g.turn == 4);
        assert!(!knows(&g, 0, lions));
        turn_of(&mut g, next_own(n), 0);
        let lions = library(&mut g, 0, "Savannah Lions");
        assert!(!can(&g, Action::Cast(lions)));
    }
}

#[test]
fn shadow_of_the_goblin_rummages_each_first_main_phase() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        put(&mut g, 0, "Shadow of the Goblin");
        let t = next_own(n);
        advance(&mut g, |g| g.turn == t && g.step == Step::Main1);
        advance(&mut g, |g| g.pending == Pending::Decide(0));
        assert_eq!((g.turn, g.step), (t, Step::Main1));
        let cards = g.players[0].hand.clone();
        let picks: Vec<Action> = cards.iter().map(|&c| Action::Pick(c)).collect();
        assert_eq!(g.legal_actions(), picks, "a card of your choice, not optional");
        let size = library_len(&g, 0);
        act(&mut g, picks[1]);
        assert_eq!(at(&g, cards[1]), Zone::Graveyard);
        assert_eq!((hand_len(&g, 0), library_len(&g, 0)), (cards.len(), size - 1));
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn shadow_of_the_goblin_punishes_plays_from_elsewhere() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        put(&mut g, 0, "Shadow of the Goblin");
        put(&mut g, 0, "Crucible of Worlds");
        put(&mut g, 0, "Bolas's Citadel");
        let hits = |k: i32| -> Vec<i32> { (0..n).map(|q| if q == 0 { 40 } else { 40 - k }).collect() };
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        let held = hand(&mut g, 0, "Forest");
        let mut from_hand = g.clone();
        act(&mut from_hand, Action::PlayLand(held));
        settle(&mut from_hand);
        assert_eq!(life(&from_hand), hits(0), "from hand");
        let forest = graveyard(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(forest));
        settle(&mut g);
        assert_eq!(life(&g), hits(1));
        let lions = library(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::Cast(lions));
        settle(&mut g);
        let mut want = hits(2);
        want[0] = 39; // Bolas's Citadel's price
        assert_eq!(life(&g), want);
    }
}

#[test]
fn terrific_team_up_hits_with_one_or_two() {
    for n in SEATS {
        for two in [true, false] {
            let mut g = fresh(n, 5);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let lions = put(&mut g, 0, "Savannah Lions");
            let theirs = put(&mut g, n - 1, "Colossal Dreadmaw");
            let c = hand(&mut g, 0, "Terrific Team-Up");
            act(&mut g, Action::Cast(c));
            assert_eq!(object_targets(&g), vec![theirs]);
            act(&mut g, obj_target(theirs));
            act(&mut g, obj_target(bears));
            assert!(!can(&g, obj_target(bears)), "two different creatures");
            let last = if two { obj_target(lions) } else { stop(&g) };
            act(&mut g, last);
            settle(&mut g);
            assert_eq!(pt(&g, bears), (3, 2));
            assert_eq!(pt(&g, lions).0, if two { 3 } else { 2 });
            // Three damage each.
            assert_eq!(at(&g, theirs) == Zone::Graveyard, two);
        }
    }
}

#[test]
fn terrific_team_up_costs_less_beside_mana_value_four() {
    for n in SEATS {
        for (mine, ok) in [(true, true), (false, false)] {
            let mut g = fresh(n, 0);
            put(&mut g, 0, "Forest");
            put(&mut g, 0, "Forest");
            put(&mut g, 0, "Grizzly Bears");
            put(&mut g, 1, "Grizzly Bears");
            // {3}{B}, mana value 4; an opponent's doesn't count.
            put(&mut g, if mine { 0 } else { 1 }, "South Wind Avatar");
            let c = hand(&mut g, 0, "Terrific Team-Up");
            assert_eq!(can(&g, Action::Cast(c)), ok);
        }
    }
}

#[test]
fn the_water_crystal_adds_four_to_opponents_mills() {
    for n in SEATS {
        for (crystals, bruvac) in [(1, false), (2, false), (1, true)] {
            let mut g = fresh(n, 5);
            let c = put(&mut g, 0, "The Water Crystal");
            let mut plus = 4;
            if crystals == 2 {
                // An opponent's Crystal adds to the mills of its own opponents.
                put(&mut g, 1, "The Water Crystal");
                if n > 2 {
                    plus = 8;
                }
            }
            if bruvac {
                put(&mut g, 0, "Bruvac the Grandiloquent");
            }
            let (own, cards) = (library_len(&g, 0), hand_len(&g, 0));
            let before: Vec<usize> = (0..n).map(|q| library_len(&g, q)).collect();
            use_ability(&mut g, c, 0, None, vec![]);
            assert_eq!(library_len(&g, 0), own);
            for q in 1..n {
                let twice = if bruvac { 2 } else { 1 };
                let more = if q == 1 { 4 } else { plus };
                assert_eq!(library_len(&g, q), before[q] - (cards * twice + more), "seat {q}");
            }
        }
    }
}

#[test]
fn the_water_crystal_leaves_a_mill_of_no_cards_and_your_own() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let c = put(&mut g, 0, "The Water Crystal");
        for x in std::mem::take(&mut g.players[0].hand) {
            g.objects[x.0 as usize].zone = Zone::Exile;
            g.exile.push(x);
        }
        let theirs = library_len(&g, 1);
        use_ability(&mut g, c, 0, None, vec![]);
        assert_eq!(library_len(&g, 1), theirs, "one or more cards");
        let m = put(&mut g, 0, "Millikin");
        let own = library_len(&g, 0);
        act(&mut g, Action::Activate(m, 0));
        assert_eq!(library_len(&g, 0), own - 1, "you aren't an opponent");
    }
}

#[test]
fn the_water_crystal_discounts_blue_spells() {
    for n in SEATS {
        for crystal in [false, true] {
            let mut g = fresh(n, 0);
            put(&mut g, 0, "Mountain");
            if crystal {
                put(&mut g, 0, "The Water Crystal");
            }
            let red = hand(&mut g, 0, "Shadow of the Goblin"); // {1}{R}
            assert!(!can(&g, Action::Cast(red)), "not blue");
            put(&mut g, 0, "Island");
            let blue = hand(&mut g, 0, "Divination"); // {2}{U}
            assert_eq!(can(&g, Action::Cast(blue)), crystal);
        }
    }
}

#[test]
fn summon_fenrir_tells_its_three_chapters() {
    for n in SEATS {
        for greatest in [true, false] {
            let mut g = fresh(n, 5);
            // Tied with Fenrir's 3 power, or above it.
            let rival = if greatest {
                "Grizzly Bears"
            } else {
                "Colossal Dreadmaw"
            };
            let rival = put(&mut g, n - 1, rival);
            g.objects[rival.0 as usize].counters = 1;
            let basic = library(&mut g, 0, "Forest");
            let f = hand(&mut g, 0, "Summon: Fenrir");
            act(&mut g, Action::Cast(f));
            run(&mut g, |g| {
                if can(g, Action::Pick(basic)) {
                    Action::Pick(basic)
                } else {
                    first(g)
                }
            });
            assert_eq!(at(&g, basic), Zone::Battlefield);
            assert!(ob(&g, basic).tapped);
            assert_eq!(pt(&g, f), (3, 2));
            turn_of(&mut g, next_own(n), 0);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
            let bears = [0; 2].map(|_| hand(&mut g, 0, "Grizzly Bears"));
            cast_with(&mut g, bears[0], first);
            cast_with(&mut g, bears[1], first);
            assert_eq!((pt(&g, bears[0]), pt(&g, bears[1])), ((3, 3), (2, 2)));
            let t = next_own(n) + n as u32;
            advance(&mut g, |g| {
                g.turn == t && g.step == Step::Main1 && !g.items.is_empty()
            });
            let cards = hand_len(&g, 0);
            settle(&mut g);
            assert_eq!(hand_len(&g, 0), cards + usize::from(greatest));
            assert_eq!(at(&g, f), Zone::Graveyard, "sacrificed after III");
        }
    }
}

#[test]
fn duress_takes_a_noncreature_nonland_card() {
    for n in SEATS {
        let mut g = fresh(n, 5);
        let q = n - 1;
        hand(&mut g, q, "Grizzly Bears");
        hand(&mut g, q, "Ornithopter"); // an artifact creature
        let d = hand(&mut g, 0, "Duress");
        let mut none = g.clone();
        let bolt = hand(&mut g, q, "Lightning Bolt");
        let ring = hand(&mut g, q, "Sol Ring");
        act(&mut g, Action::Cast(d));
        assert!(!can(&g, Action::Target(Target::Player(0))), "an opponent");
        let target = Action::Target(Target::Player(q));
        if can(&g, target) {
            act(&mut g, target);
        }
        advance(&mut g, |g| g.pending == Pending::Decide(0));
        assert_eq!(g.legal_actions(), vec![Action::Pick(bolt), Action::Pick(ring)]);
        act(&mut g, Action::Pick(ring));
        settle(&mut g);
        assert_eq!((at(&g, ring), at(&g, bolt)), (Zone::Graveyard, Zone::Hand));
        let cards = hand_len(&none, q);
        cast_with(&mut none, d, pick(vec![Target::Player(q)]));
        assert_eq!(hand_len(&none, q), cards, "nothing to choose");
    }
}

/// Seat 0's second main phase, in which they may play cards from the top of their library for life: with
/// Gwenom, who attacked, or with Bolas's Citadel. They have 25 untapped lands and this life.
fn top_for_life(n: usize, gwenom: bool, life: i32) -> Game {
    let mut g = fresh(n, 5);
    if gwenom {
        let w = put(&mut g, 0, "Gwenom, Remorseless");
        attack(&mut g, 1, &[w]);
    } else {
        put(&mut g, 0, "Bolas's Citadel");
    }
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    g.players[0].life = life;
    g
}

#[test]
fn a_top_card_for_life_pays_no_other_cost() {
    for n in SEATS {
        for gwenom in [true, false] {
            // {X}{X}: X is 0 when the mana cost isn't paid (CR 107.3b).
            let mut g = top_for_life(n, gwenom, 20);
            let ballista = library(&mut g, 0, "Walking Ballista");
            assert!(!can(&g, Action::CastX(ballista, 1)));
            act(&mut g, Action::CastX(ballista, 0));
            settle(&mut g);
            assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (20, 0));
            // Evoke is another alternative cost (CR 118.9a).
            let drifter = library(&mut g, 0, "Mulldrifter");
            assert!(!can(&g, Action::CastAlternative(drifter)));
            act(&mut g, Action::Cast(drifter));
            settle(&mut g);
            assert_eq!(at(&g, drifter), Zone::Battlefield);
            assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (15, 0));
        }
    }
}

#[test]
fn a_half_on_top_costs_its_own_mana_value_in_life() {
    for n in SEATS {
        for gwenom in [true, false] {
            // Smitten Swordmaster {1}{B}, Curry Favor {B}.
            let mut g = top_for_life(n, gwenom, 20);
            let c = library(&mut g, 0, "Smitten Swordmaster // Curry Favor");
            let mut poor = g.clone();
            poor.players[0].life = 1;
            assert!(can(&poor, Action::CastOmen(c)) && !can(&poor, Action::Cast(c)));
            let mut front = g.clone();
            act(&mut front, Action::Cast(c));
            settle(&mut front);
            assert_eq!((front.players[0].life, tapped_lands(&front, 0)), (18, 0));
            act(&mut g, Action::CastOmen(c));
            settle(&mut g); // no Knights: X is 0
            assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (19, 0));
        }
    }
}

#[test]
fn a_top_card_with_another_permission_keeps_its_own_costs() {
    for n in SEATS {
        for gwenom in [true, false] {
            let mut g = top_for_life(n, gwenom, 4);
            put(&mut g, 0, "Vizier of the Menagerie"); // creature spells from the top, for their cost
            let ballista = library(&mut g, 0, "Walking Ballista");
            act(&mut g, Action::CastX(ballista, 2));
            settle(&mut g);
            assert_eq!(pt(&g, ballista), (2, 2));
            assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (4, 4), "mana, no life");
        }
    }
}

#[test]
fn south_wind_avatar_counts_the_toughness_of_what_died() {
    for n in SEATS {
        for last in [false, true] {
            let mut g = fresh(n, 5);
            put(&mut g, 0, "South Wind Avatar");
            let finks = put(&mut g, 0, "Kitchen Finks"); // 3/2, persist: back as a 2/1
            let kill = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(kill));
            // Whichever trigger resolves first.
            run(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&obj_target(finks)) {
                    obj_target(finks)
                } else if last {
                    l[l.len() - 1]
                } else {
                    l[0]
                }
            });
            assert_eq!((at(&g, finks), pt(&g, finks)), (Zone::Battlefield, (2, 1)));
            assert_eq!(g.players[0].life, 44, "two for what died, two for its return");
            assert_eq!(g.players[1].life, 38);
        }
    }
}

/// Four seats only: with two, a player leaving ends the game.
#[test]
fn waterbend_forgets_what_a_leaving_player_takes_along() {
    for islands in [4, 3] {
        let mut g = fresh(4, 0);
        for _ in 0..islands {
            put(&mut g, 0, "Island");
        }
        let mine: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let lent = put(&mut g, 3, "Grizzly Bears");
        g.objects[lent.0 as usize].controller = 0;
        let s = hand(&mut g, 0, "Spirit Water Revival");
        act(&mut g, Action::CastKicked(s));
        act(&mut g, Action::Pick(lent));
        g.concede(3);
        if islands == 4 {
            // Four Islands and five Bears still pay nine.
            assert_eq!(g.pending, Pending::Decide(0));
            assert!(!can(&g, Action::Pick(lent)));
            run(&mut g, first);
            assert!(mine.iter().all(|&b| ob(&g, b).tapped));
            assert_eq!((tapped_lands(&g, 0), at(&g, s)), (4, Zone::Exile));
        } else {
            // Eight can't: the cast is taken back, and nothing was paid.
            assert_eq!((g.pending, at(&g, s)), (Pending::Priority(0), Zone::Hand));
            assert!(g.players[0].hand.contains(&s) && g.players[3].lost);
            assert!(mine.iter().all(|&b| !ob(&g, b).tapped));
            assert!(can(&g, Action::Cast(s)));
        }
    }
}
