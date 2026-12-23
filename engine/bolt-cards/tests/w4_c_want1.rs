//! Cards push 4, engine lane want1. Scripts in src/scripts/w4_c_want1.rs, engine in bolt-core
//! game/w4c_want1.rs. Helpers as in the other lanes' tests.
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

/// The seat an opponent's part is played from: seat 2 at four seats.
fn far(seats: usize) -> usize {
    if seats == 4 {
        2
    } else {
        1
    }
}

fn loyalty(g: &Game, x: ObjId) -> i32 {
    g.obj(x).loyalty
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, p, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn tap_lands(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// Activates `w`'s loyalty ability `n` and resolves everything (first legal answers).
fn activate(g: &mut Game, w: ObjId, n: usize) {
    act(g, Action::Loyalty(w, n));
    settle(g);
}

/// Passes until seat `p` has priority with an empty stack in `turn`'s step `step`.
fn priority_in(g: &mut Game, turn: u32, step: Step, p: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        g.turn == turn && g.step == step && g.items.is_empty() && g.pending == Pending::Priority(p)
    });
}

#[test]
fn loyal_tutor_puts_a_planeswalker_card_on_top() {
    supported("Loyal Tutor");
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let jace = g.add_card(0, cid("Jace, Reality Sculptor"), Zone::Library);
        let chandra = g.add_card(0, cid("Chandra, Chill of Compliance"), Zone::Library);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let before = g.players[0].library.len();
        let tutor = hand(&mut g, 0, "Loyal Tutor");
        let mut asked = 0;
        cast_with(&mut g, tutor, |g| {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Pick(jace)) && l.contains(&Action::Pick(chandra)));
            assert!(!l.contains(&Action::Pick(bears)), "{seats}: planeswalkers only");
            asked += 1;
            Action::Pick(jace)
        });
        assert_eq!(asked, 1, "{seats}: you choose");
        assert_eq!(g.players[0].library.last(), Some(&jace), "{seats}");
        assert_eq!(
            g.players[0].library.len(),
            before,
            "{seats}: it stays in the library"
        );
        assert_eq!(g.obj(tutor).zone, Zone::Graveyard);
    }
}

#[test]
fn overwrite_the_multiverse_counts_what_it_exiled() {
    supported("Overwrite the Multiverse");
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let mut all = vec![put(&mut g, 0, "Colossal Dreadmaw")];
        for p in 0..seats {
            all.push(put(&mut g, p, "Grizzly Bears"));
        }
        let relic = put(&mut g, far(seats), "Doubling Season"); // not a creature, and not yours
        let card = hand(&mut g, 0, "Overwrite the Multiverse");
        cast_with(&mut g, card, first);
        for x in all {
            assert_eq!(g.obj(x).zone, Zone::Exile, "{seats}");
        }
        assert_eq!(g.obj(relic).zone, Zone::Battlefield);
        let jaces = tokens(&g, 0, "Jace");
        assert_eq!(jaces.len(), 1, "{seats}");
        assert_eq!(loyalty(&g, jaces[0]), seats as i32 + 1, "{seats}");
        for p in 1..seats {
            assert!(tokens(&g, p, "Jace").is_empty());
        }
    }
}

#[test]
fn overwrite_the_multiverse_with_no_creatures() {
    for seats in [2, 4] {
        // X is 0: the new Jace has no loyalty and goes at once.
        let mut g = game_n(seats);
        let card = hand(&mut g, 0, "Overwrite the Multiverse");
        cast_with(&mut g, card, first);
        assert!(tokens(&g, 0, "Jace").is_empty(), "{seats}");
        assert_eq!(g.obj(card).zone, Zone::Graveyard, "{seats}: it resolved");

        // A Jace token already there gets nothing and stays.
        let first_one = hand(&mut g, 0, "No Admittance");
        cast_with(&mut g, first_one, pick(vec![Target::Player(far(seats))]));
        let jace = tokens(&g, 0, "Jace")[0];
        turn_of(&mut g, 3 + seats as u32, 0);
        let card = hand(&mut g, 0, "Overwrite the Multiverse");
        cast_with(&mut g, card, |g| panic!("{seats}: asked {:?}", g.decision));
        assert_eq!(g.obj(card).zone, Zone::Graveyard, "{seats}");
        assert_eq!(tokens(&g, 0, "Jace"), [jace], "{seats}");
        assert_eq!(loyalty(&g, jace), 1, "{seats}");
    }
}

