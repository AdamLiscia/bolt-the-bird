//! Cards push 4, engine lane ones2. Scripts in src/scripts/w4_c_ones2.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_ONES2_SCRIPTED;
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

fn table(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

/// Plays on until `done`, declaring as little as the rules allow and turning every offer down.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// `turn_of`, declaring as little as the rules allow and turning every offer and payment down.
fn turn_of_no(g: &mut Game, turn: u32, q: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Seat `p` declares attackers on turn `turn`.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

/// Declares these attacks and plays combat out, with no blocks.
fn fight(g: &mut Game, attacks: &[Action]) {
    for &a in attacks {
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    on_until(g, |g| g.step == Step::Main2);
}

fn can(l: &[Action], c: ObjId) -> bool {
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
        _ => false,
    })
}

/// The players `c` can attack, by seat number.
fn whom(l: &[Action], c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = l
        .iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

fn cast_new(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, f);
    c
}

fn who(g: &Game, c: ObjId) -> usize {
    g.obj(c).controller
}

fn tap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = true;
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// The next offer (`Yes` or `No`), for seat `p`.
fn offer(g: &mut Game, turn: u32, p: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn, "no offer on turn {turn}");
        g.turn == turn && g.pending == Pending::Decide(p) && g.legal_actions() == [Action::Yes, Action::No]
    });
}

const BEAR: &str = "Grizzly Bears"; // 2/2
const DRAGON: &str = "Shivan Dragon"; // 5/5 flier

#[test]
fn every_lane_w4_c_ones2_card_is_supported() {
    for name in W4_C_ONES2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn games_without_the_lanes_cards_are_the_same() {
    // The lane's hooks are off, and its own cards turn them on.
    for n in [2, 4] {
        let (mut g, _) = table(n, &[(0, BEAR), (1, DRAGON)]);
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.w4co2.on);
        put(&mut g, 0, "Archivist of Gondor");
        assert!(g.w4co2.on);
    }
}

#[test]
fn curzon_dax() {
    for n in [2, 4] {
        // Another Warrior, a Klingon that is one too (once), and a Bear.
        let (mut g, v) = table(
            n,
            &[
                (0, "Curzon Dax, Bound by Blood"),
                (0, "Elvish Warrior"),
                (0, "The Duras Sisters"),
                (0, BEAR),
            ],
        );
        let before = life(&g);
        for (i, lost) in [(1, 1), (2, 2), (3, 2)] {
            cast_new(&mut g, 0, "Terminate", pick(vec![obj(v[i])]));
            let mut want = before.clone();
            want.iter_mut().skip(1).for_each(|l| *l -= lost);
            assert_eq!(life(&g), want);
        }
        // Curzon Dax himself: a creature card with mana value 3 or less, or none.
        for c in g.players[0].hand.clone() {
            g.players[0].hand.retain(|&x| x != c);
        }
        let small = hand(&mut g, 0, "Elvish Visionary");
        let big = hand(&mut g, 0, DRAGON);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        turn_of(&mut g, 3 + n as u32, 0);
        let murder = hand(&mut g, 0, "Murder");
        let mut asked = Vec::new();
        cast_with(&mut g, murder, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(v[0])),
            _ => {
                asked = g.legal_actions();
                Action::Pick(small)
            }
        });
        assert!(asked.contains(&Action::Pick(small)) && asked.contains(&Action::No));
        assert!(!asked.contains(&Action::Pick(big)) && !asked.contains(&Action::Pick(bolt)));
        assert_eq!((g.obj(small).zone, who(&g, small)), (Zone::Battlefield, 0));
    }
}

#[test]
fn nurgles_conscription() {
    for n in [2, 4] {
        let q = n - 1;
        let (mut g, _) = table(n, &[]);
        let theirs = graveyard(&mut g, q, DRAGON);
        let rest = graveyard(&mut g, q, "Lightning Bolt");
        let mine = graveyard(&mut g, 0, BEAR);
        let c = hand(&mut g, 0, "Nurgle's Conscription");
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g), [theirs]); // not yours, no noncreature card
        run(&mut g, first);
        assert_eq!((g.obj(theirs).zone, who(&g, theirs)), (Zone::Battlefield, 0));
        assert!(g.obj(theirs).tapped);
        assert_eq!(g.obj(rest).zone, Zone::Exile);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard); // that player's only
        assert!(g.players[q].graveyard.is_empty());
    }
}

/// Seat 0 attacks seat `q` with everything of `attackers`, `q` blocks as said, and the block is over.
fn blocked(g: &mut Game, q: usize, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    let l = attacks_on(g, 3, 0);
    for &a in attackers {
        let at = if l.contains(&Action::AttackPlayer(a, q)) {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    for &(blocker, attacker) in blocks {
        act(g, Action::Block { blocker, attacker });
    }
    act(g, Action::FinishBlocks);
}

#[test]
fn trial() {
    for n in [2, 4] {
        let q = n - 1;
        // On an attacker blocked by two: both blockers. On a blocker: what it blocks.
        for on_attacker in [true, false] {
            let (mut g, v) = table(n, &[(0, BEAR), (0, DRAGON), (q, BEAR), (q, "Elvish Warrior")]);
            blocked(&mut g, q, &[v[0], v[1]], &[(v[2], v[0]), (v[3], v[0])]);
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            let at = if on_attacker { v[0] } else { v[2] };
            cast_new(&mut g, 0, "Trial // Error", pick(vec![obj(at)]));
            let zones: Vec<bool> = v.iter().map(|&x| g.obj(x).zone == Zone::Hand).collect();
            let want = if on_attacker {
                [false, false, true, true]
            } else {
                [true, false, false, false]
            };
            assert_eq!(zones, want, "{n} {on_attacker}");
        }
    }
}

#[test]
fn error() {
    for n in [2, 4] {
        let (mut g, _) = table(n, &[(1, BEAR)]);
        // A red spell isn't multicolored; a black and red one is.
        for (name, multi) in [("Lightning Bolt", false), ("Terminate", true)] {
            let bear = named(&g, 1, BEAR)[0];
            let s = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(s));
            if g.pending == Pending::ChooseTarget(0) {
                act(
                    &mut g,
                    Action::Target(if multi { obj(bear) } else { Target::Player(1) }),
                );
            }
            advance_to_priority(&mut g, 1);
            let e = hand(&mut g, 1, "Trial // Error");
            assert_eq!(g.legal_actions().contains(&Action::CastOmen(e)), multi, "{name}");
            if multi {
                act(&mut g, Action::CastOmen(e));
                run(&mut g, first);
                assert_eq!(g.obj(s).zone, Zone::Graveyard);
                assert_eq!(g.obj(bear).zone, Zone::Battlefield);
            } else {
                run(&mut g, first);
            }
        }
    }
}

/// Passes until seat `p` has priority, with the stack as it is.
fn advance_to_priority(g: &mut Game, p: usize) {
    let n = g.items.len();
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), n);
}

/// A Bear that is seat `p`'s commander, on the battlefield under seat `under`'s control.
fn commander(g: &mut Game, p: usize, under: usize) -> ObjId {
    let c = put(g, p, BEAR);
    g.commanders[p] = Some(c);
    g.objects[c.0 as usize].controller = under;
    c
}

#[test]
fn archivist_of_gondor() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Archivist of Gondor"), (0, BEAR)]);
        let c = commander(&mut g, 0, 0);
        // Not a commander: nothing.
        let hits = |x| {
            if n > 2 {
                Action::AttackPlayer(x, 1)
            } else {
                Action::Attack(x)
            }
        };
        attacks_on(&mut g, 3, 0);
        fight(&mut g, &[hits(v[1])]);
        assert!(g.monarch.is_none());
        // Nobody is the monarch: no draw.
        let cards = g.players[0].hand.len();
        on_until(&mut g, |g| g.step == Step::End && g.items.is_empty());
        assert_eq!(g.players[0].hand.len(), cards);
        attacks_on(&mut g, 3 + n as u32, 0);
        fight(&mut g, &[hits(c)]);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
        // The monarch's own draw, and the Archivist's.
        let cards = g.players[0].hand.len();
        on_until(&mut g, |g| g.step == Step::End);
        run(&mut g, first);
        assert_eq!(g.players[0].hand.len(), cards + 2);
    }
}

#[test]
fn archivist_of_gondor_and_somebody_elses_monarchy() {
    let (mut g, v) = table(4, &[(0, "Archivist of Gondor")]);
    // Your commander under seat 1's control is still yours; seat 2's isn't.
    let mine = commander(&mut g, 0, 1);
    commander(&mut g, 2, 2);
    attacks_on(&mut g, 4, 1);
    fight(&mut g, &[Action::AttackPlayer(mine, 3)]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    // With a monarch there already, it does nothing.
    g.monarch = Some((3, v[0]));
    attacks_on(&mut g, 8, 1);
    fight(&mut g, &[Action::AttackPlayer(mine, 2)]);
    assert_eq!(g.monarch.map(|m| m.0), Some(3));
    // At the beginning of the monarch's end step that player draws, not the Archivist's controller.
    on_until(&mut g, |g| g.turn == 10 && g.step == Step::Main2);
    let cards: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    on_until(&mut g, |g| g.step == Step::End);
    run(&mut g, first);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(after, [cards[0], cards[1], cards[2], cards[3] + 2]);
}

#[test]
fn molten_disaster() {
    for n in [2, 4] {
        for kicked in [0, 1] {
            let (mut g, v) = table(n, &[(0, BEAR), (1, BEAR), (1, DRAGON)]);
            hand(&mut g, 1, "Lightning Bolt");
            let before = life(&g);
            let c = hand(&mut g, 0, "Molten Disaster");
            act(&mut g, Action::CastX(c, 2));
            assert_eq!(g.legal_actions(), [Action::Amount(0), Action::Amount(1)]); // once at most
            act(&mut g, Action::Amount(kicked));
            assert_eq!(g.items.len(), 1);
            let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
            assert_eq!(tapped, 4 + kicked as usize); // {2}{R}{R}, and {R}
            advance_to_priority(&mut g, 1);
            // Split second: no spell (and no ability that isn't a mana ability).
            let casts = |a: &Action| matches!(a, Action::Cast(_));
            assert_eq!(g.legal_actions().iter().any(casts), kicked == 0);
            run(&mut g, first);
            let zones: Vec<Zone> = v.iter().map(|&x| g.obj(x).zone).collect();
            assert_eq!(zones, [Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]);
            let want: Vec<i32> = before.iter().map(|l| l - 2).collect();
            assert_eq!(life(&g), want);
        }
    }
}

#[test]
fn flood_of_tears() {
    for n in [2, 4] {
        for mine in [3, 4] {
            let (mut g, v) = table(n, &[(1, BEAR), (0, DRAGON), (0, BEAR), (0, "Sol Ring")]);
            let more = (mine == 4).then(|| put(&mut g, 0, "Elvish Warrior"));
            // A token of yours isn't one of the four.
            cast_new(&mut g, 0, "Spectral Procession", first);
            let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
            turn_of(&mut g, 3 + n as u32, 0);
            let mut asked = false;
            cast_new(&mut g, 0, "Flood of Tears", |g| {
                asked = true;
                pick_card(g, v[1])
            });
            assert_eq!(asked, mine == 4);
            let at = |x: ObjId| g.obj(x).zone;
            assert_eq!(at(v[1]), if asked { Zone::Battlefield } else { Zone::Hand });
            assert!([v[0], v[2], v[3]]
                .iter()
                .chain(&more)
                .all(|&x| at(x) == Zone::Hand));
            assert!(g.players[1].hand.contains(&v[0])); // its owner's hand
            assert!(tokens(&g, 0, "Spirit").is_empty());
            assert_eq!(g.permanents(0).filter(|&x| g.def_of(x).types.land).count(), lands);
        }
    }
}

/// `Pick(x)` if it's offered, else the first answer.
fn pick_card(g: &Game, x: ObjId) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Pick(x)) {
        Action::Pick(x)
    } else {
        l[0]
    }
}

