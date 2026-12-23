//! Cards push 4, lane C_SEARCH. Scripts in src/scripts/w4_c_search.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, W4cSearchAsk,
    When, Zone,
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

#[test]
fn every_lane_w4_c_search_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SEARCH_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes until seat `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// On top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn is_search(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Search { .. }))
}

fn asked(g: &Game) -> usize {
    match g.pending {
        Pending::Decide(p) => p,
        _ => panic!("no decision: {:?}", g.pending),
    }
}

/// The cards a decision offers.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Resolves the stack: searches find `want` in that order, one card each time it's asked, then
/// stop; anything else gets the first legal answer (`Yes` to a "may"). Returns who was asked to
/// search, once per question.
fn find(g: &mut Game, want: &[ObjId]) -> Vec<usize> {
    let mut want = want.iter();
    let mut who = Vec::new();
    run(g, |g| {
        if is_search(g) {
            who.push(asked(g));
            want.next().map_or(Action::No, |&c| Action::Pick(c))
        } else {
            first(g)
        }
    });
    assert!(want.next().is_none(), "every card was asked for");
    who
}

/// Answers from `script`, in order; the test fails if one isn't legal or one is left over.
fn answer(g: &mut Game, script: &[Action]) {
    let mut script = script.iter();
    run(g, |g| {
        *script.next().unwrap_or_else(|| panic!("asked {:?}", g.decision))
    });
    assert!(script.next().is_none(), "every answer was used");
}

/// Moves `c` to player 0's side, its owner unchanged.
fn steal(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].controller = 0;
}

/// Archivist of Oghma for `p`: one life for each search an opponent makes.
fn searches_seen(g: &Game, p: usize, before: i32) -> i32 {
    g.players[p].life - before
}

// ---- Grim Servant ----

#[test]
fn grim_servant_caps_the_mana_value_at_devotion_counted_on_resolution() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let one = top(&mut g, 0, "Lightning Bolt");
        let two = top(&mut g, 0, "Demonic Tutor");
        let five = top(&mut g, 0, "Siege-Gang Commander");
        let seven = top(&mut g, 0, "God-Pharaoh's Gift");
        // An opponent's devotion doesn't count.
        put(&mut g, far(n), "Phyrexian Obliterator");
        let servant = hand(&mut g, 0, "Grim Servant");
        act(&mut g, Action::Cast(servant));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered = picks(g);
            Action::Pick(one)
        });
        assert!(offered.contains(&one), "its own {{B}}: 1");
        assert!(!offered.contains(&two) && !offered.contains(&five));
        assert_eq!(zone(&g, one), Zone::Hand);
        assert_eq!(g.players[0].life, 37, "{n}");

        // Four more {B} once the trigger is on the stack: 6.
        let servant = hand(&mut g, 0, "Grim Servant");
        act(&mut g, Action::Cast(servant));
        while zone(&g, servant) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        put(&mut g, 0, "Phyrexian Obliterator");
        run(&mut g, |g| {
            offered = picks(g);
            Action::No // a card with a stated quality needn't be found (CR 701.23b)
        });
        assert!(offered.contains(&two) && offered.contains(&five));
        assert!(!offered.contains(&seven));
        assert_eq!(zone(&g, five), Zone::Library);
        assert_eq!(g.players[0].life, 34, "still lost with nothing found");
    }
}

// ---- Field of Ruin ----

#[test]
fn field_of_ruin_has_each_player_search_in_turn_order() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let field = put(&mut g, 0, "Field of Ruin");
        put(&mut g, 0, "Wasteland");
        let theirs = put(&mut g, far(n), "Wasteland");
        put(&mut g, 1, "Archivist of Oghma");
        // On seat 1's turn, so the order isn't the seats'.
        turn_of(&mut g, 4, 1);
        until_priority(&mut g, 0);
        let forests: Vec<ObjId> = (0..n).map(|p| top(&mut g, p, "Forest")).collect();
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let life = g.players[1].life;
        let order: Vec<Vec<ObjId>> = (0..n).map(|p| g.players[p].library.clone()).collect();
        act(&mut g, Action::Activate(field, 0));
        assert_eq!(object_targets(&g), [theirs], "nonbasic, an opponent's");
        act(&mut g, Action::Target(obj(theirs)));
        let mut who = Vec::new();
        run(&mut g, |g| {
            if !is_search(g) {
                return first(g);
            }
            let p = asked(g);
            who.push(p);
            assert_eq!(zone(g, theirs), Zone::Graveyard, "destroyed first");
            assert!(!picks(g).contains(&bolt), "basic land cards only");
            // The last seat finds nothing.
            if p == n - 1 {
                Action::No
            } else {
                Action::Pick(forests[p])
            }
        });
        let expected: Vec<usize> = (0..n).map(|k| (1 + k) % n).collect();
        assert_eq!(who, expected, "from the active player");
        for p in 0..n {
            let found = p != n - 1;
            assert_eq!(zone(&g, forests[p]) == Zone::Battlefield, found, "{p}");
            if found {
                assert_eq!(g.obj(forests[p]).controller, p);
                assert!(!g.obj(forests[p]).tapped);
            }
            let mut before = order[p].clone();
            before.retain(|c| g.players[p].library.contains(c));
            let mut now = g.players[p].library.clone();
            now.retain(|c| before.contains(c));
            assert_ne!(now, before, "seat {p} shuffled, found or not");
        }
        // Everyone but its controller.
        assert_eq!(searches_seen(&g, 1, life), n as i32 - 1);
    }
}

#[test]
fn field_of_ruin_goes_on_when_a_searching_player_concedes() {
    let mut g = game_n(4);
    let field = put(&mut g, 0, "Field of Ruin");
    let theirs = put(&mut g, 3, "Wasteland");
    let forests: Vec<ObjId> = (0..4).map(|p| top(&mut g, p, "Forest")).collect();
    act(&mut g, Action::Activate(field, 0));
    act(&mut g, Action::Target(obj(theirs)));
    while !is_search(&g) {
        act(&mut g, Action::PassPriority);
    }
    for p in 0..4 {
        assert!(is_search(&g));
        assert_eq!(asked(&g), p);
        if p == 1 {
            g.concede(1);
        } else {
            act(&mut g, Action::Pick(forests[p]));
        }
    }
    assert!(g.decision.is_none());
    for p in [0, 2, 3] {
        assert_eq!(zone(&g, forests[p]), Zone::Battlefield, "seat {p}");
    }
}

#[test]
fn field_of_ruin_under_stranglehold_finds_only_for_its_controller() {
    let mut g = game_n(4);
    let field = put(&mut g, 0, "Field of Ruin");
    let theirs = put(&mut g, 2, "Wasteland");
    put(&mut g, 2, "Stranglehold");
    act(&mut g, Action::Activate(field, 0));
    act(&mut g, Action::Target(obj(theirs)));
    let mut offers = Vec::new();
    run(&mut g, |g| {
        if is_search(g) {
            offers.push((asked(g), !picks(g).is_empty()));
        }
        first(g)
    });
    assert_eq!(offers, [(0, false), (1, false), (2, true), (3, false)]);
}

// ---- Nissa's Pilgrimage ----

#[test]
fn nissas_pilgrimage_puts_one_onto_the_battlefield_and_the_rest_into_hand() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, far(n), "Archivist of Oghma");
        let life = g.players[far(n)].life;
        let forest = top(&mut g, 0, "Forest");
        let snow = top(&mut g, 0, "Snow-Covered Forest");
        let third = top(&mut g, 0, "Forest");
        let nonbasic = top(&mut g, 0, "Savannah");
        // One instant in the graveyard: the Pilgrimage, on the stack, isn't the second.
        graveyard(&mut g, 0, "Lightning Bolt");
        let c = hand(&mut g, 0, "Nissa's Pilgrimage");
        act(&mut g, Action::Cast(c));
        let mut searches = 0;
        run(&mut g, |g| match &g.decision {
            Some(Decision::Search { .. }) => {
                searches += 1;
                assert!(!picks(g).contains(&nonbasic), "basic Forest cards");
                Action::Pick(if searches == 1 { forest } else { snow })
            }
            // Different cards: the player says which one enters.
            Some(Decision::PickOneOf { cards, .. }) => {
                assert_eq!(cards, &[forest, snow]);
                Action::Pick(snow)
            }
            _ => first(g),
        });
        assert_eq!(searches, 2, "up to two");
        assert_eq!(zone(&g, snow), Zone::Battlefield);
        assert!(g.obj(snow).tapped);
        assert_eq!((zone(&g, forest), zone(&g, third)), (Zone::Hand, Zone::Library));
        assert_eq!(searches_seen(&g, far(n), life), 1, "one search, {n}");
    }
}

#[test]
fn nissas_pilgrimage_with_spell_mastery_finds_three() {
    let mut g = game2();
    let forests: Vec<ObjId> = (0..4).map(|_| top(&mut g, 0, "Forest")).collect();
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Demonic Tutor");
    let c = hand(&mut g, 0, "Nissa's Pilgrimage");
    act(&mut g, Action::Cast(c));
    assert_eq!(find(&mut g, &forests[..3]).len(), 3, "not a fourth time");
    let at = |z| forests.iter().filter(|&&c| zone(&g, c) == z).count();
    assert_eq!(
        (at(Zone::Battlefield), at(Zone::Hand), at(Zone::Library)),
        (1, 2, 1)
    );

    // Only one found: it's the one put onto the battlefield.
    let c = hand(&mut g, 0, "Nissa's Pilgrimage");
    act(&mut g, Action::Cast(c));
    find(&mut g, &forests[3..]);
    assert_eq!(zone(&g, forests[3]), Zone::Battlefield);
    assert!(g.obj(forests[3]).tapped);
}

// ---- Goblin Recruiter, Dwarven Recruiter ----

#[test]
fn the_recruiters_put_any_number_on_top_in_any_order() {
    for n in [2, 4] {
        for (recruiter, three) in [
            (
                "Goblin Recruiter",
                ["Goblin Lackey", "Mogg Fanatic", "Goblin Piledriver"],
            ),
            (
                "Dwarven Recruiter",
                ["Dwarven Trader", "Magda, Brazen Outlaw", "Seven Dwarves"],
            ),
        ] {
            let mut g = game_n(n);
            put(&mut g, far(n), "Archivist of Oghma");
            let life = g.players[far(n)].life;
            let [a, b, c] = three.map(|name| top(&mut g, 0, name));
            let other = top(&mut g, 0, "Grizzly Bears");
            let size = g.players[0].library.len();
            let card = hand(&mut g, 0, recruiter);
            act(&mut g, Action::Cast(card));
            let mut want = [b, a, c].into_iter();
            let mut order = [c, b].into_iter();
            run(&mut g, |g| match &g.decision {
                Some(Decision::Search { .. }) => {
                    assert!(!picks(g).contains(&other));
                    Action::Pick(want.next().unwrap())
                }
                Some(Decision::ScryOrder { .. }) => {
                    assert_eq!(asked(g), 0);
                    Action::Pick(order.next().unwrap())
                }
                _ => first(g),
            });
            let lib = &g.players[0].library;
            assert_eq!(lib[size - 3..], [a, b, c], "{recruiter}: the top is the end");
            assert_eq!(lib.len(), size, "they never left the library");
            assert_eq!(searches_seen(&g, far(n), life), 1);

            // One: on top, nothing to order. None: just the shuffle.
            for want in [&[a][..], &[]] {
                let card = hand(&mut g, 0, recruiter);
                let before = g.players[0].library.clone();
                act(&mut g, Action::Cast(card));
                find(&mut g, want);
                let lib = &g.players[0].library;
                assert_ne!(*lib, before);
                if !want.is_empty() {
                    assert_eq!(lib.last(), Some(&a));
                }
            }
        }
    }
}

#[test]
fn goblin_recruiter_with_an_opponents_search_cards_in_play() {
    for n in [2, 4] {
        // Aven Mindcensor: only the top four, for the whole search.
        let mut g = game_n(n);
        put(&mut g, far(n), "Aven Mindcensor");
        let deep = top(&mut g, 0, "Goblin Lackey");
        let high = top(&mut g, 0, "Mogg Fanatic");
        for _ in 0..3 {
            top(&mut g, 0, "Plains");
        }
        let card = hand(&mut g, 0, "Goblin Recruiter");
        act(&mut g, Action::Cast(card));
        let mut offers = Vec::new();
        run(&mut g, |g| {
            offers.push(picks(g));
            first(g)
        });
        assert_eq!(offers, [vec![high], vec![]], "{n}");
        assert_eq!(g.players[0].library.last(), Some(&high));
        assert_eq!(zone(&g, deep), Zone::Library);

        // Opposition Agent: its controller answers, and what's found is exiled for them.
        let mut g = game_n(n);
        put(&mut g, far(n), "Opposition Agent");
        let found = top(&mut g, 0, "Goblin Lackey");
        let left = top(&mut g, 0, "Mogg Fanatic");
        let card = hand(&mut g, 0, "Goblin Recruiter");
        act(&mut g, Action::Cast(card));
        let mut want = [Action::Pick(found), Action::No].into_iter();
        run(&mut g, |g| {
            assert!(is_search(g));
            assert_eq!(g.chooser(), Some(far(n)));
            want.next().unwrap()
        });
        assert_eq!((zone(&g, found), zone(&g, left)), (Zone::Exile, Zone::Library));
        assert_eq!(g.obj(found).playable.map(|p| p.0), Some(far(n)));
    }
}

// ---- Unlucky Cabbage Merchant ----

/// Player 0 sacrifices a Food, with `merchant` in play, and stops with its trigger on the stack.
fn eat(g: &mut Game) {
    let food = tokens(g, 0, "Food")[0];
    act(g, Action::Activate(food, 0));
}

#[test]
fn unlucky_cabbage_merchant_goes_into_the_library_only_if_you_search() {
    for n in [2, 4] {
        for (searches, finds) in [(false, false), (true, false), (true, true)] {
            let mut g = game_n(n);
            put(&mut g, far(n), "Archivist of Oghma");
            let life = g.players[far(n)].life;
            let forest = top(&mut g, 0, "Forest");
            let merchant = hand(&mut g, 0, "Unlucky Cabbage Merchant");
            cast_with(&mut g, merchant, first);
            assert_eq!(tokens(&g, 0, "Food").len(), 1);
            let order = g.players[0].library.clone();
            eat(&mut g);
            run(&mut g, |g| match g.decision {
                Some(Decision::Search { .. }) if finds => Action::Pick(forest),
                Some(Decision::Search { .. }) => Action::No,
                Some(Decision::May) if !searches => Action::No,
                _ => first(g),
            });
            let there = zone(&g, merchant) == Zone::Library;
            assert_eq!(there, searches, "{n}: searching, not finding");
            assert_eq!(g.players[0].library == order, !searches, "shuffled");
            assert_eq!(zone(&g, forest) == Zone::Battlefield, finds);
            assert_eq!(g.obj(forest).tapped, finds);
            assert_eq!(searches_seen(&g, far(n), life), searches as i32);
        }
    }
}

#[test]
fn a_stolen_cabbage_merchant_goes_to_the_bottom_of_its_owners_library() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = game_n(n);
        let merchant = put(&mut g, q, "Unlucky Cabbage Merchant");
        steal(&mut g, merchant);
        let maker = hand(&mut g, 0, "Unlucky Cabbage Merchant");
        cast_with(&mut g, maker, first);
        let theirs = g.players[q].library.clone();
        let mine = g.players[0].library.clone();
        eat(&mut g);
        // The two Merchants trigger; only the stolen one's player says yes.
        run(&mut g, |g| match g.decision {
            Some(Decision::May) => {
                let src = g.resolving.as_ref().unwrap().item.source;
                if src == merchant {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            Some(Decision::Search { .. }) => Action::No,
            _ => first(g),
        });
        assert_eq!(zone(&g, maker), Zone::Battlefield);
        let lib = &g.players[q].library;
        assert_eq!(lib[0], merchant, "the bottom is the start");
        assert_eq!(lib[1..], theirs, "not a library that was searched: not shuffled");
        assert_ne!(g.players[0].library, mine, "the searched one is");
    }
}

#[test]
fn unlucky_cabbage_merchant_stays_when_the_search_isnt_made() {
    for n in [2, 4] {
        // Stranglehold: an opponent can't search. Leonin Arbiter: not without paying {2}.
        for (lock, pays) in [
            ("Stranglehold", false),
            ("Leonin Arbiter", false),
            ("Leonin Arbiter", true),
        ] {
            let mut g = game_n(n);
            let merchant = hand(&mut g, 0, "Unlucky Cabbage Merchant");
            cast_with(&mut g, merchant, first);
            put(&mut g, far(n), lock);
            eat(&mut g);
            run(&mut g, |g| match g.decision {
                Some(Decision::MayPay { .. }) if !pays => Action::No,
                Some(Decision::Search { .. }) => {
                    assert_eq!(!picks(g).is_empty(), pays);
                    first(g)
                }
                _ => first(g),
            });
            assert_eq!(zone(&g, merchant) == Zone::Library, pays, "{lock} {pays} {n}");
        }
    }
}

#[test]
fn a_cabbage_merchant_that_died_stays_in_the_graveyard() {
    let mut g = game2();
    let merchant = hand(&mut g, 0, "Unlucky Cabbage Merchant");
    cast_with(&mut g, merchant, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    eat(&mut g);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(merchant)));
    let forest = top(&mut g, 0, "Forest");
    find(&mut g, &[forest]);
    assert_eq!(zone(&g, forest), Zone::Battlefield, "the search still happens");
    assert_eq!(zone(&g, merchant), Zone::Graveyard, "CR 400.7");
}

// ---- Oreskos Explorer ----

#[test]
fn oreskos_explorer_counts_players_with_more_lands_on_resolution() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 1, "Archivist of Oghma");
        let life = g.players[1].life;
        let dual = top(&mut g, 0, "Savannah");
        let plains = top(&mut g, 0, "Plains");
        let forest = top(&mut g, 0, "Forest");
        // Equal so far: X is 0. The library is searched and shuffled all the same.
        let order = g.players[0].library.clone();
        let cat = hand(&mut g, 0, "Oreskos Explorer");
        act(&mut g, Action::Cast(cat));
        let mut offers = Vec::new();
        run(&mut g, |g| {
            offers.push(g.legal_actions());
            first(g)
        });
        assert_eq!(offers, [vec![Action::No]]);
        assert_ne!(g.players[0].library, order);
        assert_eq!(searches_seen(&g, 1, life), 1);

        // Every opponent but seat 1 gets ahead once the trigger is on the stack (with two players,
        // seat 1 does); how far ahead doesn't matter.
        let cat = hand(&mut g, 0, "Oreskos Explorer");
        act(&mut g, Action::Cast(cat));
        while zone(&g, cat) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        let ahead: Vec<usize> = if n == 2 { vec![1] } else { vec![2, 3] };
        for &q in &ahead {
            for _ in 0..q {
                put(&mut g, q, "Island");
            }
        }
        let mut offered = Vec::new();
        let mut want = [Action::Pick(dual), Action::Pick(plains)].into_iter();
        run(&mut g, |g| {
            offered.push(picks(g).contains(&forest));
            want.next().unwrap()
        });
        assert_eq!(offered, vec![false; ahead.len()], "X searches, Plains cards only");
        assert_eq!(zone(&g, dual), Zone::Hand, "a nonbasic Plains");
        assert_eq!(zone(&g, plains) == Zone::Hand, n == 4);
    }
}

// ---- Memory Lapse ----

/// A spell card `owner` owns that `p` may cast from exile, with any mana.
fn stolen_spell(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let c = g.add_card(owner, cid(name), Zone::Exile);
    let o = &mut g.objects[c.0 as usize];
    o.playable = Some((p, u32::MAX));
    o.any_color_mana = true;
    c
}

/// Seat `q` casts Memory Lapse on `spell` and it resolves; what's under it stays on the stack.
fn lapse(g: &mut Game, q: usize, spell: ObjId) -> ObjId {
    let c = hand(g, q, "Memory Lapse");
    until_priority(g, q);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(obj(spell)));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
    assert_eq!(zone(g, c), Zone::Graveyard);
    c
}

#[test]
fn memory_lapse_puts_the_spell_on_top_of_its_owners_library() {
    for n in [2, 4] {
        for stolen in [false, true] {
            let owner = if stolen { far(n) } else { 0 };
            let mut g = game_n(n);
            let bears = if stolen {
                stolen_spell(&mut g, owner, 0, "Grizzly Bears")
            } else {
                hand(&mut g, 0, "Grizzly Bears")
            };
            let sizes: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            act(&mut g, Action::Cast(bears));
            assert_eq!(g.obj(bears).controller, 0);
            lapse(&mut g, 1, bears);
            assert!(g.items.is_empty());
            assert_eq!(g.players[owner].library.last(), Some(&bears), "{n} {stolen}");
            for p in 0..n {
                let more = usize::from(p == owner);
                assert_eq!(g.players[p].library.len(), sizes[p] + more, "seat {p}");
                assert!(!g.players[p].graveyard.contains(&bears));
            }
        }
    }
}

#[test]
fn memory_lapse_leaves_an_uncounterable_spell_on_the_stack() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let niv = hand(&mut g, 0, "Niv-Mizzet, Parun");
        act(&mut g, Action::Cast(niv));
        lapse(&mut g, 1, niv);
        assert_eq!(zone(&g, niv), Zone::Stack);
        assert_eq!(g.items.len(), 1, "where it was");
        settle(&mut g);
        assert_eq!(zone(&g, niv), Zone::Battlefield);
    }
}

#[test]
fn memory_lapse_on_a_copy_moves_no_card() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = far(n);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(q)));
        let twin = hand(&mut g, 0, "Twincast");
        act(&mut g, Action::Cast(twin));
        let mut guard = 0;
        while zone(&g, twin) != Zone::Graveyard || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::ChooseTarget(_) => Action::Target(obj(bolt)),
                _ => no_or_first(&g), // the copy keeps its target
            };
            act(&mut g, a);
        }
        assert_eq!(g.items.len(), 2, "the copy, over the Bolt");
        let sizes: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        lapse(&mut g, 1, bolt);
        assert_eq!(g.items.len(), 1, "the copy is gone");
        settle(&mut g);
        assert_eq!(g.players[q].life, 37, "only the Bolt itself");
        assert_eq!(zone(&g, bolt), Zone::Graveyard);
        for p in 0..n {
            assert_eq!(g.players[p].library.len(), sizes[p]);
        }
    }
}

#[test]
fn memory_lapse_on_a_flashback_spell_exiles_it() {
    let mut g = game2();
    let think = graveyard(&mut g, 0, "Think Twice");
    act(&mut g, Action::CastFlashback(think));
    lapse(&mut g, 1, think);
    assert_eq!(zone(&g, think), Zone::Exile, "CR 702.34a");
}

#[test]
fn memory_lapse_on_a_spell_cast_through_the_great_work_exiles_it() {
    let mut g = game2();
    let think = graveyard(&mut g, 0, "Think Twice");
    assert!(!g.legal_actions().contains(&Action::Cast(think)));
    // The Great Work's chapter III resolved this turn: cast for its mana cost, not its flashback.
    g.any_graveyard_spells_turn[0] = g.turn;
    act(&mut g, Action::Cast(think));
    assert_eq!(g.any_graveyard_casts.len(), 1);
    lapse(&mut g, 1, think);
    assert_eq!(zone(&g, think), Zone::Exile);
    assert!(g.any_graveyard_casts.is_empty(), "used up");
}

#[test]
fn memory_lapse_on_a_commander_and_its_countering_is_seen() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 1, "Baral, Chief of Compliance");
        let c = g.commanders[0].expect("a commander");
        act(&mut g, Action::Cast(c));
        let before = g.players[1].library.len();
        lapse(&mut g, 1, c);
        assert_eq!(zone(&g, c), Zone::Command, "CR 903.9");
        settle(&mut g);
        assert_eq!(
            g.players[1].library.len(),
            before - 1,
            "Baral: a spell was countered"
        );
    }
}

// ---- Oblation ----

/// Seat 0 casts Oblation on `x` and it resolves. Library and hand sizes before and after.
fn oblation(g: &mut Game, x: ObjId) -> Vec<(i64, i64)> {
    let sizes = |g: &Game| -> Vec<(i64, i64)> {
        let size = |p: usize| (g.players[p].library.len() as i64, g.players[p].hand.len() as i64);
        (0..g.n_players()).map(size).collect()
    };
    let c = hand(g, 0, "Oblation");
    act(g, Action::Cast(c));
    let before = sizes(g);
    let mut lands = 0;
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        let offered = object_targets(g);
        lands = offered.iter().filter(|&&c| g.def_of(c).types.land).count();
    }
    run(g, pick(vec![obj(x)]));
    assert_eq!(lands, 0, "nonland permanents only");
    let after = sizes(g);
    before
        .iter()
        .zip(after)
        .map(|(b, a)| (a.0 - b.0, a.1 - b.1))
        .collect()
}

#[test]
fn oblation_asks_the_owner_not_the_controller() {
    for n in [2, 4] {
        // Seat 0 controls the creature the far seat owns; then the far seat's own; then seat 0's.
        for (owner, stolen) in [(far(n), true), (far(n), false), (0, false)] {
            let mut g = game_n(n);
            let bears = put(&mut g, owner, "Grizzly Bears");
            if stolen {
                steal(&mut g, bears);
            }
            let order = g.players[owner].library.clone();
            let change = oblation(&mut g, bears);
            for p in 0..n {
                // One in and two out.
                let expected = if p == owner { (-1, 2) } else { (0, 0) };
                assert_eq!(change[p], expected, "{n}: seat {p}, owner {owner}");
            }
            // It may have been drawn again.
            assert!(matches!(zone(&g, bears), Zone::Library | Zone::Hand));
            assert_eq!(g.obj(bears).owner, owner);
            assert_ne!(g.players[owner].library[..20], order[..20], "shuffled");
        }
    }
}

#[test]
fn oblation_on_a_token_or_a_commander_still_draws_two() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = game_n(n);
        let maker = hand(&mut g, 0, "Unlucky Cabbage Merchant");
        cast_with(&mut g, maker, first);
        let food = tokens(&g, 0, "Food")[0];
        g.objects[food.0 as usize].controller = q; // seat 0 still owns it
        let order = g.players[0].library.clone();
        let change = oblation(&mut g, food);
        assert_eq!(change[0], (-2, 2), "a token goes nowhere: {n}");
        assert_eq!(change[q], (0, 0));
        assert!(!g.players[0].library.contains(&food));
        assert_eq!(tokens(&g, q, "Food").len(), 0);
        assert_ne!(g.players[0].library[..20], order[..20], "CR 701.24c");

        let c = g.commanders[0].expect("a commander");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(oblation(&mut g, c)[0], (-2, 2));
        assert_eq!(zone(&g, c), Zone::Command);
    }
}

// ---- Elixir of Immortality ----

#[test]
fn elixir_of_immortality_shuffles_itself_and_your_graveyard_in() {
    for n in [2, 4] {
        let q = far(n);
        for owner in [0, q] {
            let mut g = game_n(n);
            let elixir = put(&mut g, owner, "Elixir of Immortality");
            steal(&mut g, elixir);
            let mine = [
                graveyard(&mut g, 0, "Lightning Bolt"),
                graveyard(&mut g, 0, "Grizzly Bears"),
            ];
            let theirs = graveyard(&mut g, q, "Opt");
            let orders: Vec<Vec<ObjId>> = (0..n).map(|p| g.players[p].library.clone()).collect();
            act(&mut g, Action::Activate(elixir, 0));
            assert_eq!(zone(&g, elixir), Zone::Battlefield, "not a cost");
            settle(&mut g);
            assert_eq!(g.players[0].life, 45);
            for c in mine {
                assert!(g.players[0].library.contains(&c));
            }
            assert!(g.players[0].graveyard.is_empty());
            // The Elixir to its owner's library, the graveyard to yours (ruling, 2011-09-22).
            assert!(g.players[owner].library.contains(&elixir), "{n}: owner {owner}");
            assert_eq!(zone(&g, theirs), Zone::Graveyard, "yours only");
            for p in 0..n {
                let lib = &g.players[p].library;
                let same = lib[..20] == orders[p][..20];
                assert_eq!(same, p != 0 && p != owner, "seat {p}'s is shuffled");
            }
        }
    }
}

#[test]
fn elixir_of_immortality_destroyed_in_response() {
    for n in [2, 4] {
        let q = far(n);
        for owner in [0, q] {
            let mut g = game_n(n);
            let elixir = put(&mut g, owner, "Elixir of Immortality");
            steal(&mut g, elixir);
            let bolt = graveyard(&mut g, 0, "Lightning Bolt");
            let kill = hand(&mut g, 0, "Disenchant");
            act(&mut g, Action::Activate(elixir, 0));
            act(&mut g, Action::Cast(kill));
            run(&mut g, pick(vec![obj(elixir)]));
            assert_eq!(g.players[0].life, 45);
            assert_eq!(zone(&g, bolt), Zone::Library);
            // Only as a card of your graveyard, if it's yours (CR 400.7).
            let expected = if owner == 0 {
                Zone::Library
            } else {
                Zone::Graveyard
            };
            assert_eq!(zone(&g, elixir), expected, "{n}: owner {owner}");
        }
    }
}

// ---- Portent ----

/// Five different cards on top of `p`'s library, the top one first.
fn five(g: &mut Game, p: usize) -> [ObjId; 5] {
    let mut v = [
        "Opt",
        "Lightning Bolt",
        "Grizzly Bears",
        "Serra Angel",
        "Llanowar Elves",
    ]
    .map(|name| top(g, p, name));
    v.reverse();
    v
}

/// The top `k` cards of `p`'s library, the top one first.
fn tops(g: &Game, p: usize, k: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(k).copied().collect()
}

#[test]
fn portent_orders_any_players_top_three_and_may_have_them_shuffle() {
    for n in [2, 4] {
        for q in [0, far(n)] {
            for shuffle in [false, true] {
                let mut g = game_n(n);
                let [a, b, c, d, _] = five(&mut g, q);
                let orders: Vec<Vec<ObjId>> = (0..n).map(|p| g.players[p].library.clone()).collect();
                let card = hand(&mut g, 0, "Portent");
                act(&mut g, Action::Cast(card));
                act(&mut g, Action::Target(Target::Player(q)));
                let mut order = [c, a].into_iter();
                let mut asks = 0;
                run(&mut g, |g| {
                    assert_eq!(asked(g), 0, "the caster looks and chooses");
                    match &g.decision {
                        Some(Decision::ScryOrder { .. }) => {
                            assert!(!picks(g).contains(&d), "three cards");
                            Action::Pick(order.next().unwrap())
                        }
                        Some(Decision::LaneW4cSearch { ask, .. }) => {
                            asks += 1;
                            assert_eq!(**ask, W4cSearchAsk::MayHaveShuffle { player: q });
                            assert_eq!(tops(g, q, 4), [c, a, b, d], "put back first");
                            assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                            if shuffle {
                                Action::Yes
                            } else {
                                Action::No
                            }
                        }
                        other => panic!("{other:?}"),
                    }
                });
                assert_eq!((order.len(), asks), (0, 1));
                assert_eq!(tops(&g, q, 4) == [c, a, b, d], !shuffle);
                assert_eq!(g.players[q].library.len(), orders[q].len());
                for p in (0..n).filter(|&p| p != q) {
                    assert_eq!(g.players[p].library, orders[p], "seat {p}'s is untouched");
                }
            }
        }
    }
}

#[test]
fn portent_draws_once_at_the_next_turns_upkeep() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let card = hand(&mut g, 0, "Portent");
        cast_with(&mut g, card, pick(vec![Target::Player(far(n))]));
        let before = g.players[0].hand.len();
        // Seat 1's upkeep: whoever's turn is next, not the caster's.
        advance(&mut g, |g| {
            g.turn == 4 && g.step == Step::Upkeep && !g.items.is_empty()
        });
        assert_eq!(g.active, 1);
        assert_eq!(g.players[0].hand.len(), before, "a trigger, on the stack");
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + 1);
        turn_of(&mut g, 5, if n == 2 { 0 } else { 2 });
        let own_draw = usize::from(n == 2);
        assert_eq!(g.players[0].hand.len(), before + 1 + own_draw, "once");
    }
}

/// `p`'s library is just its top `k` cards.
fn cut_library(g: &mut Game, p: usize, k: usize) {
    let at = g.players[p].library.len() - k;
    let gone: Vec<ObjId> = g.players[p].library.drain(..at).collect();
    for c in gone {
        g.objects[c.0 as usize].zone = Zone::Exile;
        g.exile.push(c);
    }
}

#[test]
fn portent_on_a_small_library() {
    for k in 0..3 {
        let mut g = game_n(4);
        five(&mut g, 2);
        cut_library(&mut g, 2, k);
        let card = hand(&mut g, 0, "Portent");
        cast_with(&mut g, card, pick(vec![Target::Player(2)]));
        assert_eq!(g.players[2].library.len(), k);
        assert_eq!(zone(&g, card), Zone::Graveyard);
    }
}

// ---- Lim-Dûl's Vault ----

/// The cards `PayLifeLookAgain` is about, if that's what's asked.
fn looking(g: &Game) -> Option<Vec<ObjId>> {
    match &g.decision {
        Some(Decision::LaneW4cSearch { ask, .. }) => match ask.as_ref() {
            W4cSearchAsk::PayLifeLookAgain { cards, .. } => Some(cards.clone()),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn lim_duls_vault_looks_again_for_a_life_each_time_and_stops_when_you_say() {
    for n in [2, 4] {
        for again in 0..3usize {
            let mut g = game_n(n);
            five(&mut g, 0);
            five(&mut g, 0);
            let first_five = five(&mut g, 0);
            let before = g.players[0].library.clone();
            let life_before = life(&g);
            let vault = hand(&mut g, 0, "Lim-Dûl's Vault");
            act(&mut g, Action::Cast(vault));
            let mut looked: Vec<Vec<ObjId>> = Vec::new();
            let mut last: Vec<ObjId> = Vec::new();
            run(&mut g, |g| {
                assert_eq!(asked(g), 0);
                if let Some(cards) = looking(g) {
                    assert_eq!(cards, tops(g, 0, 5));
                    assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                    looked.push(cards);
                    return if looked.len() <= again {
                        Action::Yes
                    } else {
                        Action::No
                    };
                }
                match &g.decision {
                    // The first picked is the highest of them: put them back in the same order.
                    Some(Decision::BottomOrder { .. }) => first(g),
                    // The last picked first.
                    Some(Decision::ScryOrder { .. }) => {
                        let c = *picks(g).last().unwrap();
                        last.push(c);
                        Action::Pick(c)
                    }
                    other => panic!("{other:?}"),
                }
            });
            assert_eq!(looked.len(), again + 1);
            assert_eq!(looked[0], first_five);
            for (k, cards) in looked.iter().enumerate() {
                // The next five each time, none of them seen before.
                let at = before.len() - 5 * k;
                let mut expected = before[at - 5..at].to_vec();
                expected.reverse();
                assert_eq!(*cards, expected, "look {k}");
            }
            assert_eq!(g.players[0].life, life_before[0] - again as i32);
            assert_eq!(life(&g)[1..], life_before[1..]);
            // On top: the last five, as ordered. The rest was shuffled.
            assert_eq!(last.len(), 4);
            assert_eq!(tops(&g, 0, 4), last);
            assert!(looked[again].contains(&tops(&g, 0, 5)[4]));
            let lib = &g.players[0].library;
            assert_eq!(lib.len(), before.len());
            assert_ne!(lib[..20], before[..20], "shuffled");
        }
    }
}

#[test]
fn lim_duls_vault_stops_asking_a_player_who_cant_pay() {
    // One life: once. A life total that can't change (Teferi's Protection): never.
    for (life, locked, asks) in [(1, false, 1), (2, false, 2), (20, true, 0)] {
        let mut g = game_n(4);
        let first_five = five(&mut g, 0);
        g.players[0].life = life;
        if locked {
            g.life_locked_until[0] = Some(u32::MAX);
        }
        let vault = hand(&mut g, 0, "Lim-Dûl's Vault");
        act(&mut g, Action::Cast(vault));
        let mut n = 0;
        while zone(&g, vault) == Zone::Stack {
            n += usize::from(looking(&g).is_some());
            let a = match g.pending {
                Pending::Decide(_) => first(&g),
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(n, asks, "{life} life");
        if locked {
            assert_eq!(g.players[0].life, life);
            let mut top = tops(&g, 0, 5);
            let mut all = first_five.to_vec();
            top.sort_by_key(|c| c.0);
            all.sort_by_key(|c| c.0);
            assert_eq!(top, all, "still looked at and ordered");
        }
    }
}

#[test]
fn lim_duls_vault_with_a_small_library() {
    for k in 0..4 {
        let mut g = game2();
        five(&mut g, 0);
        cut_library(&mut g, 0, k);
        let vault = hand(&mut g, 0, "Lim-Dûl's Vault");
        act(&mut g, Action::Cast(vault));
        let mut asks = 0;
        run(&mut g, |g| match looking(g) {
            Some(cards) => {
                assert_eq!(cards.len(), k);
                asks += 1;
                if asks == 1 {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            None => first(g),
        });
        assert_eq!(asks, if k == 0 { 0 } else { 2 }, "{k} cards");
        assert_eq!(g.players[0].library.len(), k);
    }
}

#[test]
fn only_the_caster_sees_the_cards_under_lim_duls_vault() {
    for n in [2, 4] {
        let mut g = game_n(n);
        // Their names occur nowhere else, so a guess that keeps them gives them away.
        let cards = five(&mut g, 0);
        let vault = hand(&mut g, 0, "Lim-Dûl's Vault");
        act(&mut g, Action::Cast(vault));
        while looking(&g).is_none() {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.w4csearch_looked_at(0), cards);
        for p in 1..n {
            assert!(g.w4csearch_looked_at(p).is_empty(), "seat {p}");
        }
        // The actions name no card.
        assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
        let defs = |g: &Game| cards.map(|c| g.obj(c).def);
        let real = defs(&g);
        for p in 0..n {
            let kept = (0..20).all(|seed| {
                let mut guess = g.clone();
                guess.determinize(p, seed);
                defs(&guess) == real
            });
            assert_eq!(kept, p == 0, "what seat {p} is given to think with");
        }
        // Nor does the log, all the way through.
        run(&mut g, first_no_after_one_look());
        for e in &g.take_events() {
            if let Event::Moved { card, .. } | Event::Drew { card, .. } = e {
                assert!(!cards.contains(card), "{e:?}");
            }
        }
        assert!(g.w4csearch_looked_at(0).is_empty(), "no longer");
    }
}

/// `Yes` to the first look again, `No` after it.
fn first_no_after_one_look() -> impl FnMut(&Game) -> Action {
    let mut asks = 0;
    move |g| {
        if looking(g).is_none() {
            return first(g);
        }
        asks += 1;
        if asks == 1 {
            Action::Yes
        } else {
            Action::No
        }
    }
}

// ---- What a guess keeps ----

/// Whether `c` keeps its identity in every one of 20 guesses of what seat `p` can't see.
fn kept_in_guesses(g: &Game, p: usize, c: ObjId) -> bool {
    (0..20).all(|seed| {
        let mut guess = g.clone();
        guess.determinize(p, seed);
        guess.obj(c).def == g.obj(c).def
    })
}

#[test]
fn a_found_card_waiting_in_the_library_keeps_its_identity_in_a_guess() {
    for (card, names) in [
        ("Goblin Recruiter", ["Goblin Lackey", "Mogg Fanatic"]),
        ("Nissa's Pilgrimage", ["Forest", "Snow-Covered Forest"]),
    ] {
        let mut g = game_n(4);
        let [a, b] = names.map(|name| top(&mut g, 0, name));
        let unseen = top(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Cast(c));
        while !is_search(&g) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Pick(a));
        assert!(is_search(&g));
        assert_eq!(picks(&g), [b], "{card}");
        assert!(kept_in_guesses(&g, 0, a), "{card}");
        assert!(!kept_in_guesses(&g, 0, unseen), "{card}");
    }
}

#[test]
fn cards_put_in_order_in_anothers_library_keep_their_identity_in_a_guess() {
    let mut g = game_n(4);
    let [a, b, c, d, _] = five(&mut g, 2);
    let portent = hand(&mut g, 0, "Portent");
    act(&mut g, Action::Cast(portent));
    act(&mut g, Action::Target(Target::Player(2)));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Pick(c));
    assert!(matches!(g.decision, Some(Decision::ScryOrder { .. })));
    for x in [a, b, c] {
        assert!(kept_in_guesses(&g, 0, x), "the caster has seen it");
        assert!(!kept_in_guesses(&g, 2, x), "its owner hasn't");
    }
    assert!(!kept_in_guesses(&g, 0, d), "the fourth card");
}

// ---- Existing cards ----

#[test]
fn existing_attack_triggers_are_unchanged_by_the_attack_hook() {
    let play = |watch: bool| {
        let mut g = game2();
        g.w4csearch.attack_watch = watch;
        let riders = [
            put(&mut g, 0, "Hellrider"),
            put(&mut g, 0, "Hero of Bladehold"),
            put(&mut g, 0, "Grizzly Bears"),
        ];
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        for c in riders {
            act(&mut g, Action::Attack(c));
        }
        act(&mut g, Action::FinishAttacks);
        let waiting = g.items.len() + g.triggered.len();
        settle(&mut g);
        let soldiers = g.permanents(0).filter(|&x| g.is_token(x)).count();
        (waiting, soldiers, life(&g), g.take_events().len(), g.rng_state())
    };
    let plain = play(false);
    assert_eq!(
        (plain.1, plain.2[1]),
        (2, 37),
        "one damage for each of the three attackers"
    );
    assert_eq!(play(true), plain);
}

#[test]
fn an_existing_search_is_unchanged() {
    // The hook in `finish_search` does nothing for it, with this lane's cards in play.
    for n in [2, 4] {
        let mut g = game_n(n);
        let merchant = put(&mut g, 0, "Unlucky Cabbage Merchant");
        put(&mut g, far(n), "Archivist of Oghma");
        let life = g.players[far(n)].life;
        let forest = top(&mut g, 0, "Forest");
        let growth = hand(&mut g, 0, "Rampant Growth");
        act(&mut g, Action::Cast(growth));
        assert_eq!(find(&mut g, &[forest]), [0]);
        assert_eq!(zone(&g, forest), Zone::Battlefield);
        assert_eq!(zone(&g, merchant), Zone::Battlefield);
        assert_eq!(searches_seen(&g, far(n), life), 1);
    }
}