#[test]
fn empower_jace_asks_which_jace_token_and_skips_a_jace_card() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 12);
        let card = walker(&mut g, 0, "Jace, Reality Sculptor", 5);
        let theirs = far(seats);
        let first_one = hand(&mut g, 0, "Jace's Machinations");
        cast_with(&mut g, first_one, first);
        let a = tokens(&g, 0, "Jace")[0];
        let def = g.obj(a).def;
        let b = g.add_card(0, def, Zone::Battlefield);
        g.objects[b.0 as usize].loyalty = 1;
        let other = g.add_card(theirs, def, Zone::Battlefield);
        g.objects[other.0 as usize].loyalty = 1;
        let again = hand(&mut g, 0, "Jace's Machinations");
        let mut asked = 0;
        cast_with(&mut g, again, |g| {
            assert_eq!(g.pending, Pending::Decide(0));
            let mut l = g.legal_actions();
            l.sort_by_key(|a| format!("{a:?}"));
            let mut want = vec![Action::Pick(a), Action::Pick(b)];
            want.sort_by_key(|a| format!("{a:?}"));
            assert_eq!(l, want, "{seats}: your Jace tokens");
            asked += 1;
            Action::Pick(b)
        });
        assert_eq!(asked, 1, "{seats}");
        assert_eq!((loyalty(&g, a), loyalty(&g, b)), (8, 9), "{seats}");
        assert_eq!((loyalty(&g, card), loyalty(&g, other)), (5, 1), "{seats}");
        assert_eq!(tokens(&g, 0, "Jace").len(), 2, "{seats}: no third one");
    }
}

#[test]
fn empower_jace_under_doubling_season() {
    // Two Jace tokens are created, and only the one you choose gets twice the counters.
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Doubling Season");
        let card = hand(&mut g, 0, "Jace's Machinations");
        let mut asked = 0;
        cast_with(&mut g, card, |g| {
            asked += 1;
            first(g)
        });
        assert_eq!(asked, 1, "{seats}");
        let jaces = tokens(&g, 0, "Jace");
        assert_eq!(jaces.len(), 1, "{seats}: the other had no loyalty");
        assert_eq!(loyalty(&g, jaces[0]), 16, "{seats}");
    }
}

#[test]
fn the_jace_token_is_blue_with_its_two_abilities() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let card = hand(&mut g, 0, "Jace's Machinations");
        cast_with(&mut g, card, first);
        let jace = tokens(&g, 0, "Jace")[0];
        assert_eq!(loyalty(&g, jace), 8, "{seats}");
        let t = g.types_of(jace);
        assert!(t.planeswalker && !t.creature && !t.legendary);
        assert!(g.has_subtype(jace, "Jace"));
        assert_eq!(g.def_of(jace).colors, [false, true, false, false, false]);
        let costs: Vec<i32> = g.def_of(jace).loyalty_abilities.iter().map(|a| a.0).collect();
        assert_eq!(costs, [-1, -3]);
        let cards = g.players[0].hand.len();
        activate(&mut g, jace, 1);
        assert_eq!(
            (g.players[0].hand.len(), loyalty(&g, jace)),
            (cards + 1, 5),
            "{seats}"
        );
    }
}