#[test]
fn day_of_the_dragons() {
    for n in [2, 4] {
        // One of the creatures is another player's, stolen for good.
        let (mut g, v) = table(n, &[(0, BEAR), (1, "Elvish Warrior"), (1, BEAR), (0, DRAGON)]);
        g.objects[v[1].0 as usize].controller = 0;
        g.objects[v[3].0 as usize].zone = Zone::Hand; // comes later
        g.battlefield.retain(|&x| x != v[3]);
        g.players[0].hand.push(v[3]);
        let day = cast_new(&mut g, 0, "Day of the Dragons", first);
        assert_eq!(tokens(&g, 0, "Dragon").len(), 2);
        let t = tokens(&g, 0, "Dragon")[0];
        assert_eq!((g.power(t), g.toughness(t)), (5, 5));
        assert!(g.keywords(t).has(Keywords::FLYING));
        assert_eq!((g.obj(v[0]).zone, g.obj(v[1]).zone), (Zone::Exile, Zone::Exile));
        assert_eq!(g.obj(v[2]).zone, Zone::Battlefield);
        // All Dragons you control go, a card too; the two cards come back under your control.
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Cast(v[3]));
        run(&mut g, first);
        cast_new(&mut g, 0, "Disenchant", pick(vec![obj(day)]));
        assert!(tokens(&g, 0, "Dragon").is_empty());
        assert_eq!(g.obj(v[3]).zone, Zone::Graveyard);
        for x in [v[0], v[1]] {
            assert_eq!((g.obj(x).zone, who(&g, x)), (Zone::Battlefield, 0));
        }
        assert!(g.w4co2.linked.is_empty());
    }
}

#[test]
fn day_of_the_dragons_gone_before_it_resolves() {
    // Its second ability resolves first and returns nothing; then the creatures are exiled for good.
    let (mut g, v) = table(2, &[(0, BEAR)]);
    let day = hand(&mut g, 0, "Day of the Dragons");
    act(&mut g, Action::Cast(day));
    while g.obj(day).zone != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)));
    cast_new(&mut g, 0, "Disenchant", pick(vec![obj(day)]));
    assert_eq!(g.obj(v[0]).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 1);
    assert!(g.w4co2.linked.is_empty());
}

#[test]
fn wrens_run_packmaster() {
    for n in [2, 4] {
        // Seat 1's Elf under seat 0's control: it returns under its owner's.
        let (mut g, v) = table(n, &[(1, "Elvish Mystic"), (0, BEAR), (1, "Llanowar Elves")]);
        g.objects[v[0].0 as usize].controller = 0;
        let mut asked = Vec::new();
        let pack = cast_new(&mut g, 0, "Wren's Run Packmaster", |g| {
            asked = g.legal_actions();
            Action::Pick(v[0])
        });
        assert_eq!(asked, [Action::Pick(v[0]), Action::No]); // another Elf you control
        assert_eq!(
            (g.obj(v[0]).zone, g.obj(pack).zone),
            (Zone::Exile, Zone::Battlefield)
        );
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Activate(pack, 0));
        run(&mut g, first);
        let wolf = tokens(&g, 0, "Wolf")[0];
        assert_eq!((g.power(wolf), g.toughness(wolf)), (2, 2));
        assert!(g.keywords(wolf).has(Keywords::DEATHTOUCH));
        assert!(!g.keywords(pack).has(Keywords::DEATHTOUCH) && !g.keywords(v[1]).has(Keywords::DEATHTOUCH));
        cast_new(&mut g, 0, "Murder", pick(vec![obj(pack)]));
        assert_eq!((g.obj(v[0]).zone, who(&g, v[0])), (Zone::Battlefield, 1));
        assert!(!g.keywords(wolf).has(Keywords::DEATHTOUCH));
    }
}

#[test]
fn wrens_run_packmaster_without_an_elf() {
    for n in [2, 4] {
        for elf in [false, true] {
            let (mut g, v) = table(n, &[(0, BEAR), (1, "Llanowar Elves")]);
            let mine = elf.then(|| put(&mut g, 0, "Llanowar Elves"));
            let mut asked = false;
            let pack = cast_new(&mut g, 0, "Wren's Run Packmaster", |_| {
                asked = true;
                Action::No
            });
            assert_eq!(asked, elf); // no choice to make without one
            assert_eq!(g.obj(pack).zone, Zone::Graveyard);
            assert!(v.iter().chain(&mine).all(|&x| g.obj(x).zone == Zone::Battlefield));
        }
    }
}

#[test]
fn a_blinked_packmaster_returns_the_first_elf_and_champions_again() {
    let (mut g, v) = table(2, &[(0, "Llanowar Elves"), (0, "Elvish Mystic")]);
    let pack = cast_new(&mut g, 0, "Wren's Run Packmaster", |_| Action::Pick(v[0]));
    let mut asked = 0;
    cast_new(&mut g, 0, "Cloudshift", |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(obj(pack)),
        _ if g.legal_actions().contains(&Action::Pick(v[1])) => {
            asked += 1;
            Action::Pick(v[1])
        }
        _ => first(g),
    });
    assert_eq!(asked, 1);
    let zones = (g.obj(pack).zone, g.obj(v[0]).zone, g.obj(v[1]).zone);
    assert_eq!(zones, (Zone::Battlefield, Zone::Battlefield, Zone::Exile));
    assert_eq!(g.w4co2.linked.len(), 1);
}

#[test]
fn a_new_packmaster_doesnt_return_what_the_first_one_exiled() {
    // The first one's leaves trigger is countered. The same card back is a new object (CR 400.7).
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Llanowar Elves"), (0, "Elvish Mystic")]);
        let pack = cast_new(&mut g, 0, "Wren's Run Packmaster", |_| Action::Pick(v[0]));
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(pack)));
        while g.obj(pack).zone == Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)));
        cast_new(&mut g, 0, "Stifle", first);
        assert_eq!(g.obj(v[0]).zone, Zone::Exile);
        turn_of(&mut g, 3 + n as u32, 0);
        cast_new(&mut g, 0, "Zombify", |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(pack)),
            _ => pick_card(g, v[1]),
        });
        assert_eq!(
            (g.obj(pack).zone, g.obj(v[1]).zone),
            (Zone::Battlefield, Zone::Exile)
        );
        cast_new(&mut g, 0, "Murder", pick(vec![obj(pack)]));
        assert_eq!(
            (g.obj(v[0]).zone, g.obj(v[1]).zone),
            (Zone::Exile, Zone::Battlefield)
        );
    }
}

