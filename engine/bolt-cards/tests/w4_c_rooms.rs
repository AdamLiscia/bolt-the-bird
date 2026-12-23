//! Cards push 4, core lane rooms: Ghostly Dancers and Entity Tracker to their full text ("whenever you
//! fully unlock a Room", "or unlock a locked door of a Room you control"). Scripts: pg_b.rs, w2_l2.rs.
//! Engine piece: bolt-core/src/game/w4c_replace2.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Unlocking door `k` of `room`.
fn door(room: ObjId, k: usize) -> Action {
    Action::Activate(room, bolt_core::ROOM_UNLOCK + k)
}

/// Seat 0 casts Ghostly Dancers and passes until its enters trigger asks; the answers offered (none if
/// it resolves without asking).
fn dancers_choice(g: &mut Game) -> Vec<Action> {
    let dancers = hand(g, 0, "Ghostly Dancers");
    act(g, Action::Cast(dancers));
    while !matches!(g.pending, Pending::Decide(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.obj(dancers).zone, Zone::Battlefield);
    if matches!(g.pending, Pending::Decide(0)) {
        g.legal_actions()
    } else {
        Vec::new()
    }
}

fn untap_lands(g: &mut Game) {
    for x in g.permanents(0).collect::<Vec<_>>() {
        if g.def_of(x).types.land {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

fn same(mut a: Vec<Action>, mut b: Vec<Action>) -> bool {
    a.sort_by_key(|x| format!("{x:?}"));
    b.sort_by_key(|x| format!("{x:?}"));
    a == b
}

/// An enchantment card in the graveyard and a Room with a locked door: one of the two, not neither.
#[test]
fn ghostly_dancers_returns_a_card_or_unlocks_a_door() {
    for n in [2, 4] {
        for unlock in [false, true] {
            let mut g = multi(n);
            let study = graveyard(&mut g, 0, "Rhystic Study");
            graveyard(&mut g, 0, "Grizzly Bears");
            graveyard(&mut g, 1, "Rhystic Study");
            let room = hand(&mut g, 0, "Walk-In Closet // Forgotten Cellar");
            cast_with(&mut g, room, first); // the left door is unlocked
            put(&mut g, far(n), "Dazzling Theater // Prop Room"); // another player's
            let choice = dancers_choice(&mut g);
            let want = [Action::Pick(study), door(room, 1)];
            assert!(same(choice.clone(), want.to_vec()), "{choice:?}");
            act(&mut g, want[usize::from(unlock)]);
            settle(&mut g);
            untap_lands(&mut g);
            let legal = g.legal_actions();
            assert_eq!(
                legal.contains(&door(room, 1)),
                !unlock,
                "still locked, or unlocked"
            );
            assert_eq!(
                tokens(&g, 0, "Spirit").len(),
                usize::from(unlock),
                "fully unlocked"
            );
            let zone = if unlock { Zone::Graveyard } else { Zone::Hand };
            assert_eq!(g.obj(study).zone, zone);
            // Forgotten Cellar's "when you unlock this door": spells from your graveyard.
            let bolt = graveyard(&mut g, 0, "Lightning Bolt");
            let cast = |a: &Action| matches!(a, Action::Cast(c) | Action::CastFromGraveyard(c) if *c == bolt);
            assert_eq!(g.legal_actions().iter().any(cast), unlock);
        }
    }
}

/// Only one of the two is possible: it isn't optional.
#[test]
fn ghostly_dancers_does_the_only_thing_it_can() {
    for n in [2, 4] {
        // Only a card to return; the Room is fully unlocked.
        let mut g = multi(n);
        let room = hand(&mut g, 0, "Walk-In Closet // Forgotten Cellar");
        cast_with(&mut g, room, first);
        act(&mut g, door(room, 1));
        settle(&mut g);
        let study = graveyard(&mut g, 0, "Rhystic Study");
        assert_eq!(dancers_choice(&mut g), [Action::Pick(study)]);
        act(&mut g, Action::Pick(study));
        settle(&mut g);
        assert_eq!(g.obj(study).zone, Zone::Hand);

        // Only a door to unlock, for no mana: Bottomless Pool's own trigger comes too.
        let mut g = multi(n);
        let room = hand(&mut g, 0, "Bottomless Pool // Locker Room");
        act(&mut g, Action::CastOmen(room));
        settle(&mut g);
        let bears = put(&mut g, far(n), "Grizzly Bears");
        assert_eq!(dancers_choice(&mut g), [door(room, 0)]);
        let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
        let before = untapped(&g);
        act(&mut g, door(room, 0));
        assert_eq!(untapped(&g), before, "nothing is paid");
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Hand);
        assert_eq!(tokens(&g, 0, "Spirit").len(), 1);

        // Neither: nothing is asked, and nothing happens.
        let mut g = multi(n);
        graveyard(&mut g, 0, "Grizzly Bears");
        put(&mut g, far(n), "Dazzling Theater // Prop Room");
        assert!(dancers_choice(&mut g).is_empty());
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(tokens(&g, 0, "Spirit").is_empty());
    }
}

/// A Room put onto the battlefield without being cast has both doors locked: either can be unlocked,
/// and one isn't "fully".
#[test]
fn ghostly_dancers_unlocks_one_of_two_locked_doors() {
    for n in [2, 4] {
        for k in [0, 1] {
            let mut g = multi(n);
            let room = put(&mut g, 0, "Dazzling Theater // Prop Room");
            let choice = dancers_choice(&mut g);
            assert!(
                same(choice.clone(), vec![door(room, 0), door(room, 1)]),
                "{choice:?}"
            );
            act(&mut g, door(room, k));
            settle(&mut g);
            untap_lands(&mut g);
            let legal = g.legal_actions();
            assert!(!legal.contains(&door(room, k)), "unlocked");
            assert!(legal.contains(&door(room, 1 - k)), "still locked");
            assert!(tokens(&g, 0, "Spirit").is_empty());
        }
    }
}

/// Entity Tracker and Ghostly Dancers: a Room entering, then its other door; another player's Room
/// does nothing.
#[test]
fn eerie_triggers_as_a_room_is_fully_unlocked() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Entity Tracker");
        put(&mut g, 0, "Ghostly Dancers");
        put(&mut g, far(n), "Entity Tracker");
        let hands = |g: &Game| (g.players[0].hand.len(), g.players[far(n)].hand.len());
        let room = hand(&mut g, 0, "Walk-In Closet // Forgotten Cellar");
        let before = hands(&g);
        cast_with(&mut g, room, first);
        assert_eq!(hands(&g), before, "one cast, one drawn as it entered");
        assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
        act(&mut g, door(room, 1));
        settle(&mut g);
        assert_eq!(hands(&g), (before.0 + 1, before.1), "fully unlocked");
        assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
    }
}

/// The Room on offer is another player's card, and that player concedes while seat 0 is asked: it
/// leaves with them (CR 800.4a), and seat 0 does what's still possible (CR 609.3). With two players the
/// game is over.
#[test]
fn ghostly_dancers_when_the_rooms_owner_concedes() {
    for n in [2, 4] {
        for card in [false, true] {
            let mut g = multi(n);
            let room = put(&mut g, far(n), "Dazzling Theater // Prop Room");
            g.objects[room.0 as usize].controller = 0;
            let study = card.then(|| graveyard(&mut g, 0, "Rhystic Study"));
            let mut want = vec![door(room, 0), door(room, 1)];
            want.extend(study.map(Action::Pick));
            let choice = dancers_choice(&mut g);
            assert!(same(choice.clone(), want), "{choice:?}");
            g.concede(far(n));
            assert_eq!(g.is_over(), n == 2);
            if n == 2 {
                continue;
            }
            assert_eq!(g.obj(room).zone, Zone::Left);
            assert_eq!(g.pending, Pending::Decide(0));
            let answer = study.map_or(Action::No, Action::Pick);
            assert_eq!(g.legal_actions(), [answer]);
            act(&mut g, answer);
            settle(&mut g);
            assert_eq!(g.pending, Pending::Priority(0));
            assert!(study.is_none_or(|c| g.obj(c).zone == Zone::Hand));
        }
    }
}