#[test]
fn jaces_machinations_lets_jaces_act_on_another_players_turn() {
    supported("Jace's Machinations");
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let card = walker(&mut g, 0, "Jace, Reality Sculptor", 5);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 3);
        let spell = hand(&mut g, 0, "Jace's Machinations");
        let theirs = far(seats);
        let turn = 3 + theirs as u32;
        // Another player's turn: nothing yet.
        priority_in(&mut g, turn, Step::Main1, 0);
        assert_eq!(g.active, theirs);
        assert!(!can(&g, Action::Loyalty(card, 0)), "{seats}");
        cast_with(&mut g, spell, first);
        let jace = tokens(&g, 0, "Jace")[0];
        priority_in(&mut g, turn, Step::Main1, 0);
        for n in [0, 1] {
            assert!(can(&g, Action::Loyalty(jace, n)), "{seats}: ability {n}");
        }
        assert!(can(&g, Action::Loyalty(card, 0)), "{seats}: any Jace of yours");
        assert!(!can(&g, Action::Loyalty(chandra, 0)), "{seats}: Jaces only");
        // Also with something on the stack; still once each turn.
        act(&mut g, Action::Loyalty(jace, 1));
        assert!(can(&g, Action::Loyalty(card, 0)), "{seats}: at instant speed");
        settle(&mut g);
        assert_eq!(loyalty(&g, jace), 5);
        priority_in(&mut g, turn, Step::Main1, 0);
        assert!(!can(&g, Action::Loyalty(jace, 0)), "{seats}: once each turn");
        // "Until end of turn": not in your own upkeep or the next player's turn.
        priority_in(&mut g, turn + 1, Step::Upkeep, 0);
        assert!(!can(&g, Action::Loyalty(jace, 0)), "{seats}: it's over");
    }
}

#[test]
fn jace_reality_sculptor_empowers_by_your_islands() {
    supported("Jace, Reality Sculptor");
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let jace = walker(&mut g, 0, "Jace, Reality Sculptor", 5);
        put(&mut g, far(seats), "Island"); // not yours
        put(&mut g, 0, "Island"); // your sixth
        activate(&mut g, jace, 0);
        assert_eq!(loyalty(&g, jace), 6, "{seats}: the card gets only its own +1");
        let token = tokens(&g, 0, "Jace")[0];
        assert_eq!(loyalty(&g, token), 6, "{seats}");
    }
}

#[test]
fn jace_reality_sculptor_weakens_attackers_until_your_next_turn() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let jace = walker(&mut g, 0, "Jace, Reality Sculptor", 9);
        let [a, b, c] = [(); 3].map(|()| put(&mut g, 1, "Colossal Dreadmaw"));
        activate(&mut g, jace, 1);
        assert_eq!(loyalty(&g, jace), 6);
        assert_eq!(g.power(a), 6, "{seats}: only as it attacks");
        advance(&mut g, |g| {
            g.turn == 4 && g.pending == Pending::DeclareAttackers(1)
        });
        act(&mut g, Action::AttackPlaneswalker(b, jace));
        if seats == 4 {
            act(&mut g, Action::AttackPlayer(a, 0));
            act(&mut g, Action::AttackPlayer(c, 2));
        } else {
            act(&mut g, Action::Attack(a));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!((g.power(a), g.toughness(a)), (1, 6), "{seats}: attacks you");
        assert_eq!(
            (g.power(b), g.toughness(b)),
            (1, 6),
            "{seats}: attacks your planeswalker"
        );
        // At two seats `c` doesn't attack; attacking someone else is shown at four.
        let why = if seats == 4 {
            "attacks someone else"
        } else {
            "doesn't attack"
        };
        assert_eq!(g.power(c), 6, "{seats}: {why}");
        advance(&mut g, |g| g.turn == 5);
        assert_eq!(g.power(a), 6, "{seats}: until end of turn");
        assert_eq!(life(&g)[0], 39, "{seats}");
        assert_eq!(loyalty(&g, jace), 5, "{seats}");

        // Your next turn came: no more.
        let mine = 3 + seats as u32;
        turn_of(&mut g, mine, 0);
        advance(&mut g, |g| {
            g.turn == mine + 1 && g.pending == Pending::DeclareAttackers(1)
        });
        if seats == 4 {
            act(&mut g, Action::AttackPlayer(a, 0));
        } else {
            act(&mut g, Action::Attack(a));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(a), 6, "{seats}: it's over");
    }
}