#[test]
fn trade_secrets() {
    for n in [2, 4] {
        let q = n - 1;
        let (mut g, _) = table(n, &[]);
        let cards = |g: &Game| (0..n).map(|p| g.players[p].hand.len()).collect::<Vec<_>>();
        let before = cards(&g);
        // Four, then none, then three; the opponent repeats it twice.
        let (mut mine, mut again) = (vec![3, 0, 4], vec![false, true, true]);
        cast_new(&mut g, 0, "Trade Secrets", |g| match g.pending {
            Pending::ChooseTarget(_) => {
                assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
                Action::Target(Target::Player(q))
            }
            Pending::Decide(0) => {
                let l = g.legal_actions();
                assert_eq!(l, (0..=4).map(Action::Amount).collect::<Vec<_>>());
                Action::Amount(mine.pop().expect("three times"))
            }
            Pending::Decide(p) => {
                assert_eq!(p, q); // that opponent chooses
                if again.pop().expect("three times") {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => first(g),
        });
        assert!(mine.is_empty() && again.is_empty());
        let mut want = before;
        want[0] += 7;
        want[q] += 6;
        assert_eq!(cards(&g), want);
    }
}

#[test]
fn explosion_of_riches() {
    for n in [2, 4] {
        // Everybody draws, or only the caster: one trigger for each card, its target never the caster.
        for all in [true, false] {
            let (mut g, _) = table(n, &[]);
            let before = life(&g);
            let cards: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            let c = hand(&mut g, 0, "Explosion of Riches");
            let mut asked = Vec::new();
            act(&mut g, Action::Cast(c));
            while g.obj(c).zone == Zone::Stack {
                let a = match g.pending {
                    Pending::Decide(p) => {
                        asked.push(p);
                        assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                        if all {
                            Action::Yes
                        } else {
                            Action::No
                        }
                    }
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            assert_eq!(asked, (1..n).collect::<Vec<_>>());
            let drawn = if all { n } else { 1 };
            assert_eq!(g.items.len(), drawn); // the targets are picked at random, nobody is asked
            assert!(matches!(g.pending, Pending::Priority(0)));
            run(&mut g, first);
            for p in 0..n {
                let drew = usize::from(p == 0 || all);
                assert_eq!(g.players[p].hand.len(), cards[p] + drew);
            }
            let lost: Vec<i32> = before.iter().zip(life(&g)).map(|(a, b)| a - b).collect();
            assert_eq!(lost[0], 0);
            assert_eq!(lost.iter().sum::<i32>(), 5 * drawn as i32);
        }
    }
}

#[test]
fn explosion_of_riches_when_a_player_leaves() {
    // Seat 1 leaves while asked; or seat 2 does, before being asked. The others are still asked.
    for (gone, want) in [(1, vec![1, 2, 3]), (2, vec![1, 3])] {
        let (mut g, _) = table(4, &[]);
        let cards: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
        let c = hand(&mut g, 0, "Explosion of Riches");
        act(&mut g, Action::Cast(c));
        let mut asked = Vec::new();
        while g.obj(c).zone == Zone::Stack {
            let Pending::Decide(p) = g.pending else {
                act(&mut g, Action::PassPriority);
                continue;
            };
            asked.push(p);
            if p == 1 {
                g.concede(gone);
            }
            if p != gone {
                act(&mut g, Action::Yes);
            }
        }
        assert_eq!(asked, want);
        assert_eq!(g.items.len(), 3); // the caster's card and two more
        for p in (0..4).filter(|&p| p != gone) {
            assert_eq!(g.players[p].hand.len(), cards[p] + 1);
        }
    }
}

#[test]
fn archon_of_valors_reach() {
    for n in [2, 4] {
        // (the type chosen, a spell of it, a spell that isn't)
        for (t, stopped, free) in [
            (0, "Sol Ring", BEAR),
            (2, "Honden of Cleansing Fire", "Murder"),
            (3, "Murder", "Day of Judgment"),
            (6, "Day of Judgment", "Murder"),
        ] {
            let (mut g, _) = table(n, &[(1, BEAR)]);
            let mut asked = Vec::new();
            let c = cast_new(&mut g, 0, "Archon of Valor's Reach", |g| {
                asked = g.legal_actions();
                Action::Mode(t)
            });
            assert_eq!(asked, [0, 2, 3, 5, 6].map(Action::Mode)); // not creature, not land
            assert_eq!(g.obj(c).chosen_card_type, Some(t));
            // Everybody, its controller too.
            for (turn, p) in [(3 + n as u32, 0), (4 + n as u32, 1)] {
                turn_of(&mut g, turn, p);
                let (s, f) = (hand(&mut g, p, stopped), hand(&mut g, p, free));
                let l = g.legal_actions();
                assert!(!l.contains(&Action::Cast(s)), "{stopped}");
                assert!(l.contains(&Action::Cast(f)), "{free}");
            }
        }
    }
}

#[test]
fn archon_of_valors_reach_put_onto_the_battlefield_and_gone() {
    // However it enters, its type is chosen; blinked it's a new object, and chosen again.
    let (mut g, _) = table(2, &[]);
    let c = graveyard(&mut g, 0, "Archon of Valor's Reach");
    let mut asked = 0;
    let mut types = vec![6, 3];
    let mut answer = |g: &Game| {
        if g.legal_actions() == [0, 2, 3, 5, 6].map(Action::Mode) {
            asked += 1;
            return Action::Mode(types.pop().expect("twice"));
        }
        first(g)
    };
    turn_of(&mut g, 4, 1);
    cast_new(&mut g, 1, "Nurgle's Conscription", &mut answer);
    assert_eq!((g.obj(c).zone, who(&g, c)), (Zone::Battlefield, 1));
    assert_eq!(g.obj(c).chosen_card_type, Some(3));
    let blink = hand(&mut g, 1, "Cloudshift");
    assert!(!g.legal_actions().contains(&Action::Cast(blink))); // instants
    g.objects[c.0 as usize].chosen_card_type = Some(2);
    cast_with(&mut g, blink, &mut answer);
    assert_eq!(g.obj(c).chosen_card_type, Some(6));
    assert_eq!(asked, 2);
    let bolt = cast_new(&mut g, 1, "Murder", pick(vec![obj(c)]));
    assert_eq!(
        (g.obj(bolt).zone, g.obj(c).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let day = hand(&mut g, 1, "Day of Judgment");
    assert!(g.legal_actions().contains(&Action::Cast(day))); // gone, and so is the lock
}

#[test]
fn archon_of_valors_reach_and_the_back_of_a_modal_double_faced_card() {
    // The face being cast counts: a sorcery and an artifact on the back of a creature card.
    for n in [2, 4] {
        for (t, sorcery, artifact) in [(6, false, true), (0, true, false), (3, true, true)] {
            let (mut g, _) = table(n, &[]);
            cast_new(&mut g, 0, "Archon of Valor's Reach", |_| Action::Mode(t));
            for (turn, p) in [(3 + n as u32, 0), (4 + n as u32, 1)] {
                turn_of(&mut g, turn, p);
                let archaic = hand(&mut g, p, "Wandering Archaic // Explore the Vastlands");
                let tergrid = hand(&mut g, p, "Tergrid, God of Fright // Tergrid's Lantern");
                let l = g.legal_actions();
                assert!(l.contains(&Action::Cast(archaic)) && l.contains(&Action::Cast(tergrid)));
                assert_eq!(l.contains(&Action::CastModal(archaic, 1)), sorcery, "{t}");
                assert_eq!(l.contains(&Action::CastModal(tergrid, 1)), artifact, "{t}");
            }
        }
    }
}

#[test]
fn archfiend_of_spite() {
    for n in [2, 4] {
        for sacrifices in [true, false] {
            let (mut g, v) = table(n, &[(0, "Archfiend of Spite"), (1, BEAR)]);
            let (before, theirs) = (life(&g), g.permanents(1).count());
            turn_of(&mut g, 4, 1);
            let mut asked = Vec::new();
            cast_new(&mut g, 1, "Lightning Bolt", |g| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(v[0])),
                Pending::Decide(p) => {
                    asked.push(p);
                    if g.legal_actions() != [Action::Yes, Action::No] {
                        first(g)
                    } else if sacrifices {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => first(g),
            });
            assert_eq!(asked, vec![1; if sacrifices { 4 } else { 1 }]); // and three permanents
            let gone = theirs - g.permanents(1).count();
            let mut want = before;
            want[1] -= if sacrifices { 0 } else { 3 };
            assert_eq!((gone, life(&g)), (if sacrifices { 3 } else { 0 }, want));
        }
    }
}

#[test]
fn archfiend_of_spite_and_its_own_side() {
    // A source you control: nothing. A player with too few permanents loses the life unasked.
    let (mut g, v) = table(2, &[(0, "Archfiend of Spite")]);
    let before = life(&g);
    cast_new(&mut g, 0, "Lightning Bolt", pick(vec![obj(v[0])]));
    assert_eq!(life(&g), before);
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(v[0])));
    let theirs: Vec<ObjId> = g.permanents(1).collect();
    for &x in &theirs[2..] {
        g.objects[x.0 as usize].zone = Zone::Exile;
    }
    g.battlefield.retain(|x| !theirs[2..].contains(x));
    run(&mut g, |g| panic!("asked {:?}", g.legal_actions()));
    assert_eq!(life(&g), [before[0], before[1] - 3]);
}

#[test]
fn archfiend_of_spite_and_damage_from_wither() {
    // Damage dealt as -1/-1 counters is damage dealt to it (CR 120.3d).
    for n in [2, 4] {
        let q = n - 1;
        let (mut g, v) = table(n, &[(0, "Midnight Banshee"), (q, "Archfiend of Spite")]);
        let mut want = life(&g);
        blocked(&mut g, q, &[v[0]], &[(v[1], v[0])]);
        on_until(&mut g, |g| g.step == Step::Main2);
        want[0] -= 5;
        assert_eq!(life(&g), want);
        assert_eq!((g.power(v[1]), g.obj(v[1]).damage), (1, 0));
    }
}

#[test]
fn archfiend_of_spite_has_madness() {
    let (mut g, _) = table(2, &[]);
    for c in g.players[0].hand.clone() {
        g.players[0].hand.retain(|&x| x != c);
    }
    let c = hand(&mut g, 0, "Archfiend of Spite");
    let look = hand(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Cast(look));
    let (mut cast, mut guard) = (false, 0);
    while g.obj(c).zone != Zone::Battlefield {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let want = [Action::CastAlternative(c), Action::Discard(c)];
        let a = want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        cast |= a == Action::CastAlternative(c);
        act(&mut g, a);
    }
    assert!(cast);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn altar_of_the_pantheon() {
    for n in [2, 4] {
        let (mut g, _) = table(
            n,
            &[
                (0, "Altar of the Pantheon"),
                (0, "Altar of the Pantheon"),
                (1, BEAR),
            ],
        );
        // Each color, and a combination of them, one more for each Altar; nobody else's.
        for colors in [
            [false, false, true, false, false],
            [true, true, false, false, false],
            [true; 5],
        ] {
            assert_eq!(
                (g.devotion(0, colors), g.devotion(1, colors)),
                (2, u32::from(colors[4]))
            );
        }
        let before = life(&g);
        cast_new(&mut g, 0, "Gray Merchant of Asphodel", first); // {3}{B}{B}: four
        let after = life(&g);
        assert_eq!(
            (after[0] - before[0], before[1] - after[1]),
            (4 * (n as i32 - 1), 4)
        );
    }
}

#[test]
fn altar_of_the_pantheons_mana() {
    for n in [2, 4] {
        // Nothing; a God; a legendary enchantment that isn't one.
        for (with, gains) in [
            (BEAR, 0),
            ("Bontu the Glorified", 1),
            ("Honden of Cleansing Fire", 1),
        ] {
            let (mut g, _) = table(n, &[(0, with), (1, "Bontu the Glorified")]);
            let altar = put(&mut g, 0, "Altar of the Pantheon");
            g.manual_mana[0] = true;
            let before = life(&g);
            // Tapped by hand, and as part of a payment.
            act(&mut g, Action::TapForMana(altar, 2));
            assert_eq!(life(&g)[0], before[0] + gains);
            assert_eq!(g.players[0].pool.len(), 1);
            assert!(g.obj(altar).tapped);
            g.manual_mana[0] = false;
            turn_of(&mut g, 3 + n as u32, 0);
            let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
            for x in lands {
                tap(&mut g, x);
            }
            let before = life(&g);
            assert!(!g.obj(altar).tapped);
            cast_new(&mut g, 0, "Lightning Bolt", |_| Action::Target(Target::Player(1)));
            assert!(g.obj(altar).tapped);
            assert_eq!(life(&g)[0], before[0] + gains);
        }
    }
}

#[test]
fn realmbreaker() {
    for n in [2, 4] {
        let q = n - 1;
        let (mut g, v) = table(n, &[(0, "Realmbreaker, the Invasion Tree")]);
        let forest = graveyard(&mut g, q, "Forest");
        let spell = graveyard(&mut g, q, BEAR);
        let mut asked = Vec::new();
        act(&mut g, Action::Activate(v[0], 0));
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(q)),
            _ => {
                asked = g.legal_actions();
                Action::Pick(forest)
            }
        });
        // The Forest or one of the three Plains just milled; no other card, and no declining.
        assert_eq!(asked.len(), 4);
        assert!(!asked.contains(&Action::Pick(spell)) && !asked.contains(&Action::No));
        assert_eq!((g.obj(forest).zone, who(&g, forest)), (Zone::Battlefield, 0));
        assert!(g.obj(forest).tapped);
        assert_eq!(g.players[q].graveyard.len(), 4);
        cast_new(&mut g, 0, "Flood of Tears", first); // not a land: that one stays
        assert_eq!(g.obj(forest).zone, Zone::Battlefield);
        let mut answer = |g: &Game| {
            let l = g.legal_actions();
            [Action::Target(obj(forest)), Action::Pick(forest)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        };
        turn_of(&mut g, 3 + n as u32, 0);
        cast_new(&mut g, 0, "Vindicate", &mut answer);
        assert_eq!(g.obj(forest).zone, Zone::Exile); // instead of its owner's graveyard
    }
}

/// Seat 0 takes a Forest from seat `q`'s graveyard with Realmbreaker.
fn taken_forest(n: usize, q: usize) -> (Game, ObjId) {
    let (mut g, v) = table(n, &[(0, "Realmbreaker, the Invasion Tree")]);
    let forest = graveyard(&mut g, q, "Forest");
    act(&mut g, Action::Activate(v[0], 0));
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(q)),
        _ => pick_card(g, forest),
    });
    assert_eq!((g.obj(forest).zone, who(&g, forest)), (Zone::Battlefield, 0));
    (g, forest)
}