#[test]
fn jace_reality_sculptors_watch_outlasts_him() {
    // His -3 with 3 loyalty: he's gone, the ability still triggers for you.
    for seats in [2, 4] {
        let mut g = multi(seats);
        let jace = walker(&mut g, 0, "Jace, Reality Sculptor", 3);
        let q = far(seats);
        let a = put(&mut g, q, "Colossal Dreadmaw");
        activate(&mut g, jace, 1);
        assert_eq!(g.obj(jace).zone, Zone::Graveyard, "{seats}");
        let turn = 3 + q as u32;
        advance(&mut g, |g| {
            g.turn == turn && g.pending == Pending::DeclareAttackers(q)
        });
        if seats == 4 {
            act(&mut g, Action::AttackPlayer(a, 0));
        } else {
            act(&mut g, Action::Attack(a));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(a), 1, "{seats}");
    }
}

#[test]
fn jace_reality_sculptor_leaves_each_opponent_one_card() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let jace = walker(&mut g, 0, "Jace, Reality Sculptor", 5);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 30);
        assert!(
            !can(&g, Action::Loyalty(jace, 2)),
            "{seats}: Chandra's don't count"
        );
        let card = hand(&mut g, 0, "Jace's Machinations");
        cast_with(&mut g, card, first);
        let token = tokens(&g, 0, "Jace")[0];
        g.objects[token.0 as usize].loyalty = 19;
        assert!(!can(&g, Action::Loyalty(jace, 2)), "{seats}: 24");
        g.objects[token.0 as usize].loyalty = 20;
        assert!(can(&g, Action::Loyalty(jace, 2)), "{seats}: 25");
        let bottoms: Vec<ObjId> = (0..seats).map(|p| g.players[p].library[0]).collect();
        let mine = g.players[0].library.clone();
        activate(&mut g, jace, 2);
        for p in 1..seats {
            assert_eq!(g.players[p].library, [bottoms[p]], "{seats}: seat {p}");
        }
        assert_eq!(g.players[0].library, mine, "{seats}");
        assert_eq!((loyalty(&g, jace), loyalty(&g, chandra)), (5, 30));
    }
}

#[test]
fn chandra_surveils_a_noncreature_card_into_your_hand() {
    supported("Chandra, Chill of Compliance");
    for seats in [2, 4] {
        for (name, answer, to) in [
            ("Divination", Action::Yes, Zone::Hand),
            ("Divination", Action::No, Zone::Library),
            ("Grizzly Bears", Action::Yes, Zone::Graveyard),
            ("Island", Action::Yes, Zone::Graveyard),
        ] {
            let mut g = game_n(seats);
            let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 3);
            let old = graveyard(&mut g, 0, "Divination"); // not "this way"
            let c = on_top(&mut g, 0, name);
            act(&mut g, Action::Loyalty(chandra, 0));
            run(&mut g, |g| {
                assert_eq!(g.pending, Pending::Decide(0));
                answer
            });
            assert_eq!(g.obj(c).zone, to, "{seats}: {name} {answer:?}");
            assert_eq!(g.obj(old).zone, Zone::Graveyard, "{seats}");
            assert_eq!(loyalty(&g, chandra), 4);
        }
    }
}

#[test]
fn chandras_blue_mana_is_for_noncreature_spells() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 3);
        tap_lands(&mut g, 0);
        let opt = hand(&mut g, 0, "Opt"); // {U}
        let turtle = hand(&mut g, 0, "Aegis Turtle"); // {U}, a creature
        assert!(!can(&g, Action::Cast(opt)));
        activate(&mut g, chandra, 1);
        assert!(can(&g, Action::Cast(opt)), "{seats}");
        assert!(
            !can(&g, Action::Cast(turtle)),
            "{seats}: not for a creature spell"
        );
        cast_with(&mut g, opt, first);
        let second = hand(&mut g, 0, "Opt");
        assert!(!can(&g, Action::Cast(second)), "{seats}: one {{U}}");
    }
}

#[test]
fn chandra_taps_and_stuns_for_x() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 5);
        let q = far(seats);
        let a = put(&mut g, q, "Colossal Dreadmaw");
        let relic = put(&mut g, q, "Sol Ring");
        let land = g.permanents(q).find(|&x| g.types_of(x).land).unwrap();
        act(&mut g, Action::Loyalty(chandra, 2));
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => {
                let on = object_targets(g);
                assert!(
                    on.contains(&a) && on.contains(&relic) && !on.contains(&land),
                    "{seats}"
                );
                assert!(!on.contains(&chandra));
                Action::Target(Target::Object(a))
            }
            _ => {
                assert!(can(g, Action::Amount(5)) && !can(g, Action::Amount(6)), "{seats}");
                Action::Amount(2)
            }
        });
        assert_eq!(loyalty(&g, chandra), 3, "{seats}");
        assert!(g.obj(a).tapped && g.obj(a).stun == 2, "{seats}");
        assert!(!g.obj(relic).tapped);
        // Its next untap step takes one of them instead.
        turn_of(&mut g, 3 + q as u32, q);
        assert!(g.obj(a).tapped && g.obj(a).stun == 1, "{seats}");
    }
}

#[test]
fn chandras_emblem_draws_for_each_of_your_spells() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 6);
        activate(&mut g, chandra, 3);
        assert_eq!(g.obj(chandra).zone, Zone::Graveyard, "{seats}");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let cards = g.players[0].hand.len();
        cast_with(&mut g, bears, first);
        assert_eq!(g.players[0].hand.len(), cards, "{seats}: one out, one drawn");
        // An opponent's spell is not yours.
        let q = far(seats);
        turn_of(&mut g, 3 + q as u32, q);
        let theirs = hand(&mut g, q, "Grizzly Bears");
        let mine = g.players[0].hand.len();
        cast_with(&mut g, theirs, first);
        assert_eq!(g.players[0].hand.len(), mine, "{seats}");
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// A game in which seat `far(seats)` has just cast Grizzly Bears on its own turn and seat 0 has
/// priority. Seat 0 has `mine` on the battlefield and `held` in hand, with a Countersculpt.
fn bears_on_the_stack(seats: usize, mine: &[&str], held: &[&str]) -> (Game, ObjId, ObjId) {
    let mut g = game_n(seats);
    for name in mine {
        walker(&mut g, 0, name, 5);
    }
    for name in held {
        hand(&mut g, 0, name);
    }
    let q = far(seats);
    turn_of(&mut g, 3 + q as u32, q);
    let sculpt = hand(&mut g, 0, "Countersculpt");
    let bears = hand(&mut g, q, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(bears).zone, Zone::Stack);
    (g, sculpt, bears)
}

#[test]
fn countersculpt_costs_one_more_without_a_jace() {
    supported("Countersculpt");
    for seats in [2, 4] {
        // A changeling is no Jace: that's a planeswalker type.
        let (mut g, sculpt, bears) = bears_on_the_stack(seats, &["Changeling Outcast"], &["Divination"]);
        assert!(!can(&g, Action::CastKicked(sculpt)), "{seats}: nothing to behold");
        let lands = untapped_lands(&g, 0);
        cast_with(&mut g, sculpt, pick(vec![Target::Object(bears)]));
        assert_eq!(lands - untapped_lands(&g, 0), 3, "{seats}");
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{seats}: countered");
        let jace = tokens(&g, 0, "Jace")[0];
        assert_eq!(loyalty(&g, jace), 1, "{seats}");
    }
}

#[test]
fn countersculpt_beholds_a_jace_you_control_or_hold() {
    for seats in [2, 4] {
        for (mine, held) in [
            (vec!["Jace, Reality Sculptor"], vec![]),
            (vec![], vec!["Jace, Reality Sculptor"]),
        ] {
            let (mut g, sculpt, bears) = bears_on_the_stack(seats, &mine, &held);
            assert!(can(&g, Action::Cast(sculpt)), "{seats}: or pay, as you like");
            let (lands, cards) = (untapped_lands(&g, 0), g.players[0].hand.len());
            act(&mut g, Action::CastKicked(sculpt));
            run(&mut g, pick(vec![Target::Object(bears)]));
            assert_eq!(lands - untapped_lands(&g, 0), 2, "{seats}");
            assert_eq!(
                g.players[0].hand.len(),
                cards - 1,
                "{seats}: a revealed Jace stays"
            );
            assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{seats}");
            assert_eq!(loyalty(&g, tokens(&g, 0, "Jace")[0]), 1, "{seats}");
        }
    }
}