#[test]
fn realmbreakers_land_is_exiled_instead_of_going_anywhere_else() {
    // To its owner's hand, or into their library.
    for n in [2, 4] {
        for spell in ["Wipe Away", "Chaos Warp"] {
            let (mut g, forest) = taken_forest(n, n - 1);
            turn_of(&mut g, 3 + n as u32, 0);
            cast_new(&mut g, 0, spell, pick(vec![obj(forest)]));
            assert_eq!(g.obj(forest).zone, Zone::Exile, "{spell}");
        }
    }
}

#[test]
fn realmbreakers_land_leaves_the_game_with_its_owner() {
    // CR 800.4a: "all objects owned by that player leave the game". (With two players the game is over.)
    let (mut g, forest) = taken_forest(4, 2);
    g.concede(2);
    assert_eq!(g.obj(forest).zone, Zone::Left);
    assert!(!g.is_over());
}

#[test]
fn realmbreakers_praetors() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Realmbreaker, the Invasion Tree")]);
        let names = [
            "Elesh Norn, Mother of Machines",
            "Sheoldred, the Apocalypse",
            "Jin-Gitaxias, Core Augur",
        ];
        let ps = names.map(|x| g.add_card(0, cid(x), Zone::Library));
        let bear = g.add_card(0, cid(BEAR), Zone::Library);
        act(&mut g, Action::Activate(v[0], 1));
        assert_eq!(g.obj(v[0]).zone, Zone::Graveyard); // the cost
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(bear)));
            // Any number: two of the three.
            [Action::Pick(ps[0]), Action::Pick(ps[1]), Action::No]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        let zones = ps.map(|x| g.obj(x).zone);
        assert_eq!(zones, [Zone::Battlefield, Zone::Battlefield, Zone::Library]);
    }
}

/// Answers targets with these in turn (then `No`, or the first answer).
fn targets(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(x) = want.next() {
                assert!(l.contains(&Action::Target(obj(x))));
                return Action::Target(obj(x));
            }
        }
        no_or_first(g)
    }
}

#[test]
fn shipbreaker_kraken() {
    for n in [2, 4] {
        let q = n - 1;
        let (mut g, v) = table(
            n,
            &[
                (0, "Shipbreaker Kraken"),
                (1, BEAR),
                (q, DRAGON),
                (q, BEAR),
                (0, BEAR),
            ],
        );
        act(&mut g, Action::Activate(v[0], 0));
        run(&mut g, targets(vec![v[1], v[2], v[4]])); // up to four: three
        assert_eq!((g.power(v[0]), g.toughness(v[0])), (10, 10));
        let tapped = |g: &Game| [v[1], v[2], v[3], v[4]].map(|x| g.obj(x).tapped);
        assert_eq!(tapped(&g), [true, true, false, true]);
        // Held through everybody's untap step.
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(tapped(&g), [true, true, false, true]);
        // Monstrous already: nothing more.
        act(&mut g, Action::Activate(v[0], 0));
        run(&mut g, |g| panic!("asked {:?}", g.legal_actions()));
        assert_eq!(g.power(v[0]), 10);
        // Without the Kraken they untap in their controllers' next untap steps.
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        cast_new(&mut g, 0, "Murder", pick(vec![obj(v[0])]));
        assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
        turn_of(&mut g, 3 + 3 * n as u32, 0);
        assert_eq!(tapped(&g), [false; 4]);
    }
}

#[test]
fn faiths_fetters() {
    for n in [2, 4] {
        // A creature with an ability that isn't a mana ability, one with a mana ability, and no Fetters.
        let (mut g, v) = table(n, &[(1, DRAGON), (1, "Llanowar Elves"), (1, BEAR)]);
        let before = life(&g);
        for x in [v[0], v[1]] {
            let f = cast_new(&mut g, 0, "Faith's Fetters", |_| Action::Target(obj(x)));
            assert_eq!(g.obj(f).attached_to.map(|a| a.0), Some(x));
        }
        assert_eq!(life(&g)[0], before[0] + 8);
        turn_of(&mut g, 4, 1);
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Activate(v[0], 0)));
        // The Elves still pay for things.
        for x in g
            .permanents(1)
            .filter(|&x| g.def_of(x).types.land)
            .collect::<Vec<_>>()
        {
            tap(&mut g, x);
        }
        let growth = hand(&mut g, 1, "Giant Growth");
        assert!(g.legal_actions().contains(&Action::Cast(growth)));
        let l = attacks_on(&mut g, 4, 1);
        assert_eq!(
            v.iter().map(|&x| can(&l, x)).collect::<Vec<_>>(),
            [false, false, true]
        );
    }
}

#[test]
fn faiths_fetters_on_other_permanents() {
    for n in [2, 4] {
        // It stays on a land and on an artifact, and Realmbreaker's abilities stop; off, they're back.
        let (mut g, v) = table(n, &[(1, "Realmbreaker, the Invasion Tree")]);
        let land = named(&g, 1, "Swamp")[0];
        let on_land = cast_new(&mut g, 0, "Faith's Fetters", |_| Action::Target(obj(land)));
        let on_tree = cast_new(&mut g, 0, "Faith's Fetters", |_| Action::Target(obj(v[0])));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(on_land).zone, Zone::Battlefield);
        assert_eq!(g.obj(on_tree).zone, Zone::Battlefield);
        assert!(!g.legal_actions().contains(&Action::Activate(v[0], 0)));
        cast_new(&mut g, 1, "Disenchant", pick(vec![obj(on_tree)]));
        assert!(g.legal_actions().contains(&Action::Activate(v[0], 0)));
    }
}

#[test]
fn faiths_fetters_on_a_room() {
    // Its doors can still be unlocked: that's a special action, not an activated ability (CR 709.5e).
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(1, "Dazzling Theater // Prop Room")]);
        let f = cast_new(&mut g, 0, "Faith's Fetters", |_| Action::Target(obj(v[0])));
        assert_eq!(g.obj(f).attached_to.map(|a| a.0), Some(v[0]));
        turn_of(&mut g, 4, 1);
        let door = |k| Action::Activate(v[0], bolt_core::ROOM_UNLOCK + k);
        assert!(g.legal_actions().contains(&door(0)) && g.legal_actions().contains(&door(1)));
        act(&mut g, door(0));
        settle(&mut g);
        assert!(!g.legal_actions().contains(&door(0)) && g.legal_actions().contains(&door(1)));
    }
}

#[test]
fn faiths_fetters_on_a_blocker() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, BEAR), (1, BEAR), (1, "Elvish Warrior")]);
        cast_new(&mut g, 0, "Faith's Fetters", |_| Action::Target(obj(v[1])));
        blocked_by(&mut g, v[0]);
        let l = g.legal_actions();
        let blocks = |b| {
            l.contains(&Action::Block {
                blocker: b,
                attacker: v[0],
            })
        };
        assert_eq!((blocks(v[1]), blocks(v[2])), (false, true));
    }
}

/// Seat 0 attacks seat 1 with `a`, up to seat 1's blocks.
fn blocked_by(g: &mut Game, a: ObjId) {
    let l = attacks_on(g, 3, 0);
    let there = Action::AttackPlayer(a, 1);
    act(
        g,
        if l.contains(&there) {
            there
        } else {
            Action::Attack(a)
        },
    );
    act(g, Action::FinishAttacks);
    advance(g, |g| g.pending == Pending::DeclareBlockers(1));
}

#[test]
fn immovable_rod() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Immovable Rod"), (1, DRAGON)]);
        let around = n as u32;
        turn_of(&mut g, 4, 1);
        act(&mut g, Action::PassPriority);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(v[0], 0));
        assert!(!g.legal_actions().contains(&Action::Target(obj(v[0])))); // another
        act(&mut g, Action::Target(obj(v[1])));
        while !g.items.is_empty() {
            act(&mut g, Action::PassPriority);
        }
        assert!(!g.keywords(v[1]).has(Keywords::FLYING));
        let l = attacks_on(&mut g, 4, 1);
        assert!(!can(&l, v[1]));
        // Kept tapped in your untap step: it goes on, and no venture.
        offer(&mut g, 3 + around, 0);
        act(&mut g, Action::No);
        turn_of(&mut g, 4 + around, 1);
        assert!(g.obj(v[0]).tapped && !g.keywords(v[1]).has(Keywords::FLYING));
        assert!(g.venture[0].is_none());
        // Untapped: over, and into the dungeon.
        offer(&mut g, 3 + 2 * around, 0);
        act(&mut g, Action::Yes);
        run(&mut g, first);
        assert!(!g.obj(v[0]).tapped && g.keywords(v[1]).has(Keywords::FLYING));
        assert!(g.venture[0].is_some());
        let l = attacks_on(&mut g, 4 + 2 * around, 1);
        assert!(can(&l, v[1]));
    }
}

#[test]
fn timothar() {
    for n in [2, 4] {
        let (mut g, v) = table(
            n,
            &[
                (0, "Timothar, Baron of Bats"),
                (0, "Highborn Vampire"),
                (0, BEAR),
                (1, "Highborn Vampire"),
            ],
        );
        // Another player's Vampire and a Bear: nothing.
        for x in [v[2], v[3]] {
            cast_new(&mut g, 0, "Murder", pick(vec![obj(x)]));
            assert!(tokens(&g, 0, "Bat").is_empty());
        }
        let pays = |x: ObjId| {
            move |g: &Game| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(x)),
                _ => yes_or_first(g),
            }
        };
        cast_new(&mut g, 0, "Murder", pays(v[1]));
        assert_eq!(g.obj(v[1]).zone, Zone::Exile);
        let bat = tokens(&g, 0, "Bat")[0];
        assert_eq!((g.power(bat), g.toughness(bat)), (1, 1));
        assert!(g.keywords(bat).has(Keywords::FLYING));
        // It hits a player: it's sacrificed, and the card is back, tapped.
        let before = life(&g);
        attacks_on(&mut g, 3 + n as u32, 0);
        fight(&mut g, &[hits(n, bat)]);
        assert_eq!(life(&g)[1], before[1] - 1);
        assert!(tokens(&g, 0, "Bat").is_empty());
        assert_eq!((g.obj(v[1]).zone, who(&g, v[1])), (Zone::Battlefield, 0));
        assert!(g.obj(v[1]).tapped);
        assert!(g.obj(v[0]).zone == Zone::Battlefield);
    }
}