#[test]
fn way_of_the_mind_sculptor_draws_for_two_or_more_removed() {
    supported("Way of the Mind Sculptor");
    for seats in [2, 4] {
        // (ability of the Jace token, cards drawn in all)
        for (n, drawn) in [(0, 0), (1, 2)] {
            let mut g = game_n(seats);
            let way = hand(&mut g, 0, "Way of the Mind Sculptor");
            cast_with(&mut g, way, first);
            let jace = tokens(&g, 0, "Jace")[0];
            assert_eq!(loyalty(&g, jace), 5, "{seats}");
            let cards = g.players[0].hand.len();
            activate(&mut g, jace, n);
            assert_eq!(g.players[0].hand.len(), cards + drawn, "{seats}: ability {n}");
        }
    }
}

#[test]
fn way_of_the_mind_sculptor_counts_x_and_only_your_abilities() {
    for seats in [2, 4] {
        for (x, drawn) in [(1, 0), (2, 1)] {
            let mut g = game_n(seats);
            put(&mut g, 0, "Way of the Mind Sculptor");
            settle(&mut g);
            let q = far(seats);
            let mine = walker(&mut g, 0, "Chandra, Chill of Compliance", 5);
            let theirs = walker(&mut g, q, "Chandra, Chill of Compliance", 5);
            let bears = put(&mut g, q, "Grizzly Bears");
            let stun = |g: &Game| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(Target::Object(bears)),
                _ => Action::Amount(x),
            };
            let cards = g.players[0].hand.len();
            act(&mut g, Action::Loyalty(mine, 2));
            run(&mut g, stun);
            assert_eq!(g.players[0].hand.len(), cards + drawn, "{seats}: X = {x}");
            turn_of(&mut g, 3 + q as u32, q);
            let hands = |g: &Game| (g.players[0].hand.len(), g.players[q].hand.len());
            let before = hands(&g);
            act(&mut g, Action::Loyalty(theirs, 2));
            run(&mut g, stun);
            assert_eq!(hands(&g), before, "{seats}: an opponent's ability");
        }
    }
}

#[test]
fn a_changeling_gets_no_loyalty() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        // A token with every creature type: Jace isn't one.
        let nexus = put(&mut g, 0, "Maskwood Nexus");
        act(&mut g, Action::Activate(nexus, 0));
        settle(&mut g);
        let changeling = g.permanents(0).find(|&x| g.is_token(x)).unwrap();
        let card = hand(&mut g, 0, "Jace's Machinations");
        cast_with(&mut g, card, |g| panic!("{seats}: asked {:?}", g.decision));
        assert_eq!(loyalty(&g, tokens(&g, 0, "Jace")[0]), 8, "{seats}");
        assert_eq!(loyalty(&g, changeling), 0, "{seats}");
    }
}

/// The older cards that empower Jace, with their N.
const OLDER: [(&str, i32); 4] = [
    ("Keeper of the Quiet Hour", 2),
    ("Theorist's Proxy", 3),
    ("Mindseeker Oculus", 4),
    ("Way of the Healer", 5),
];

/// Seat 0 casts `card` with `other` on seat `p`'s battlefield: the loyalty of seat 0's Jace tokens,
/// and how often seat 0 was asked.
fn empowered_with(seats: usize, card: &str, p: usize, other: &str) -> (Vec<i32>, i32) {
    supported(card);
    let mut g = game_n(seats);
    put(&mut g, p, other);
    let c = hand(&mut g, 0, card);
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        assert_eq!(g.pending, Pending::Decide(0), "{card}");
        let kind = g.lppb.g13.pick.as_ref().map(|k| format!("{:?}", k.kind));
        assert_eq!(
            kind.as_deref(),
            Some("JaceToken"),
            "{card}: the question players know"
        );
        asked += 1;
        first(g)
    });
    let jaces = tokens(&g, 0, "Jace");
    (jaces.iter().map(|&j| loyalty(&g, j)).collect(), asked)
}

#[test]
fn older_empower_jace_cards_know_doubling_season() {
    // Two Jace tokens are created; the one you choose gets twice the counters, the other goes.
    for seats in [2, 4] {
        for (card, n) in OLDER {
            let got = empowered_with(seats, card, 0, "Doubling Season");
            assert_eq!(got, (vec![2 * n], 1), "{seats}: {card}");
            let got = empowered_with(seats, card, far(seats), "Doubling Season");
            assert_eq!(got, (vec![n], 0), "{seats}: {card}, an opponent's");
        }
    }
}

#[test]
fn older_empower_jace_cards_know_laezel() {
    for seats in [2, 4] {
        for (card, n) in OLDER {
            let got = empowered_with(seats, card, 0, "Lae'zel, Vlaakith's Champion");
            assert_eq!(got, (vec![n + 1], 0), "{seats}: {card}");
            let got = empowered_with(seats, card, far(seats), "Lae'zel, Vlaakith's Champion");
            assert_eq!(got, (vec![n], 0), "{seats}: {card}, an opponent's");
        }
    }
}

#[test]
fn older_empower_jace_cards_know_vorinclex() {
    for seats in [2, 4] {
        for (card, n) in OLDER {
            let got = empowered_with(seats, card, 0, "Vorinclex, Monstrous Raider");
            assert_eq!(got, (vec![2 * n], 0), "{seats}: {card}");
            // Half, rounded down.
            let got = empowered_with(seats, card, far(seats), "Vorinclex, Monstrous Raider");
            assert_eq!(got, (vec![n / 2], 0), "{seats}: {card}, an opponent's");
        }
    }
}

#[test]
fn an_older_card_empowers_jace_before_its_next_line() {
    // Protege's Awakening: "Empower Jace 6." and then "Draw a card."
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Doubling Season");
        let card = hand(&mut g, 0, "Protege's Awakening");
        let before = g.players[0].hand.len() - 1;
        let mut asked = 0;
        cast_with(&mut g, card, |g| {
            assert_eq!(g.players[0].hand.len(), before, "{seats}: nothing drawn yet");
            asked += 1;
            first(g)
        });
        assert_eq!(asked, 1, "{seats}");
        assert_eq!(g.players[0].hand.len(), before + 1, "{seats}");
        assert_eq!(loyalty(&g, tokens(&g, 0, "Jace")[0]), 12, "{seats}");
    }
}

#[test]
fn no_loyalty_counters_are_no_counters_put() {
    // An opponent's Vorinclex halves 1 to 0: nothing was put on the Jace token, here a creature too.
    for seats in [2, 4] {
        for (vorinclex, drawn) in [(false, 1), (true, 0)] {
            let mut g = game_n(seats);
            let card = hand(&mut g, 0, "Jace's Machinations");
            cast_with(&mut g, card, first);
            let jace = tokens(&g, 0, "Jace")[0];
            turn_of(&mut g, 3 + seats as u32, 0);
            put(&mut g, 0, "Danny Pink"); // draws for a creature's first counters each turn
            if vorinclex {
                put(&mut g, far(seats), "Vorinclex, Monstrous Raider");
            }
            let turn = g.turn;
            g.objects[jace.0 as usize].eot_creature = Some((turn, 1, 9, "Construct", Keywords::NONE));
            let before = loyalty(&g, jace);
            let card = hand(&mut g, 0, "No Admittance");
            let cards = g.players[0].hand.len() - 1;
            cast_with(&mut g, card, pick(vec![Target::Player(far(seats))]));
            assert_eq!(loyalty(&g, jace), before + drawn, "{seats}");
            assert_eq!(g.players[0].hand.len(), cards + drawn as usize, "{seats}");
        }
    }
}