#[test]
fn timothars_bat_after_he_is_gone() {
    // The token has the ability itself, whatever became of its maker.
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Timothar, Baron of Bats"), (0, "Highborn Vampire")]);
        for x in [v[1], v[0]] {
            cast_new(&mut g, 0, "Murder", |g| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(x)),
                _ => yes_or_first(g),
            });
        }
        assert_eq!(
            (g.obj(v[0]).zone, g.obj(v[1]).zone),
            (Zone::Graveyard, Zone::Exile)
        );
        let bat = tokens(&g, 0, "Bat")[0];
        attacks_on(&mut g, 3 + n as u32, 0);
        fight(&mut g, &[hits(n, bat)]);
        assert!(tokens(&g, 0, "Bat").is_empty());
        assert_eq!((g.obj(v[1]).zone, who(&g, v[1])), (Zone::Battlefield, 0));
        assert!(g.obj(v[1]).tapped);
    }
}

/// `x` attacks seat 1.
fn hits(n: usize, x: ObjId) -> Action {
    if n > 2 {
        Action::AttackPlayer(x, 1)
    } else {
        Action::Attack(x)
    }
}

#[test]
fn timothar_not_paying_and_a_card_that_is_gone() {
    let (mut g, v) = table(2, &[(0, "Timothar, Baron of Bats"), (0, "Highborn Vampire")]);
    cast_new(&mut g, 0, "Murder", |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(obj(v[1])),
        _ => no_or_first(g),
    });
    assert_eq!(g.obj(v[1]).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Bat").is_empty());
    // Out of the graveyard before the trigger resolves: nothing to exile, nothing asked.
    let w = put(&mut g, 0, "Highborn Vampire");
    let c = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(w)));
    while g.obj(w).zone == Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    g.players[0].graveyard.retain(|&x| x != w);
    g.objects[w.0 as usize].zone = Zone::Exile;
    run(&mut g, |g| panic!("asked {:?}", g.legal_actions()));
    assert!(tokens(&g, 0, "Bat").is_empty());
}

#[test]
fn creature_types_as_they_were_on_the_battlefield() {
    // CR 603.10a: a Bear that was every creature type counts for Curzon Dax and Timothar, an Elvish
    // Warrior and a Vampire that were only Elks don't.
    for n in [2, 4] {
        for (every, card) in [
            (true, BEAR),
            (false, "Elvish Warrior"),
            (false, "Highborn Vampire"),
        ] {
            let (mut g, v) = table(
                n,
                &[
                    (0, "Curzon Dax, Bound by Blood"),
                    (0, "Timothar, Baron of Bats"),
                    (0, card),
                ],
            );
            if every {
                put(&mut g, 0, "Maskwood Nexus");
            } else {
                cast_new(&mut g, 0, "Kenrith's Transformation", pick(vec![obj(v[2])]));
                assert!(g.has_subtype(v[2], "Elk"));
            }
            let mut want = life(&g);
            cast_new(&mut g, 0, "Murder", |g| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(v[2])),
                _ => yes_or_first(g),
            });
            want.iter_mut().skip(1).for_each(|l| *l -= i32::from(every));
            assert_eq!(life(&g), want, "{card}");
            assert_eq!(tokens(&g, 0, "Bat").len(), usize::from(every), "{card}");
            let zone = if every { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(g.obj(v[2]).zone, zone, "{card}");
        }
    }
}

#[test]
fn inquisitor_eisenhorn() {
    for n in [2, 4] {
        let (mut g, _) = table(n, &[(0, "Inquisitor Eisenhorn")]);
        // An instant revealed; a creature card revealed; an instant kept hidden.
        let around = n as u32;
        for (k, (card, reveals, made)) in [("Murder", true, 1), (BEAR, true, 0), ("Murder", false, 0)]
            .into_iter()
            .enumerate()
        {
            let c = g.add_card(0, cid(card), Zone::Library);
            let turn = 3 + (k as u32 + 1) * around;
            on_until(&mut g, |g| {
                assert!(g.turn <= turn);
                g.turn == turn && g.pending == Pending::Decide(0)
            });
            assert_eq!(g.obj(c).zone, Zone::Hand);
            assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
            // Everybody sees what the question is, so it doesn't say which card was drawn.
            let asked = format!("{:?}", g.decision);
            assert!(
                asked.contains("RevealDrawn") && !asked.contains(&format!("{c:?}")),
                "{asked}"
            );
            let before = tokens(&g, 0, "Cherubael").len();
            act(&mut g, if reveals { Action::Yes } else { Action::No });
            run(&mut g, first);
            let now = tokens(&g, 0, "Cherubael");
            assert_eq!(now.len(), before + made, "{card} {reveals}");
            if made == 1 {
                assert_eq!((g.power(now[0]), g.toughness(now[0])), (4, 4));
                assert!(g.keywords(now[0]).has(Keywords::FLYING));
                assert!(g.types_of(now[0]).legendary && g.has_subtype(now[0], "Demon"));
                assert_eq!(g.colors_of(now[0]), [false, false, true, false, false]);
                // black
            }
            turn_of(&mut g, turn, 0);
            // The second card of the turn isn't asked about.
            g.add_card(0, cid("Murder"), Zone::Library);
            cast_new(&mut g, 0, "Elvish Visionary", |g| {
                panic!("asked {:?}", g.legal_actions())
            });
        }
    }
}

#[test]
fn inquisitor_eisenhorn_on_another_players_turn_and_his_clues() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Inquisitor Eisenhorn")]);
        attacks_on(&mut g, 3, 0);
        fight(&mut g, &[hits(n, v[0])]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 2); // his power
                                                    // "Each turn": the first card drawn on seat 1's turn too.
        turn_of(&mut g, 4, 1);
        g.add_card(0, cid("Murder"), Zone::Library);
        act(&mut g, Action::PassPriority);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let mut asked = 0;
        cast_new(&mut g, 0, "Hieroglyphic Illumination", |_| {
            asked += 1;
            Action::Yes
        });
        assert_eq!(asked, 1);
        assert_eq!(tokens(&g, 0, "Cherubael").len(), 1);
    }
}

/// Seat 0 has priority in seat 1's first main phase, with these on top of its library (the last one on top).
fn on_seat_ones_turn(g: &mut Game, top: &[&str]) -> Vec<ObjId> {
    turn_of(g, 4, 1);
    let cards = top.iter().map(|x| g.add_card(0, cid(x), Zone::Library)).collect();
    act(g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        act(g, Action::PassPriority);
    }
    cards
}

#[test]
fn inquisitor_eisenhorn_reveals_as_he_draws() {
    // The first card is revealed or not before the others are drawn, and before one is put back or
    // discarded: Brainstorm asks in the effect that draws, Frantic Search in the next one.
    for n in [2, 4] {
        for (spell, drawn) in [("Brainstorm", 3), ("Frantic Search", 2)] {
            for reveals in [true, false] {
                let (mut g, _) = table(n, &[(0, "Inquisitor Eisenhorn")]);
                let top = on_seat_ones_turn(&mut g, &[BEAR, BEAR, "Murder"]);
                let c = hand(&mut g, 0, spell);
                let held = g.players[0].hand.len() - 1;
                let mut asked = Vec::new();
                cast_with(&mut g, c, |g| {
                    let l = g.legal_actions();
                    if g.pending == Pending::Decide(0) && l == [Action::Yes, Action::No] {
                        asked.push(g.players[0].hand.len() - held);
                        return if reveals { Action::Yes } else { Action::No };
                    }
                    // The card drawn first goes, whatever it was revealed for.
                    [Action::Pick(top[2]), Action::Discard(top[2])]
                        .into_iter()
                        .find(|a| l.contains(a))
                        .unwrap_or(l[0])
                });
                assert_eq!(asked, [1], "{spell}");
                assert_ne!(g.obj(top[2]).zone, Zone::Hand, "{spell}");
                assert_eq!(g.players[0].hand.len(), held + drawn - 2, "{spell}");
                assert_eq!(tokens(&g, 0, "Cherubael").len(), usize::from(reveals), "{spell}");
            }
        }
    }
}

#[test]
fn inquisitor_eisenhorns_player_leaves_while_asked() {
    // The rest of the spell's draws have nobody to draw them, and the game goes on.
    let (mut g, _) = table(4, &[(0, "Inquisitor Eisenhorn")]);
    on_seat_ones_turn(&mut g, &["Murder"]);
    let c = hand(&mut g, 0, "Brainstorm");
    act(&mut g, Action::Cast(c));
    while g.pending != Pending::Decide(0) {
        act(&mut g, Action::PassPriority);
    }
    g.concede(0);
    assert!(!g.is_over() && !g.legal_actions().is_empty());
    turn_of(&mut g, 5, 2);
}

#[test]
fn tovolars_huntmaster() {
    for n in [2, 4] {
        let mut g = multi(n);
        assert_eq!(g.lppc.night, None);
        let c = cast_new(&mut g, 0, "Tovolar's Huntmaster", first);
        // Neither day nor night: it becomes day (CR 702.145d).
        assert_eq!(g.lppc.night, Some(false));
        assert_eq!(tokens(&g, 0, "Wolf").len(), 2);
        // Seat 0 cast a spell on turn 3, seat 1 none on turn 4: night on turn 5, and it transforms.
        turn_of(&mut g, 4, 1);
        assert_eq!(
            (g.lppc.night, g.def_of(c).name.as_str()),
            (Some(false), "Tovolar's Huntmaster")
        );
        turn_of(&mut g, 5, if n == 2 { 0 } else { 2 });
        assert_eq!(
            (g.lppc.night, g.def_of(c).name.as_str()),
            (Some(true), "Tovolar's Packleader")
        );
        assert_eq!((g.power(c), g.toughness(c)), (7, 7));
        assert_eq!(tokens(&g, 0, "Wolf").len(), 2, "transforming isn't entering");
        // It attacks: two more Wolves.
        let turn = 3 + n as u32;
        attacks_on(&mut g, turn, 0);
        fight(&mut g, &[hits(n, c)]);
        assert_eq!(tokens(&g, 0, "Wolf").len(), 4);
        // Another Wolf or Werewolf fights a creature you don't control.
        let (bear, mine) = (put(&mut g, 1, BEAR), put(&mut g, 0, BEAR));
        let wolf = tokens(&g, 0, "Wolf")[0];
        act(&mut g, Action::Activate(c, 0));
        let offered = object_targets(&g);
        assert!(offered.contains(&wolf) && !offered.contains(&c) && !offered.contains(&mine));
        act(&mut g, Action::Target(obj(wolf)));
        assert_eq!(object_targets(&g), [bear]);
        act(&mut g, Action::Target(obj(bear)));
        settle(&mut g);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Wolf").len(), 3);
        // By night it enters transformed, and its back face's ability triggers.
        let d = cast_new(&mut g, 0, "Tovolar's Huntmaster", first);
        assert_eq!(g.def_of(d).name, "Tovolar's Packleader");
        assert_eq!(tokens(&g, 0, "Wolf").len(), 5);
        // A second spell this turn: day next turn, and both turn back.
        cast_new(&mut g, 0, "Opt", first);
        turn_of(&mut g, turn + 1, 1);
        assert_eq!(g.lppc.night, Some(false));
        for x in [c, d] {
            assert_eq!(g.def_of(x).name, "Tovolar's Huntmaster");
            assert_eq!((g.power(x), g.toughness(x)), (6, 6));
        }
        assert_eq!(tokens(&g, 0, "Wolf").len(), 5);
    }
}

#[test]
fn copies_of_tovolars_huntmaster_by_night() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = cast_new(&mut g, 0, "Tovolar's Huntmaster", first);
        // A card that's a copy of it isn't double-faced; a token copy is, with an exception too.
        let mut chose = false;
        let clone = cast_new(&mut g, 0, "Phyrexian Metamorph", |g| {
            chose |= g.legal_actions().contains(&Action::Pick(c));
            pick_card(g, c)
        });
        assert!(chose);
        turn_of(&mut g, 4, 1);
        let evil = put(&mut g, 0, "Endless Evil"); // a 1/1 copy at seat 0's upkeep
        attach(&mut g, evil, c);
        for turn in 4..3 + n as u32 {
            // It stays day.
            turn_of(&mut g, turn, turn as usize - 3);
            cast_new(&mut g, turn as usize - 3, BEAR, first);
        }
        turn_of(&mut g, 3 + n as u32, 0);
        let rite = cast_new(&mut g, 0, "Rite of Replication", |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(c)),
            _ => no_or_first(g),
        });
        assert_eq!(g.obj(rite).zone, Zone::Graveyard);
        let made = tokens(&g, 0, "Tovolar's Huntmaster");
        assert_eq!(made.len(), 2);
        assert_eq!(made.iter().filter(|&&x| g.power(x) == 1).count(), 1);
        g.lppc.night = Some(true);
        cast_new(&mut g, 0, "Opt", first);
        assert_eq!(g.def_of(clone).name, "Tovolar's Huntmaster");
        for x in [c, made[0], made[1]] {
            assert_eq!(g.def_of(x).name, "Tovolar's Packleader");
        }
    }
}

#[test]
fn arlinn_the_packs_hope() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = cast_new(&mut g, 0, "Arlinn, the Pack's Hope", first);
        assert_eq!((g.lppc.night, g.obj(c).loyalty), (Some(false), 4));
        act(&mut g, Action::Loyalty(c, 0));
        settle(&mut g);
        assert_eq!(g.obj(c).loyalty, 5);
        // Her player's creatures enter bigger, nobody else's do; a noncreature permanent doesn't.
        let bear = cast_new(&mut g, 0, BEAR, first);
        assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
        let ring = cast_new(&mut g, 0, "Sol Ring", first);
        assert_eq!(g.obj(ring).counters, 0);
        // On seat 1's turn: a creature card as though it had flash, not a sorcery.
        turn_of(&mut g, 4, 1);
        let theirs = cast_new(&mut g, 1, BEAR, first);
        assert_eq!(g.power(theirs), 2);
        let (b, s) = (hand(&mut g, 0, BEAR), hand(&mut g, 0, "Divination"));
        let other = hand(&mut g, 1, BEAR);
        act(&mut g, Action::PassPriority);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(b)) && !l.contains(&Action::Cast(s)));
        cast_with(&mut g, b, first);
        assert_eq!(g.power(b), 3);
        // "Until your next turn": over on seat 0's turn.
        let turn = 3 + n as u32;
        turn_of(&mut g, turn, 0);
        let late = cast_new(&mut g, 0, BEAR, first);
        assert_eq!(g.power(late), 2);
        assert_eq!(g.obj(other).zone, Zone::Hand);
    }
}

#[test]
fn arlinn_the_packs_hope_and_the_back_of_a_modal_double_faced_card() {
    // A creature spell cast as its back face has flash too (CR 712.8c); an artifact doesn't.
    for n in [2, 4] {
        for plus in [true, false] {
            let mut g = multi(n);
            let c = cast_new(&mut g, 0, "Arlinn, the Pack's Hope", first);
            if plus {
                act(&mut g, Action::Loyalty(c, 0));
                settle(&mut g);
            }
            on_seat_ones_turn(&mut g, &[]);
            let spider = hand(&mut g, 0, "Peter Parker // Amazing Spider-Man");
            let lantern = hand(&mut g, 0, "Tergrid, God of Fright // Tergrid's Lantern");
            let l = g.legal_actions();
            assert_eq!(l.contains(&Action::CastModal(spider, 1)), plus);
            assert!(!l.contains(&Action::CastModal(lantern, 1)));
            if plus {
                act(&mut g, Action::CastModal(spider, 1));
                settle(&mut g);
                assert_eq!(g.def_of(spider).name, "Amazing Spider-Man");
                assert_eq!((g.power(spider), g.toughness(spider)), (5, 5)); // and one counter
            }
        }
    }
}

#[test]
fn arlinn_the_packs_hopes_wolves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = cast_new(&mut g, 0, "Arlinn, the Pack's Hope", first);
        act(&mut g, Action::Loyalty(c, 1));
        settle(&mut g);
        assert_eq!((g.obj(c).loyalty, tokens(&g, 0, "Wolf").len()), (1, 2));
    }
}

#[test]
fn arlinn_the_moons_fury() {
    for n in [2, 4] {
        let mut g = multi(n);
        g.lppc.night = Some(true);
        let c = cast_new(&mut g, 0, "Arlinn, the Pack's Hope", first);
        assert_eq!(
            (g.def_of(c).name.as_str(), g.obj(c).loyalty),
            ("Arlinn, the Moon's Fury", 4)
        );
        // 0: a 5/5 creature that isn't a planeswalker, with haste, until end of turn.
        act(&mut g, Action::Loyalty(c, 1));
        settle(&mut g);
        let t = g.types_of(c);
        assert!(t.creature && t.legendary && !t.planeswalker);
        assert_eq!((g.power(c), g.toughness(c)), (5, 5));
        assert!(g.has_subtype(c, "Werewolf"));
        for k in [Keywords::TRAMPLE, Keywords::INDESTRUCTIBLE, Keywords::HASTE] {
            assert!(g.keywords(c).has(k));
        }
        let before = life(&g);
        attacks_on(&mut g, 3, 0);
        fight(&mut g, &[hits(n, c)]);
        assert_eq!(life(&g)[1], before[1] - 5);
        // One spell on turn 3 and none after: it stays night, and she's a planeswalker again.
        let turn = 3 + n as u32;
        turn_of(&mut g, turn, 0);
        let t = g.types_of(c);
        assert!(t.planeswalker && !t.creature);
        assert_eq!((g.lppc.night, g.obj(c).loyalty), (Some(true), 4));
        // +2: {R}{G}.
        act(&mut g, Action::Loyalty(c, 0));
        while !g.items.is_empty() {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((g.obj(c).loyalty, g.players[0].pool.len()), (6, 2));
    }
}

/// Offers each of `want` once, in this order, then stops choosing targets.
fn targets_then_stop(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return l[0];
        }
        if left.is_empty() {
            assert!(l.contains(&STOP), "{l:?}");
            return STOP;
        }
        let a = Action::Target(left.remove(0));
        assert!(l.contains(&a), "{a:?} in {l:?}");
        a
    }
}
const STOP: Action = Action::No;

#[test]
fn lightform() {
    for n in [2, 4] {
        let mut g = multi(n);
        let top = g.add_card(0, cid(DRAGON), Zone::Library);
        let c = hand(&mut g, 0, "Lightform");
        act(&mut g, Action::Cast(c));
        while g.obj(c).zone != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        // Until its ability resolves it isn't an Aura, and stays.
        assert!(!g.has_subtype(c, "Aura"));
        settle(&mut g);
        assert_eq!(g.obj(top).zone, Zone::Battlefield);
        assert!(g.obj(top).face_down);
        assert_eq!(g.obj(c).attached_to.map(|x| x.0), Some(top));
        assert!(g.has_subtype(c, "Aura") && g.types_of(c).enchantment && !g.types_of(c).creature);
        assert_eq!((g.power(top), g.toughness(top)), (2, 2));
        for k in [Keywords::FLYING, Keywords::LIFELINK] {
            assert!(g.keywords(top).has(k));
        }
        // Lifelink, a turn cycle later; the attachment lasts.
        let before = life(&g);
        attacks_on(&mut g, 3 + n as u32, 0);
        fight(&mut g, &[hits(n, top)]);
        assert_eq!((life(&g)[0], life(&g)[1]), (before[0] + 2, before[1] - 2));
        // The creature dies: the Aura goes to the graveyard.
        cast_new(&mut g, 0, "Murder", pick(vec![obj(top)]));
        assert_eq!(g.obj(top).zone, Zone::Graveyard);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert!(!g.has_subtype(c, "Aura"));
    }
}

#[test]
fn lightform_with_an_empty_library_or_gone() {
    // Nothing to manifest: an Aura attached to nothing (CR 704.5m).
    let mut g = multi(2);
    g.players[0].library.clear();
    let c = cast_new(&mut g, 0, "Lightform", first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    // Gone before its ability resolves: the card is manifested all the same.
    let mut g = multi(2);
    let top = g.add_card(0, cid(DRAGON), Zone::Library);
    let (c, d) = (hand(&mut g, 0, "Lightform"), hand(&mut g, 0, "Disenchant"));
    act(&mut g, Action::Cast(c));
    while g.obj(c).zone != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, d, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(g.obj(top).zone == Zone::Battlefield && g.obj(top).face_down);
    assert!(!g.keywords(top).has(Keywords::FLYING));
}

#[test]
fn cloudform() {
    for n in [2, 4] {
        let mut g = multi(n);
        let top = g.add_card(0, cid(DRAGON), Zone::Library);
        let c = cast_new(&mut g, 0, "Cloudform", first);
        assert_eq!(g.obj(c).attached_to.map(|x| x.0), Some(top));
        for k in [Keywords::FLYING, Keywords::HEXPROOF] {
            assert!(g.keywords(top).has(k));
        }
        // An opponent can't target the creature, but can target the Aura.
        let theirs = put(&mut g, 1, BEAR);
        let (kill, end) = (hand(&mut g, 1, "Murder"), hand(&mut g, 1, "Disenchant"));
        act(&mut g, Action::PassPriority);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(kill));
        assert_eq!(object_targets(&g), [theirs]);
        act(&mut g, Action::Target(obj(theirs)));
        settle(&mut g);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, end, pick(vec![obj(c)]));
        assert_eq!(
            (g.obj(c).zone, g.obj(top).zone),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert!(!g.keywords(top).has(Keywords::HEXPROOF));
    }
}