#[test]
fn chandras_blue_mana_pays_for_a_bestowed_card() {
    // CR 702.103b: cast bestowed it's an Aura spell, not a creature spell.
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let chandra = walker(&mut g, 0, "Chandra, Chill of Compliance", 3);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let card = hand(&mut g, 0, "Nighthowler"); // {1}{B}{B}, bestow {2}{B}{B}
        tap_lands(&mut g, 0);
        let swamps = named(&g, 0, "Swamp");
        for &s in &swamps[..2] {
            g.objects[s.0 as usize].tapped = false;
        }
        activate(&mut g, chandra, 1);
        assert!(
            !can(&g, Action::Cast(card)),
            "{seats}: not for the creature spell"
        );
        assert!(!can(&g, Action::CastAlternative(card)), "{seats}: one short");
        g.objects[swamps[2].0 as usize].tapped = false;
        assert!(can(&g, Action::CastAlternative(card)), "{seats}");
        act(&mut g, Action::CastAlternative(card));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(
            g.obj(card).attached_to.map(|a| a.0),
            Some(bears),
            "{seats}: paid and bestowed"
        );
        assert_eq!(untapped_lands(&g, 0), 0, "{seats}");
        let opt = hand(&mut g, 0, "Opt");
        assert!(!can(&g, Action::Cast(opt)), "{seats}: the {{U}} is spent");
    }
}

/// The other ways the older cards empower Jace, with their N and the damage they deal to `far`.
const OTHER_WAYS: [(&str, i32, i32); 6] = [
    ("Fatehold Charm", 2, 0),        // a mode
    ("Vraska's Final Mercy", 6, 0),  // a mode
    ("Campus Crier", 2, 0),          // from the graveyard, its source exiled
    ("Plan for All Outcomes", 1, 0), // a cast trigger
    ("No Admittance", 1, 3),         // the line after a target
    ("Tam's Resistance", 4, 0),      // the same, with no target chosen
];

/// Seat 0 empowers Jace with `card` and has `other`: the loyalty of its Jace tokens, how often it was
/// asked which, and the damage dealt to seat `far(seats)`.
fn other_way(seats: usize, card: &str, other: &str) -> (Vec<i32>, i32, i32) {
    supported(card);
    let mut g = game_n(seats);
    let q = far(seats);
    if !other.is_empty() {
        put(&mut g, 0, other);
    }
    let start = match card {
        "Campus Crier" => Action::Activate(graveyard(&mut g, 0, card), 0),
        "Plan for All Outcomes" => {
            put(&mut g, 0, card);
            Action::Cast(hand(&mut g, 0, "Opt"))
        }
        "Fatehold Charm" => Action::CastModal(hand(&mut g, 0, card), 0),
        "Vraska's Final Mercy" => Action::CastModal(hand(&mut g, 0, card), 1),
        _ => Action::Cast(hand(&mut g, 0, card)),
    };
    act(&mut g, start);
    let mut asked = 0;
    run(&mut g, |g| {
        let jace = g.lppb.g13.pick.as_ref().map(|k| format!("{:?}", k.kind));
        if g.pending == Pending::Decide(0) && jace.as_deref() == Some("JaceToken") {
            asked += 1;
        }
        let l = g.legal_actions();
        let at = Action::Target(Target::Player(q));
        if l.contains(&at) {
            at
        } else if g.pending == Pending::ChooseTarget(0) {
            // Tam's Resistance: up to one target, none here.
            *l.iter().find(|a| !matches!(a, Action::Target(_))).unwrap()
        } else {
            l[0]
        }
    });
    let jaces = tokens(&g, 0, "Jace");
    let loyal = jaces.iter().map(|&j| loyalty(&g, j)).collect();
    (loyal, asked, 40 - g.players[q].life)
}

#[test]
fn every_way_to_empower_jace_works_the_same() {
    for seats in [2, 4] {
        for (card, n, damage) in OTHER_WAYS {
            let got = other_way(seats, card, "");
            assert_eq!(got, (vec![n], 0, damage), "{seats}: {card}");
            // Two tokens; the one not chosen has no loyalty and goes.
            let got = other_way(seats, card, "Parallel Lives");
            assert_eq!(got, (vec![n], 1, damage), "{seats}: {card}, Parallel Lives");
            // It deals that much damage for the counters.
            let got = other_way(seats, card, "All Will Be One");
            assert_eq!(got, (vec![n], 0, damage + n), "{seats}: {card}, All Will Be One");
        }
    }
}