#[test]
fn assimilate_the_wounded() {
    for n in [2, 4] {
        let last = n - 1;
        let (mut g, v) = table(n, &[(1, BEAR), (1, BEAR), (last, "Elvish Visionary"), (0, BEAR)]);
        let old = graveyard(&mut g, 1, BEAR); // not from the battlefield
        for (spell, x) in [
            ("Murder", v[0]),
            ("Lightning Bolt", v[2]),
            ("Lightning Bolt", v[3]),
        ] {
            cast_new(&mut g, 0, spell, pick(vec![obj(x)]));
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        let c = hand(&mut g, 0, "Assimilate the Wounded");
        act(&mut g, Action::Cast(c));
        let mut offered = object_targets(&g);
        offered.sort_unstable();
        assert_eq!(offered, [v[0], v[2]], "not yours, not {old:?}");
        assert!(g.legal_actions().contains(&STOP), "up to one");
        let taken = if n == 2 { vec![v[0]] } else { vec![v[0], v[2]] };
        for &x in &taken {
            // One for each opponent.
            assert!(object_targets(&g).contains(&x));
            act(&mut g, Action::Target(obj(x)));
        }
        settle(&mut g);
        for x in taken {
            assert_eq!((g.obj(x).zone, who(&g, x)), (Zone::Battlefield, 0));
            assert_eq!(g.obj(x).counters, 1);
            assert!(g.types_of(x).artifact && g.types_of(x).creature && g.has_subtype(x, "Borg"));
            assert!(!g.has_subtype(x, "Bear") && !g.has_subtype(x, "Elf"));
        }
        assert_eq!(g.obj(v[2]).zone == Zone::Battlefield, n == 4);
        assert_eq!(g.obj(old).zone, Zone::Graveyard);
    }
}

#[test]
fn the_akroan_war() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(1, DRAGON), (1, BEAR), (0, BEAR)]);
        let around = n as u32;
        let saga = cast_new(&mut g, 0, "The Akroan War", pick(vec![obj(v[0])]));
        assert_eq!(who(&g, v[0]), 0);
        // Nobody has to attack yet.
        assert!(attacks_on(&mut g, 4, 1).contains(&Action::FinishAttacks));
        // II: seat 0's creatures needn't attack on their own turn, seat 1's must on theirs.
        assert!(attacks_on(&mut g, 3 + around, 0).contains(&Action::FinishAttacks));
        let l = attacks_on(&mut g, 4 + around, 1);
        assert!(can(&l, v[1]) && !l.contains(&Action::FinishAttacks));
        act(&mut g, l[0]);
        act(&mut g, Action::FinishAttacks);
        // III: the Bear is still tapped and kills itself; the untapped creatures live. Then the Saga
        // goes, and its owner has the Dragon back.
        turn_of(&mut g, 3 + 2 * around, 0);
        assert_eq!(g.obj(v[1]).zone, Zone::Graveyard);
        assert_eq!((g.obj(v[2]).zone, g.obj(v[2]).damage), (Zone::Battlefield, 0));
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        assert_eq!((g.obj(v[0]).zone, who(&g, v[0])), (Zone::Battlefield, 1));
        assert_eq!(g.obj(v[0]).damage, 0);
    }
}

#[test]
fn domineering_will() {
    for n in [2, 4] {
        let last = n - 1;
        let (mut g, v) = table(n, &[(1, BEAR), (1, DRAGON), (last, BEAR)]);
        tap(&mut g, v[1]);
        let at_you = if n > 2 {
            Action::AttackPlayer(v[0], 0)
        } else {
            Action::Attack(v[0])
        };
        turn_of(&mut g, 4, 1); // seat 1 untaps
        tap(&mut g, v[1]);
        attacks_on(&mut g, 4, 1);
        act(&mut g, at_you);
        act(&mut g, Action::FinishAttacks);
        let c = hand(&mut g, 0, "Domineering Will");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(0)));
        let offered = object_targets(&g);
        assert!(!offered.contains(&v[0]), "the attacker");
        assert!(offered.contains(&v[1]) && offered.contains(&v[2]));
        run(&mut g, targets_then_stop(vec![obj(v[1]), obj(v[2])]));
        for x in [v[1], v[2]] {
            assert_eq!((who(&g, x), g.obj(x).tapped), (0, false));
        }
        // They block if able.
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
        assert!(!g.legal_actions().contains(&Action::FinishBlocks));
        for blocker in [v[1], v[2]] {
            let attacker = v[0];
            act(&mut g, Action::Block { blocker, attacker });
        }
        act(&mut g, Action::FinishBlocks);
        turn_of(&mut g, 5, if n == 2 { 0 } else { 2 });
        assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
        assert_eq!(who(&g, v[1]), 1);
    }
}

#[test]
fn domineering_will_for_another_player_and_no_creatures() {
    let (mut g, v) = table(4, &[(1, DRAGON)]);
    cast_new(
        &mut g,
        0,
        "Domineering Will",
        targets_then_stop(vec![Target::Player(2), obj(v[0])]),
    );
    assert_eq!(who(&g, v[0]), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 1);
    let (mut g, v) = table(2, &[(1, DRAGON)]);
    cast_new(
        &mut g,
        0,
        "Domineering Will",
        targets_then_stop(vec![Target::Player(0)]),
    );
    assert_eq!(who(&g, v[0]), 1);
}

/// Seat 0 casts Master Warcraft in seat 1's first main phase of turn 4.
fn warcraft_on_seat_ones_turn(g: &mut Game) {
    turn_of(g, 4, 1);
    advance(g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::Main1);
    cast_new(g, 0, "Master Warcraft", first);
}

fn attack_list(creatures: &[ObjId], finish: bool) -> Vec<Action> {
    let mut l: Vec<Action> = creatures.iter().map(|&c| Action::Attack(c)).collect();
    if finish {
        l.push(Action::FinishAttacks);
    }
    l
}

fn same(mut a: Vec<Action>, mut b: Vec<Action>) {
    a.sort_unstable_by_key(|x| format!("{x:?}"));
    b.sort_unstable_by_key(|x| format!("{x:?}"));
    assert_eq!(a, b);
}

#[test]
fn master_warcraft() {
    for n in [2, 4] {
        // Seat 1's Juggernaut attacks each combat if able. The last seat has a blocker.
        let board = [
            (1, BEAR),
            (1, "Juggernaut"),
            (1, DRAGON),
            (0, "Savannah Lions"),
            (n - 1, BEAR),
        ];
        let (mut g, v) = table(n, &board[..if n == 2 { 4 } else { 5 }]);
        warcraft_on_seat_ones_turn(&mut g);
        // Seat 0 chooses; not attacking with the Juggernaut isn't legal (CR 508.1d).
        attacks_on(&mut g, 4, 0);
        assert_eq!(g.active, 1);
        same(g.legal_actions(), attack_list(&v[..3], false));
        act(&mut g, Action::Attack(v[0]));
        if n == 4 {
            // Which player it attacks is up to seat 1 (CR 508.1b).
            assert_eq!(g.pending, Pending::DeclareAttackers(1));
            same(
                g.legal_actions(),
                [0, 2, 3].map(|q| Action::AttackPlayer(v[0], q)).to_vec(),
            );
            act(&mut g, Action::AttackPlayer(v[0], 0));
        }
        assert_eq!(g.pending, Pending::DeclareAttackers(0));
        same(g.legal_actions(), attack_list(&v[1..3], false));
        act(&mut g, Action::Attack(v[1]));
        if n == 4 {
            act(&mut g, Action::AttackPlayer(v[1], 3));
        }
        // The Dragon stays home.
        same(g.legal_actions(), attack_list(&v[2..3], true));
        act(&mut g, Action::FinishAttacks);
        assert_eq!(g.combat.as_ref().unwrap().attackers, [v[0], v[1]]);
        assert!(g.obj(v[0]).tapped && !g.obj(v[2]).tapped);
        // Seat 0 declares every defending player's blocks.
        let mut sides = Vec::new();
        for _ in 0..n / 2 {
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
            assert_eq!(g.pending, Pending::DeclareBlockers(0));
            let side = g.block_side(0);
            sides.push(side);
            if side == 3 {
                let (blocker, attacker) = (v[4], v[1]);
                act(&mut g, Action::Block { blocker, attacker });
            }
            act(&mut g, Action::FinishBlocks);
        }
        sides.sort_unstable();
        assert_eq!(sides, if n == 2 { vec![0] } else { vec![0, 3] });
        // This turn only.
        turn_of(&mut g, 4 + n as u32, 1);
        if n == 4 {
            assert_eq!(g.obj(v[4]).zone, Zone::Graveyard);
        }
        attacks_on(&mut g, 4 + n as u32, 1);
        assert_eq!(g.active, 1);
    }
}

#[test]
fn master_warcraft_on_your_own_turn() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, BEAR), (0, DRAGON), (1, BEAR), (1, "Savannah Lions")]);
        cast_new(&mut g, 0, "Master Warcraft", first);
        // Your attackers as usual, then the other player's blocks.
        let l = attacks_on(&mut g, 3, 0);
        assert!(can(&l, v[0]) && can(&l, v[1]) && l.contains(&Action::FinishAttacks));
        act(&mut g, hits(n, v[0]));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert_eq!((g.pending, g.block_side(0)), (Pending::DeclareBlockers(0), 1));
        let (blocker, attacker) = (v[3], v[0]);
        act(&mut g, Action::Block { blocker, attacker });
        act(&mut g, Action::FinishBlocks);
        on_until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.obj(v[3]).zone, Zone::Graveyard);
        assert_eq!(g.obj(v[2]).zone, Zone::Battlefield);
    }
}

#[test]
fn master_warcraft_doesnt_make_anybody_pay_to_attack() {
    for n in [2, 4] {
        // In the four-player game every opponent of seat 1 has a Ghostly Prison.
        let mut board = vec![(1, BEAR), (1, "Juggernaut")];
        board.extend((0..n).filter(|&q| q != 1).map(|q| (q, "Ghostly Prison")));
        let (mut g, v) = table(n, &board);
        warcraft_on_seat_ones_turn(&mut g);
        attacks_on(&mut g, 4, 0);
        same(g.legal_actions(), attack_list(&v[..2], true));
        act(&mut g, Action::Attack(v[0]));
        assert_eq!(g.pending, Pending::DeclareAttackers(1));
        assert!(g.legal_actions().contains(&Action::No));
        assert_eq!(g.legal_actions().len(), n);
        act(&mut g, Action::No);
        // Not paid for: it isn't offered again.
        assert_eq!(g.pending, Pending::DeclareAttackers(0));
        same(g.legal_actions(), attack_list(&v[1..2], true));
        act(&mut g, Action::Attack(v[1]));
        let at = if n == 2 {
            Action::Attack(v[1])
        } else {
            Action::AttackPlayer(v[1], 0)
        };
        act(&mut g, at);
        act(&mut g, Action::FinishAttacks);
        assert_eq!(g.combat.as_ref().unwrap().attackers, [v[1]]);
        assert_eq!(
            g.permanents(1)
                .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
                .count(),
            2
        );
    }
}

#[test]
fn master_warcraft_only_before_attackers_and_the_newest_one() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(1, BEAR), (0, BEAR)]);
        let c = hand(&mut g, 0, "Master Warcraft");
        assert!(g.legal_actions().contains(&Action::Cast(c)));
        attacks_on(&mut g, 3, 0);
        act(&mut g, hits(n, v[1]));
        act(&mut g, Action::FinishAttacks);
        while g.step != Step::Main2 {
            if g.pending == Pending::Priority(0) {
                assert!(!g.legal_actions().contains(&Action::Cast(c)), "{:?}", g.step);
            }
            let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
                Action::FinishBlocks
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        assert!(!g.legal_actions().contains(&Action::Cast(c)));
        // Seat 1 answers seat 0's with one of their own: the newest counts.
        turn_of(&mut g, 4, 1);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        cast_with(&mut g, c, first);
        cast_new(&mut g, 1, "Master Warcraft", first);
        attacks_on(&mut g, 4, 1);
        act(
            &mut g,
            if n == 2 {
                Action::Attack(v[0])
            } else {
                Action::AttackPlayer(v[0], 0)
            },
        );
        act(&mut g, Action::FinishAttacks);
        // Seat 0's Bear is tapped from its own attack, so seat 0 gets another blocker.
        let lions = put(&mut g, 0, "Savannah Lions");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert_eq!((g.pending, g.block_side(1)), (Pending::DeclareBlockers(1), 0));
        let (blocker, attacker) = (lions, v[0]);
        act(&mut g, Action::Block { blocker, attacker });
    }
}

#[test]
fn master_warcrafts_player_leaves_while_choosing() {
    let (mut g, v) = table(4, &[(1, BEAR), (1, DRAGON)]);
    warcraft_on_seat_ones_turn(&mut g);
    attacks_on(&mut g, 4, 0);
    act(&mut g, Action::Attack(v[0]));
    act(&mut g, Action::AttackPlayer(v[0], 2));
    g.concede(0);
    // The active player goes on with what's declared.
    assert_eq!(g.pending, Pending::DeclareAttackers(1));
    assert!(can(&g.legal_actions(), v[1]) && g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.combat.as_ref().unwrap().attackers, [v[0]]);
}

const ALEXIOS: &str = "Alexios, Deimos of Kosmos";

#[test]
fn alexios_deimos_of_kosmos() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, ALEXIOS)]);
        let a = v[0];
        // An edict finds nothing else to take, and he stays.
        cast_new(&mut g, 0, "Innocent Blood", first);
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        // In turn order, each player gets him untapped, bigger and with haste. His owner has to
        // attack with him; the others have to attack somebody else, if there is anybody.
        for k in 0..=n {
            let (turn, q) = (3 + k as u32, k % n);
            turn_of_no(&mut g, turn, q);
            assert_eq!(who(&g, a), q, "{n} seats, turn {turn}");
            assert!(!g.obj(a).tapped);
            assert_eq!((g.power(a), g.toughness(a)), (4 + k as i32, 4 + k as i32));
            assert_eq!(g.keywords(a).has(Keywords::HASTE), k > 0);
            let l = attacks_on(&mut g, turn, q);
            if n == 2 && q == 1 {
                assert!(!can(&l, a) && l.contains(&Action::FinishAttacks));
                continue;
            }
            assert!(can(&l, a) && !l.contains(&Action::FinishAttacks));
            let action = if n == 2 {
                Action::Attack(a)
            } else {
                let others: Vec<usize> = (1..n).filter(|&x| x != q).collect();
                assert_eq!(whom(&l, a), others);
                Action::AttackPlayer(a, others[0])
            };
            let before: i32 = life(&g).iter().sum();
            fight(&mut g, &[action]);
            assert_eq!(life(&g).iter().sum::<i32>(), before - 4 - k as i32);
            assert_eq!(g.players[0].life, 40);
            assert!(g.obj(a).tapped);
        }
    }
}

#[test]
fn alexios_gets_his_counter_from_that_player() {
    // Seat 1's Vorinclex: seat 1 puts twice as many, everybody else half, rounded down.
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, ALEXIOS), (1, "Vorinclex, Monstrous Raider")]);
        turn_of_no(&mut g, 4, 1);
        assert_eq!((who(&g, v[0]), g.obj(v[0]).counters), (1, 2));
        turn_of_no(&mut g, 5, 2 % n);
        assert_eq!((who(&g, v[0]), g.obj(v[0]).counters), (2 % n, 2));
    }
}

const WORLDS: &str = "The Best of Both Worlds";

fn is_a_borg(g: &Game, x: ObjId) -> bool {
    let t = g.types_of(x);
    t.artifact && t.creature && g.has_subtype(x, "Borg") && !g.has_subtype(x, "Bear")
}

#[test]
fn the_best_of_both_worlds() {
    for n in [2, 4] {
        let (last, around) = (n - 1, n as u32);
        let board = [
            (last, BEAR),
            (1, "Ornithopter of Paradise"),
            (0, "Ornithopter of Paradise"),
            (0, BEAR),
        ];
        let (mut g, v) = table(n, &board);
        let c = hand(&mut g, 0, WORLDS);
        act(&mut g, Action::Cast(c));
        while g.pending != Pending::ChooseTarget(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(object_targets(&g), [v[0]], "not an artifact, not yours");
        act(&mut g, Action::Target(obj(v[0])));
        settle(&mut g);
        assert_eq!((who(&g, v[0]), g.obj(v[0]).counters), (0, 1));
        assert!(is_a_borg(&g, v[0]));
        let sizes = |g: &Game| {
            v.iter()
                .map(|&x| (g.power(x), g.toughness(x)))
                .collect::<Vec<_>>()
        };
        assert_eq!(sizes(&g), [(3, 3), (0, 2), (0, 2), (2, 2)]);
        // II
        turn_of_no(&mut g, 3 + around, 0);
        assert_eq!(sizes(&g), [(5, 5), (0, 2), (2, 4), (2, 2)]);
        turn_of_no(&mut g, 4 + around, 1);
        assert_eq!(sizes(&g), [(3, 3), (0, 2), (0, 2), (2, 2)]);
        assert!(who(&g, v[0]) == 0 && is_a_borg(&g, v[0]));
        // III
        turn_of_no(&mut g, 3 + 2 * around, 0);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!((g.obj(v[0]).zone, who(&g, v[0])), (Zone::Battlefield, last));
        assert_eq!(sizes(&g)[0], (2, 2));
        assert!(!g.types_of(v[0]).artifact && g.has_subtype(v[0], "Bear") && !g.has_subtype(v[0], "Borg"));
    }
}

#[test]
fn the_best_of_both_worlds_without_the_saga_or_the_borg() {
    for n in [2, 4] {
        let (last, around) = (n - 1, n as u32);
        // Gone before III: the Borg is yours for good.
        let (mut g, v) = table(n, &[(last, BEAR)]);
        let saga = cast_new(&mut g, 0, WORLDS, pick(vec![obj(v[0])]));
        cast_new(&mut g, 0, "Disenchant", pick(vec![obj(saga)]));
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        turn_of_no(&mut g, 3 + 2 * around, 0);
        assert!(who(&g, v[0]) == 0 && is_a_borg(&g, v[0]));
        // Gone with III on the stack: III still returns it.
        let (mut g, v) = table(n, &[(last, BEAR)]);
        let saga = cast_new(&mut g, 0, WORLDS, pick(vec![obj(v[0])]));
        on_until(&mut g, |g| {
            g.turn == 3 + 2 * around && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        cast_new(&mut g, 0, "Disenchant", pick(vec![obj(saga)]));
        assert_eq!((g.obj(v[0]).zone, who(&g, v[0])), (Zone::Battlefield, last));
        assert!(!is_a_borg(&g, v[0]));
        // The Borg died: III does nothing.
        let (mut g, v) = table(n, &[(last, BEAR)]);
        cast_new(&mut g, 0, WORLDS, pick(vec![obj(v[0])]));
        cast_new(&mut g, 0, "Murder", pick(vec![obj(v[0])]));
        turn_of_no(&mut g, 3 + 2 * around, 0);
        assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
    }
}

#[test]
fn the_best_of_both_worlds_doesnt_return_a_token() {
    // CR 111.8: a token that left the battlefield can't come back.
    for n in [2, 4] {
        let (last, around) = (n - 1, n as u32);
        let (mut g, _) = table(n, &[]);
        let is_zombie =
            |d: &bolt_core::CardDef| d.token && d.name == "Zombie" && d.types.creature && !d.types.artifact;
        let def = g.defs.iter().position(is_zombie).expect("a Zombie token");
        let zombie = g.add_card(last, def, Zone::Battlefield);
        let saga = cast_new(&mut g, 0, WORLDS, pick(vec![obj(zombie)]));
        assert!(who(&g, zombie) == 0 && is_a_borg(&g, zombie));
        turn_of_no(&mut g, 3 + 2 * around, 0);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        assert!(!g.battlefield.contains(&zombie), "{n} seats");
        assert!(!g.exile.contains(&zombie), "{n} seats");
        assert!(named(&g, 0, "Zombie").is_empty() && named(&g, last, "Zombie").is_empty());
    }
}

#[test]
fn alexios_can_attack_his_owners_planeswalkers() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, ALEXIOS), (0, "Jace Beleren")]);
        let (a, jace) = (v[0], v[1]);
        g.objects[jace.0 as usize].loyalty = 4;
        let l = attacks_on(&mut g, 4, 1);
        assert_eq!(who(&g, a), 1);
        let at_jace = Action::AttackPlaneswalker(a, jace);
        assert!(l.contains(&at_jace), "{n} seats");
        assert!(!l.contains(&Action::Attack(a)) && !whom(&l, a).contains(&0));
        assert_eq!(whom(&l, a), (2..n).collect::<Vec<_>>());
        // With only that to attack, he has to.
        assert!(!l.contains(&Action::FinishAttacks));
        fight(&mut g, &[at_jace]);
        assert_eq!(g.obj(jace).zone, Zone::Graveyard);
        assert_eq!(life(&g), vec![40; n]);
    }
}
