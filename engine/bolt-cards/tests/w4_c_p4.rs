//! Cards push 4, engine lane p4. Scripts in src/scripts/w4_c_p4.rs, engine in bolt-core's game/w4c_p4.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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

// ---- the lane's list ----

#[test]
fn every_lane_p4_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P4_SCRIPTED {
        supported(name);
    }
    // Waiting for push 3's lanes (the claims are kept):
    // Muxus, Goblin Grandee: [needs:count] its attack line's +1/+1 for each other Goblin you control
    // Thranduil, Sindarin Liege: [needs:token=elf_1_1_green] and its spell half
    // Heroes' Podium: [needs:count] +1/+1 for each other legendary creature, relative to each one
}

// ---- all matching cards to hand ----

#[test]
fn goblin_ringleader_takes_every_goblin_and_you_order_the_rest() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &[
            "Swab Goblin",
            "Murder",
            "Krenko, Mob Boss",
            "Shock",
            "Goblin Ringleader",
        ],
    );
    let r = hand(&mut g, 0, "Goblin Ringleader");
    cast_with(&mut g, r, names(&["Shock", "Murder"]));
    assert_eq!(count(&g, &t, Zone::Hand), 2);
    assert!(zone(&g, t[0]) == Zone::Hand && zone(&g, t[2]) == Zone::Hand);
    // Shock was put on the bottom first, then Murder under it.
    assert_eq!(g.players[0].library[..2], [t[1], t[3]]);
    assert_eq!(
        g.players[0].library.last(),
        Some(&t[4]),
        "the fifth card isn't looked at"
    );
}

#[test]
fn sylvan_messenger_takes_every_elf() {
    let mut g = game2();
    // Realmwalker has changeling: it's an Elf card in the library too (CR 702.73a).
    let t = top(
        &mut g,
        0,
        &["Elvish Warrior", "Realmwalker", "Swab Goblin", "Llanowar Elves"],
    );
    let m = hand(&mut g, 0, "Sylvan Messenger");
    cast_with(&mut g, m, first);
    assert_eq!(count(&g, &t, Zone::Hand), 3);
    assert_eq!(g.players[0].library[0], t[2]);
}

#[test]
fn cantankerous_keepers_cost_less_for_elves_and_take_milled_elves() {
    let mut g = game2();
    put(&mut g, 0, "Elvish Warrior");
    put(&mut g, 0, "Elvish Warrior");
    put(&mut g, 1, "Elvish Warrior"); // not yours
    let t = top(&mut g, 0, &["Llanowar Elves", "Murder", "Elvish Mystic", "Shock"]);
    let k = hand(&mut g, 0, "Cantankerous Keepers");
    cast_with(&mut g, k, first);
    assert_eq!(lands_tapped(&g, 0), 4, "{{5}}{{G}} less {{2}}");
    assert!(zone(&g, t[0]) == Zone::Hand && zone(&g, t[2]) == Zone::Hand);
    assert_eq!(count(&g, &t, Zone::Graveyard), 2);
}

// ---- reveal until ----

#[test]
fn proteus_staff_replaces_a_creature_from_its_controllers_library() {
    let mut g = multi(4);
    let staff = put(&mut g, 0, "Proteus Staff");
    let bear = put(&mut g, 2, "Bear Cub");
    let t = top(&mut g, 2, &["Murder", "Shock", "Elvish Warrior", "Swab Goblin"]);
    let mine = top(&mut g, 0, &["Swab Goblin"]);
    activate(&mut g, staff, 0);
    let mut asked = Vec::new();
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        pick(vec![obj(bear)])(g)
    });
    assert_eq!(zone(&g, bear), Zone::Library);
    assert_eq!((zone(&g, t[2]), g.obj(t[2]).controller), (Zone::Battlefield, 2));
    assert_eq!(zone(&g, t[3]), Zone::Library);
    assert_eq!(zone(&g, mine[0]), Zone::Library, "your library isn't touched");
    assert_eq!(bottom(&g, 2, 3), sorted(&[bear, t[0], t[1]]));
    assert_eq!(asked, [2], "that player orders the two cards");
}

#[test]
fn proteus_staff_on_a_stolen_creature_uses_its_controller() {
    let mut g = game2();
    let staff = put(&mut g, 0, "Proteus Staff");
    let bear = put(&mut g, 1, "Bear Cub");
    g.objects[bear.0 as usize].controller = 0;
    let t = top(&mut g, 0, &["Elvish Warrior"]);
    activate(&mut g, staff, 0);
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(g.players[1].library[0], bear, "the bottom of its owner's library");
    assert_eq!((zone(&g, t[0]), g.obj(t[0]).controller), (Zone::Battlefield, 0));
}

#[test]
fn synthetic_destiny_swaps_your_creatures_at_the_next_end_step() {
    let mut g = game2();
    let a = put(&mut g, 0, "Bear Cub");
    let b = put(&mut g, 0, "Elvish Warrior");
    let theirs = put(&mut g, 1, "Bear Cub");
    let t = top(
        &mut g,
        0,
        &["Murder", "Soul Warden", "Shock", "Swab Goblin", "Llanowar Elves"],
    );
    let s = hand(&mut g, 0, "Synthetic Destiny");
    cast_with(&mut g, s, first);
    assert!(zone(&g, a) == Zone::Exile && zone(&g, b) == Zone::Exile);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    assert_eq!(count(&g, &t, Zone::Library), 5, "nothing until the end step");
    let before = g.players[0].life;
    advance(&mut g, |g| {
        g.step == Step::End
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(1)
    });
    assert!(zone(&g, t[1]) == Zone::Battlefield && zone(&g, t[3]) == Zone::Battlefield);
    assert_eq!(count(&g, &t, Zone::Library), 3, "two creature cards, no more");
    // They entered together, so Soul Warden saw Swab Goblin enter (CR 603.6a).
    assert_eq!(g.players[0].life, before + 1);
}

#[test]
fn creatures_entering_together_each_see_the_others() {
    // Swab Goblin is moved first (it's on top), Soul Warden second: the Warden still sees it.
    for order in [["Swab Goblin", "Soul Warden"], ["Soul Warden", "Swab Goblin"]] {
        let mut g = game2();
        put(&mut g, 0, "Bear Cub");
        put(&mut g, 0, "Bear Cub");
        top(&mut g, 0, &order);
        let s = hand(&mut g, 0, "Synthetic Destiny");
        cast_with(&mut g, s, first);
        let before = g.players[0].life;
        advance(&mut g, |g| {
            g.step == Step::End
                && g.items.is_empty()
                && g.triggered.is_empty()
                && g.pending == Pending::Priority(1)
        });
        assert_eq!(named(&g, 0, "Soul Warden").len(), 1);
        assert_eq!(g.players[0].life, before + 1, "{order:?}");
    }
}

#[test]
fn identity_echo_exiles_yours_for_the_next_creature_or_planeswalker() {
    let mut g = game2();
    let e = put(&mut g, 0, "Identity Echo");
    let mine = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 1, "Bear Cub");
    let t = top(
        &mut g,
        0,
        &["Murder", "Sol Ring", "Garruk Wildspeaker", "Elvish Warrior"],
    );
    activate(&mut g, e, 0);
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(mine)]));
    assert_eq!(zone(&g, mine), Zone::Exile);
    assert_eq!(zone(&g, t[2]), Zone::Battlefield);
    assert_eq!(g.obj(t[2]).loyalty, 3);
    assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
    assert_eq!(zone(&g, t[3]), Zone::Library);
}

#[test]
fn skyserpent_seeker_exhausts_for_two_tapped_lands_and_a_counter() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skyserpent Seeker");
    let t = top(&mut g, 0, &["Forest", "Murder", "Island", "Swamp"]);
    activate(&mut g, s, 0);
    settle(&mut g);
    for c in [t[0], t[2]] {
        assert!(zone(&g, c) == Zone::Battlefield && g.obj(c).tapped);
    }
    assert_eq!(zone(&g, t[3]), Zone::Library);
    assert_eq!(g.players[0].library[0], t[1]);
    assert_eq!(g.obj(s).counters, 1);
    assert!(!can_activate(&g, s, 0), "only once");
}

#[test]
fn uss_voyager_fetches_two_lands_and_stations() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Murder", "Forest", "Island"]);
    let v = hand(&mut g, 0, "U.S.S. Voyager, Lone Wanderer");
    cast_with(&mut g, v, first);
    assert!([t[1], t[2]]
        .iter()
        .all(|&c| zone(&g, c) == Zone::Battlefield && g.obj(c).tapped));
    assert!(!g.types_of(v).creature);
    let big = put(&mut g, 0, "Ghalta, Primal Hunger");
    act(&mut g, Action::ActivateWith(v, 0, big));
    settle(&mut g);
    assert!(g.obj(big).tapped);
    assert!(
        g.types_of(v).creature
            && g.keywords(v).has(Keywords::FLYING)
            && g.keywords(v).has(Keywords::VIGILANCE)
    );
}

#[test]
fn until_runs_out_of_library() {
    // Fewer land cards than asked for: all of them (CR 609.3), and the game goes on.
    let mut g = game2();
    g.players[0].library.clear();
    let t = top(&mut g, 0, &["Murder", "Forest", "Shock"]);
    let v = hand(&mut g, 0, "U.S.S. Voyager, Lone Wanderer");
    cast_with(&mut g, v, first);
    assert_eq!(zone(&g, t[1]), Zone::Battlefield);
    assert_eq!(g.players[0].library.len(), 2);
}

#[test]
fn open_the_way_finds_x_lands() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Forest", "Murder", "Island", "Swamp"]);
    let o = hand(&mut g, 0, "Open the Way");
    act(&mut g, Action::CastX(o, 2));
    settle(&mut g);
    assert!([t[0], t[2]]
        .iter()
        .all(|&c| zone(&g, c) == Zone::Battlefield && g.obj(c).tapped));
    assert_eq!(zone(&g, t[3]), Zone::Library);
}

/// The X values offered for `card`.
fn xs(g: &Game, card: ObjId) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastX(c, x) if c == card => Some(x),
            _ => None,
        })
        .collect()
}

#[test]
fn open_the_way_caps_x_at_the_players_in_the_game() {
    for n in [2, 4] {
        let mut g = multi(n);
        let other = hand(&mut g, 0, "Exsanguinate");
        let modal_free = xs(&g, other);
        assert!(modal_free.contains(&9), "{modal_free:?}");
        let o = hand(&mut g, 0, "Open the Way");
        assert_eq!(xs(&g, o), (0..=n as u8).collect::<Vec<u8>>(), "{n} players");
        assert_eq!(xs(&g, other), modal_free, "another X spell is offered as before");
    }
    // Players who left the game don't count (CR 800.4a): seat 2 lost.
    let mut g = multi(4);
    let o = hand(&mut g, 0, "Open the Way");
    g.players[2].life = 0;
    act(&mut g, Action::PassPriority);
    advance(&mut g, |g| {
        g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(g.has_left(2));
    assert_eq!(xs(&g, o), [0, 1, 2, 3]);
}

#[test]
fn the_x_cap_leaves_every_other_action_unchanged() {
    // The same position with and without an Open the Way in the game (in an opponent's hand).
    let build = |with: bool| {
        let mut g = game2();
        for n in [
            "Exsanguinate",
            "Mind Grind",
            "Walking Ballista",
            "Hydroid Krasis",
            "Crackle with Power",
            "Shock",
        ] {
            hand(&mut g, 0, n);
        }
        put(&mut g, 0, "Walking Ballista");
        if with {
            hand(&mut g, 1, "Open the Way");
        }
        g.legal_actions()
    };
    assert_eq!(build(false), build(true));
}

// ---- look, take, else ----

#[test]
fn planar_genesis_takes_a_land_or_else_a_card() {
    let cards = ["Murder", "Forest", "Bear Cub", "Shock"];
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let p = hand(&mut g, 0, "Planar Genesis");
    cast_with(&mut g, p, |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefieldTappedElseHand));
        assert_eq!(offered(g).len(), 1, "only the land");
        names(&["Forest"])(g)
    });
    assert!(zone(&g, t[1]) == Zone::Battlefield && g.obj(t[1]).tapped);
    assert_eq!(count(&g, &t, Zone::Hand), 0);
    assert_eq!(bottom(&g, 0, 3), sorted(&[t[0], t[2], t[3]]));

    // Declined: a card must be put into your hand, the land being one choice.
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let p = hand(&mut g, 0, "Planar Genesis");
    cast_with(&mut g, p, |g| match asks(g) {
        Some(W4cP4Ask::ToHand) => {
            assert_eq!(offered(g).len(), 4);
            assert!(!g.legal_actions().contains(&Action::No), "it isn't optional");
            Action::Pick(t[1])
        }
        _ => Action::No,
    });
    assert_eq!(zone(&g, t[1]), Zone::Hand);
}

#[test]
fn risen_reef_puts_the_land_or_draws_the_card() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Forest", "Island", "Murder"]);
    let r = hand(&mut g, 0, "Risen Reef");
    cast_with(&mut g, r, names(&["Forest"]));
    assert!(zone(&g, t[0]) == Zone::Battlefield && g.obj(t[0]).tapped);
    // Another Elemental: the land is declined, so it goes to the hand.
    let f = hand(&mut g, 0, "Fusion Elemental");
    act(&mut g, Action::Cast(f));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    // A nonland card just goes to the hand.
    let f = hand(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, f, |g| panic!("nothing to ask: {:?}", g.decision));
    assert_eq!(zone(&g, t[2]), Zone::Hand);
    // Not an Elemental: nothing.
    let n = g.players[0].library.len();
    let b = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].library.len(), n);
}

#[test]
fn explorers_scope_looks_as_the_creature_attacks() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let s = put(&mut g, 0, "Explorer's Scope");
    activate(&mut g, s, 0);
    run(&mut g, pick(vec![obj(bear)]));
    let t = top(&mut g, 0, &["Forest", "Murder"]);
    attack_with(&mut g, &[(bear, 1)], |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefieldTapped));
        assert_eq!(g.pending, Pending::Decide(0));
        names(&["Forest"])(g)
    });
    assert!(zone(&g, t[0]) == Zone::Battlefield && g.obj(t[0]).tapped);

    // A nonland card is shown to you and stays on top.
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let s = put(&mut g, 0, "Explorer's Scope");
    activate(&mut g, s, 0);
    run(&mut g, pick(vec![obj(bear)]));
    let t = top(&mut g, 0, &["Murder"]);
    let mut shown = 0;
    attack_with(&mut g, &[(bear, 1)], |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::NothingToTake));
        assert_eq!(g.legal_actions(), [Action::No]);
        shown += 1;
        Action::No
    });
    assert_eq!(shown, 1);
    assert_eq!(g.players[0].library.last(), Some(&t[0]));
}

#[test]
fn seismic_sense_takes_a_creature_or_land() {
    let mut g = game_with(2, 1); // five lands
    let t = top(
        &mut g,
        0,
        &[
            "Murder",
            "Bear Cub",
            "Forest",
            "Shock",
            "Divination",
            "Swab Goblin",
        ],
    );
    let s = hand(&mut g, 0, "Seismic Sense");
    cast_with(&mut g, s, |g| {
        assert_eq!(
            sorted(&offered(g)),
            sorted(&[t[1], t[2]]),
            "five cards, two of them match"
        );
        assert!(g.legal_actions().contains(&Action::No));
        Action::Pick(t[1])
    });
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    assert_eq!(g.players[0].library.last(), Some(&t[5]));
    assert_eq!(bottom(&g, 0, 4), sorted(&[t[0], t[2], t[3], t[4]]));
}

#[test]
fn consult_the_star_charts_takes_one_or_two_if_kicked() {
    for kicked in [false, true] {
        let mut g = game_with(2, 2);
        let t = top(
            &mut g,
            0,
            &["Murder", "Bear Cub", "Forest", "Shock", "Divination"],
        );
        let s = hand(&mut g, 0, "Consult the Star Charts");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(s)
            } else {
                Action::Cast(s)
            },
        );
        run(&mut g, |g| {
            assert!(!g.legal_actions().contains(&Action::No), "not optional");
            names(&["Shock", "Forest"])(g)
        });
        assert_eq!(count(&g, &t, Zone::Hand), if kicked { 2 } else { 1 });
        assert_eq!(count(&g, &t, Zone::Library), if kicked { 3 } else { 4 });
    }
}

#[test]
fn pictures_of_spider_man_take_up_to_two_and_make_a_treasure() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &["Bear Cub", "Murder", "Swab Goblin", "Elvish Warrior", "Shock"],
    );
    let p = hand(&mut g, 0, "Pictures of Spider-Man");
    let mut asked = 0;
    cast_with(&mut g, p, |g| {
        asked += 1;
        Action::Pick(offered(g)[0])
    });
    assert_eq!((asked, count(&g, &t, Zone::Hand)), (2, 2));
    assert_eq!(count(&g, &t, Zone::Library), 3);
    activate(&mut g, p, 0);
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn pulsar_squadron_ace_grows_unless_you_take_a_spacecraft() {
    for take in [true, false] {
        let mut g = game2();
        let t = top(&mut g, 0, &["Bear Cub", "Hearthhull, the Worldseed", "Shock"]);
        let a = hand(&mut g, 0, "Pulsar Squadron Ace");
        cast_with(&mut g, a, |g| {
            assert_eq!(offered(g), [t[1]]);
            if take {
                Action::Pick(t[1])
            } else {
                Action::No
            }
        });
        assert_eq!(zone(&g, t[1]) == Zone::Hand, take);
        assert_eq!(g.obj(a).counters, i32::from(!take));
    }
}

#[test]
fn icon_of_ancestry_pumps_and_finds_the_chosen_type() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Elvish Warrior");
    let bear = put(&mut g, 0, "Bear Cub");
    let icon = hand(&mut g, 0, "Icon of Ancestry");
    act(&mut g, Action::Cast(icon));
    run(&mut g, |g| match &g.decision {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            Action::Mode(options.iter().position(|t| t == "Elf").expect("Elf") as u8)
        }
        _ => first(g),
    });
    assert_eq!(g.obj(icon).chosen_type.as_deref(), Some("Elf"));
    assert_eq!((g.power(elf), g.power(bear)), (3, 2));
    let t = top(
        &mut g,
        0,
        &["Llanowar Elves", "Swab Goblin", "Murder", "Elvish Mystic"],
    );
    activate(&mut g, icon, 0);
    run(&mut g, |g| {
        assert_eq!(
            offered(g),
            [t[0]],
            "a creature card of the chosen type, of the top three"
        );
        Action::Pick(t[0])
    });
    assert_eq!(zone(&g, t[0]), Zone::Hand);
    assert_eq!(bottom(&g, 0, 2), sorted(&t[1..3]));
}

#[test]
fn kaalia_takes_one_for_each_type() {
    let mut g = game2();
    let cards = [
        "Serra Angel",
        "Rune-Scarred Demon",
        "Shivan Dragon",
        "Chardalyn Dragon",
        "Murder",
        "Bear Cub",
    ];
    let t = top(&mut g, 0, &cards);
    let k = hand(&mut g, 0, "Kaalia, Zenith Seeker");
    let mut seen = Vec::new();
    cast_with(&mut g, k, |g| {
        seen.push(offered(g).len());
        assert!(g.legal_actions().contains(&Action::No));
        Action::Pick(*offered(g).last().unwrap())
    });
    // Four to choose from; after a Dragon the other Dragon isn't offered.
    assert_eq!(seen, [4, 2, 1]);
    assert_eq!(count(&g, &t, Zone::Hand), 3);
    assert_eq!(zone(&g, t[3]), Zone::Hand);
    assert_eq!(bottom(&g, 0, 3), sorted(&[t[2], t[4], t[5]]));
}

#[test]
fn kaalia_counts_a_changeling_for_whichever_type_is_free() {
    // A changeling is an Angel, a Demon and a Dragon: with it, two Dragons don't fit, but it and one
    // Dragon and one Angel do.
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &[
            "Realmwalker",
            "Shivan Dragon",
            "Serra Angel",
            "Chardalyn Dragon",
            "Shock",
            "Murder",
        ],
    );
    let k = hand(&mut g, 0, "Kaalia, Zenith Seeker");
    cast_with(&mut g, k, names(&["Realmwalker", "Shivan Dragon", "Serra Angel"]));
    assert_eq!(count(&g, &t[..3], Zone::Hand), 3);
    assert_eq!(zone(&g, t[3]), Zone::Library);
}

#[test]
fn green_suns_twilight_takes_a_creature_and_a_land_to_hand() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Bear Cub", "Forest", "Island", "Murder"]);
    let s = hand(&mut g, 0, "Green Sun's Twilight");
    act(&mut g, Action::CastX(s, 2)); // three cards
    let mut first_ask = true;
    run(&mut g, |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToHand));
        assert_eq!(
            g.legal_actions().contains(&Action::No),
            !first_ask,
            "at least one"
        );
        let a = if first_ask {
            Action::Pick(t[2])
        } else {
            Action::Pick(t[0])
        };
        assert_eq!(offered(g).len(), if first_ask { 3 } else { 1 });
        first_ask = false;
        a
    });
    assert!(zone(&g, t[0]) == Zone::Hand && zone(&g, t[2]) == Zone::Hand);
    assert_eq!(g.players[0].library[0], t[1]);
    assert_eq!(g.players[0].library.last(), Some(&t[3]));
}

#[test]
fn green_suns_twilight_at_five_puts_both_in_one_place() {
    let cards = ["Bear Cub", "Forest", "Island", "Murder", "Shock", "Swab Goblin"];
    // Onto the battlefield (untapped), both.
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let s = hand(&mut g, 0, "Green Sun's Twilight");
    act(&mut g, Action::CastX(s, 5));
    run(&mut g, |g| {
        assert!(matches!(
            asks(g),
            Some(W4cP4Ask::ToBattlefieldElseHand | W4cP4Ask::ToBattlefield)
        ));
        names(&["Swab Goblin", "Forest"])(g)
    });
    assert!(zone(&g, t[5]) == Zone::Battlefield && zone(&g, t[1]) == Zone::Battlefield);
    assert!(!g.obj(t[1]).tapped);
    assert_eq!(count(&g, &t, Zone::Hand), 0);
    // Into the hand, both.
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let s = hand(&mut g, 0, "Green Sun's Twilight");
    act(&mut g, Action::CastX(s, 5));
    run(&mut g, |g| match asks(g) {
        Some(W4cP4Ask::ToHand) => names(&["Swab Goblin", "Forest"])(g),
        _ => Action::No,
    });
    assert!(zone(&g, t[5]) == Zone::Hand && zone(&g, t[1]) == Zone::Hand);
}

// ---- mill, then take ----

#[test]
fn eerie_gravestone_draws_then_digs() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &["Shock", "Bear Cub", "Murder", "Swab Goblin", "Forest"],
    );
    let e = hand(&mut g, 0, "Eerie Gravestone");
    cast_with(&mut g, e, first);
    assert_eq!(zone(&g, t[0]), Zone::Hand);
    activate(&mut g, e, 0);
    run(&mut g, |g| {
        assert_eq!(sorted(&offered(g)), sorted(&[t[1], t[3]]));
        Action::Pick(t[3])
    });
    assert_eq!(zone(&g, t[3]), Zone::Hand);
    assert_eq!(count(&g, &t, Zone::Graveyard), 3);
    assert_eq!(zone(&g, e), Zone::Graveyard);
}

#[test]
fn rick_jones_finds_a_hero_or_enchantment() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rick Jones, Destined Sidekick");
    let t = top(
        &mut g,
        0,
        &["Rancor", "Shuri, Wakandan Inventor", "Bear Cub", "Forest"],
    );
    activate(&mut g, r, 0);
    run(&mut g, |g| {
        assert_eq!(sorted(&offered(g)), sorted(&t[..2]));
        assert!(g.legal_actions().contains(&Action::No));
        Action::Pick(t[1])
    });
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    assert_eq!(count(&g, &t, Zone::Graveyard), 3);
}

#[test]
fn town_greeter_gains_life_only_for_a_town() {
    for (want, gain) in [("Starting Town", 2), ("Forest", 0)] {
        let mut g = game2();
        let t = top(&mut g, 0, &["Starting Town", "Murder", "Forest", "Shock"]);
        let c = hand(&mut g, 0, "Town Greeter");
        let before = g.players[0].life;
        cast_with(&mut g, c, names(&[want]));
        assert_eq!(g.players[0].life, before + gain, "{want}");
        assert_eq!(
            (count(&g, &t, Zone::Hand), count(&g, &t, Zone::Graveyard)),
            (1, 3)
        );
    }
}

#[test]
fn leyline_dowser_mills_for_a_spell_and_untaps() {
    let mut g = game2();
    let d = put(&mut g, 0, "Leyline Dowser");
    let plain = put(&mut g, 0, "Bear Cub");
    let legend = put(&mut g, 0, "Krenko, Mob Boss");
    let t = top(&mut g, 0, &["Shock", "Bear Cub"]);
    activate(&mut g, d, 0);
    run(&mut g, names(&["Shock"]));
    assert_eq!(zone(&g, t[0]), Zone::Hand);
    assert!(g.obj(d).tapped);
    let taps: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::ActivateWith(c, 1, _) if c == d))
        .collect();
    assert_eq!(taps, [Action::ActivateWith(d, 1, legend)]);
    act(&mut g, taps[0]);
    settle(&mut g);
    assert!(!g.obj(d).tapped && g.obj(legend).tapped && !g.obj(plain).tapped);
    activate(&mut g, d, 0);
    run(&mut g, |g| {
        panic!("a creature card isn't offered: {:?}", g.decision)
    });
    assert_eq!(zone(&g, t[1]), Zone::Graveyard);
}

#[test]
fn vastlands_scavengers_spell_must_take_a_creature() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Vastlands Scavenger // Bind to Life");
    cast_with(&mut g, v, first);
    assert!(g.is_prepared(v));
    let t = top(
        &mut g,
        0,
        &[
            "Bear Cub",
            "Murder",
            "Swab Goblin",
            "Forest",
            "Shock",
            "Island",
            "Swamp",
        ],
    );
    act(&mut g, Action::CastOmen(v));
    run(&mut g, |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefield));
        assert!(!g.legal_actions().contains(&Action::No), "not optional");
        Action::Pick(t[2])
    });
    assert_eq!(zone(&g, t[2]), Zone::Battlefield);
    assert_eq!(count(&g, &t, Zone::Graveyard), 6);
    assert!(!g.is_prepared(v));
}

// ---- any number onto the battlefield ----

#[test]
fn through_the_forest_gate_takes_any_number_of_lands() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Forest", "Murder", "Island", "Swamp"]);
    let s = hand(&mut g, 0, "Through the Forest Gate");
    let before = g.players[0].life;
    let mut n = 0;
    cast_with(&mut g, s, |g| {
        n += 1;
        assert_eq!(
            count(g, &t, Zone::Battlefield),
            0,
            "nothing moves until the choice is made"
        );
        match n {
            1 => Action::Pick(t[0]),
            2 => Action::Pick(t[3]),
            _ => Action::No,
        }
    });
    assert!([t[0], t[3]]
        .iter()
        .all(|&c| zone(&g, c) == Zone::Battlefield && g.obj(c).tapped));
    assert_eq!(zone(&g, t[2]), Zone::Library);
    assert_eq!(g.players[0].life, before + 8);
}

#[test]
fn ajani_makes_shoots_and_digs() {
    let mut g = game2();
    let a = walker(&mut g, 0, "Ajani, Outland Chaperone", 3);
    act(&mut g, Action::Loyalty(a, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Kithkin").len(), 1);

    let mut g = game2();
    let a = walker(&mut g, 0, "Ajani, Outland Chaperone", 3);
    let up = put(&mut g, 1, "Thragtusk");
    let tapped = put(&mut g, 1, "Thragtusk");
    g.objects[tapped.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(a, 1));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&up));
        pick(vec![obj(tapped)])(g)
    });
    assert_eq!((zone(&g, tapped), g.obj(a).loyalty), (Zone::Graveyard, 1));

    let mut g = game2();
    g.players[0].life = 5;
    let a = walker(&mut g, 0, "Ajani, Outland Chaperone", 9);
    let t = top(
        &mut g,
        0,
        &[
            "Bear Cub",
            "Forest",
            "Thragtusk",
            "Sol Ring",
            "Shock",
            "Swab Goblin",
        ],
    );
    act(&mut g, Action::Loyalty(a, 2));
    let mut seen = 0;
    run(&mut g, |g| {
        if seen == 0 {
            assert_eq!(
                sorted(&offered(g)),
                sorted(&[t[0], t[3]]),
                "five cards; no land, instant or MV 5"
            );
        }
        seen += 1;
        Action::Pick(offered(g)[0])
    });
    assert!(zone(&g, t[0]) == Zone::Battlefield && zone(&g, t[3]) == Zone::Battlefield);
    assert_eq!(count(&g, &t, Zone::Library), 4);
}

#[test]
fn gishath_digs_as_deep_as_the_damage() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Gishath, Sun's Avatar");
    let cards = [
        "Ranging Raptors",
        "Murder",
        "Bear Cub",
        "Regisaur Alpha",
        "Forest",
        "Shock",
        "Colossal Dreadmaw",
        "Gigantosaurus",
    ];
    let t = top(&mut g, 0, &cards);
    let theirs = top(&mut g, 2, &["Colossal Dreadmaw"]);
    let before = life(&g);
    let mut seen = 0;
    attack_with(&mut g, &[(s, 2)], |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        if seen == 0 {
            assert_eq!(
                sorted(&offered(g)),
                sorted(&[t[0], t[3], t[6]]),
                "the Dinosaurs of the top seven"
            );
        }
        seen += 1;
        names(&["Regisaur Alpha", "Colossal Dreadmaw"])(g)
    });
    assert_eq!(life(&g)[2], before[2] - 7);
    assert!(zone(&g, t[3]) == Zone::Battlefield && zone(&g, t[6]) == Zone::Battlefield);
    assert_eq!(bottom(&g, 0, 5), sorted(&[t[0], t[1], t[2], t[4], t[5]]));
    assert_eq!(g.players[0].library.last(), Some(&t[7]));
    assert_eq!(zone(&g, theirs[0]), Zone::Library, "your library, not theirs");
}

// ---- triggers about what entered or hit ----

#[test]
fn cream_of_the_crop_digs_by_the_creatures_power() {
    let mut g = game2();
    put(&mut g, 0, "Cream of the Crop");
    let t = top(&mut g, 0, &["Murder", "Shock", "Forest"]);
    let b = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, b, names(&["Shock"]));
    assert_eq!(g.players[0].library.last(), Some(&t[1]), "the chosen one on top");
    assert_eq!(g.players[0].library[0], t[0], "the other on the bottom");
    // "You may".
    let before = g.players[0].library.clone();
    let b = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, b, no_or_first);
    assert_eq!(g.players[0].library, before);
}

#[test]
fn cream_of_the_crop_uses_last_known_power() {
    // CR 608.2h: the creature died in response, so its power as it last existed.
    let mut g = game2();
    put(&mut g, 0, "Cream of the Crop");
    let t = top(&mut g, 0, &["Forest", "Murder", "Shock", "Island"]);
    let c = hand(&mut g, 0, "Tireless Tracker"); // 3/2
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    while g.items.is_empty() || g.obj(c).zone != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "the Cream trigger");
    act(&mut g, Action::Cast(bolt));
    let mut looked = 0;
    run(&mut g, |g| match asks(g) {
        Some(q) => {
            assert_eq!(q, W4cP4Ask::ToTop);
            looked = offered(g).len();
            Action::Pick(t[2])
        }
        None => match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(c)),
            _ => yes_or_first(g),
        },
    });
    assert_eq!((zone(&g, c), looked), (Zone::Graveyard, 3));
    assert_eq!(g.players[0].library.last(), Some(&t[2]));
}

#[test]
fn descendants_fury_trades_a_hitter_for_its_kin() {
    let mut g = multi(4);
    put(&mut g, 0, "Descendants' Fury");
    let elf = put(&mut g, 0, "Elvish Warrior");
    let bear = put(&mut g, 0, "Bear Cub");
    let home = put(&mut g, 0, "Bear Cub");
    let t = top(
        &mut g,
        0,
        &["Murder", "Swab Goblin", "Llanowar Elves", "Elvish Mystic"],
    );
    let before = life(&g);
    let mut picked = false;
    attack_with(&mut g, &[(elf, 2), (bear, 2)], |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        if matches!(g.decision, Some(Decision::SacrificeOneOf { .. })) {
            assert_eq!(sorted(&offered(g)), sorted(&[elf, bear]), "one of those that hit");
            assert!(!offered(g).contains(&home));
            picked = true;
            return Action::Pick(elf);
        }
        yes_or_first(g)
    });
    assert!(picked);
    assert_eq!(life(&g)[2], before[2] - 4);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(
        zone(&g, t[2]),
        Zone::Battlefield,
        "the first creature card that shares a type"
    );
    assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
    assert_eq!(zone(&g, t[3]), Zone::Library);
}

#[test]
fn descendants_fury_triggers_once_for_each_player_hit() {
    let mut g = multi(4);
    put(&mut g, 0, "Descendants' Fury");
    let a = put(&mut g, 0, "Elvish Warrior");
    let b = put(&mut g, 0, "Bear Cub");
    let mut asked = 0;
    attack_with(&mut g, &[(a, 1), (b, 2)], |g| {
        asked += usize::from(matches!(g.decision, Some(Decision::May)));
        no_or_first(g)
    });
    assert_eq!(asked, 2);
    assert!(
        zone(&g, a) == Zone::Battlefield && zone(&g, b) == Zone::Battlefield,
        "declined"
    );
}

#[test]
fn dovin_counts_each_hit_this_turn_only() {
    let mut g = multi(4);
    let d = walker(&mut g, 0, "Dovin, Grand Arbiter", 3);
    let a = put(&mut g, 0, "Elvish Warrior");
    let b = put(&mut g, 0, "Bear Cub");
    act(&mut g, Action::Loyalty(d, 0));
    settle(&mut g);
    assert_eq!(g.obj(d).loyalty, 4);
    attack_with(&mut g, &[(a, 2), (b, 2)], first);
    assert_eq!(g.obj(d).loyalty, 6, "once for each creature");
    // Next turn it's over.
    turn_of(&mut g, 7, 0);
    attack_with(&mut g, &[(a, 2)], first);
    assert_eq!(g.obj(d).loyalty, 6);
}

#[test]
fn dovin_that_left_and_came_back_gets_nothing() {
    // CR 400.7: it's a new object.
    let mut g = game2();
    let d = walker(&mut g, 0, "Dovin, Grand Arbiter", 3);
    let a = put(&mut g, 0, "Elvish Warrior");
    act(&mut g, Action::Loyalty(d, 0));
    settle(&mut g);
    g.objects[d.0 as usize].zcc += 1;
    attack_with(&mut g, &[(a, 1)], first);
    assert_eq!(g.obj(d).loyalty, 4);
}

#[test]
fn dovins_other_abilities() {
    let mut g = game2();
    let d = walker(&mut g, 0, "Dovin, Grand Arbiter", 3);
    let before = g.players[0].life;
    act(&mut g, Action::Loyalty(d, 1));
    settle(&mut g);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!((t.len(), g.players[0].life), (1, before + 1));
    assert!(g.types_of(t[0]).artifact && g.keywords(t[0]).has(Keywords::FLYING));

    let mut g = game2();
    let d = walker(&mut g, 0, "Dovin, Grand Arbiter", 8);
    let t = top(&mut g, 0, &["Murder", "Shock", "Bear Cub", "Forest", "Island"]);
    act(&mut g, Action::Loyalty(d, 2));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        assert!(!g.legal_actions().contains(&Action::No));
        let want = [t[1], t[4], t[2]];
        Action::Pick(want[asked - 1])
    });
    assert_eq!((asked, count(&g, &t, Zone::Hand)), (3, 3));
}

// ---- Auras ----

#[test]
fn songbirds_blessing_puts_an_aura_on_what_you_choose() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 1, "Thragtusk");
    let s = hand(&mut g, 0, "Songbirds' Blessing");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    let t = top(&mut g, 0, &["Murder", "Pacifism", "Rancor"]);
    attack_with(&mut g, &[(bear, 1)], |g| match g.decision {
        Some(Decision::AuraEntersAttachedTo { .. }) => {
            assert!(offered(g).contains(&bear));
            Action::Pick(theirs)
        }
        _ => {
            assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefieldElseHand));
            Action::Pick(t[1])
        }
    });
    assert_eq!(zone(&g, t[1]), Zone::Battlefield);
    assert_eq!(g.obj(t[1]).attached_to.map(|a| a.0), Some(theirs));
    assert_eq!(g.players[0].library[0], t[0]);
    assert_eq!(zone(&g, t[2]), Zone::Library);
    // Declined: into the hand.
    turn_of(&mut g, 5, 0);
    let t = top(&mut g, 0, &["Shock", "Rancor"]);
    attack_with(&mut g, &[(bear, 1)], no_or_first);
    assert_eq!((zone(&g, t[0]), zone(&g, t[1])), (Zone::Library, Zone::Hand));
}

#[test]
fn songbirds_blessing_asks_which_player_a_curse_enchants() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Bear Cub");
    let s = hand(&mut g, 0, "Songbirds' Blessing");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    let t = top(&mut g, 0, &["Murder", "Curse of Opulence"]);
    attack_with(&mut g, &[(bear, 2)], |g| {
        let l = g.legal_actions();
        [Action::Pick(t[1]), Action::ChoosePlayer(2)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, t[1]), Zone::Battlefield);
    assert_eq!(g.obj(t[1]).enchanted_player, Some(2));
    assert_eq!(g.players[0].library[0], t[0]);
}

// ---- planeswalkers ----

#[test]
fn nissa_enters_with_x_loyalty() {
    for (x, season, want) in [(3, false, 3), (3, true, 6)] {
        let mut g = game2();
        if season {
            put(&mut g, 0, "Doubling Season");
        }
        let n = hand(&mut g, 0, "Nissa, Steward of Elements");
        act(&mut g, Action::CastX(n, x));
        settle(&mut g);
        assert_eq!((zone(&g, n), g.obj(n).loyalty), (Zone::Battlefield, want));
    }
    // X = 0: no loyalty, so it dies (CR 704.5i).
    let mut g = game2();
    let n = hand(&mut g, 0, "Nissa, Steward of Elements");
    act(&mut g, Action::CastX(n, 0));
    settle(&mut g);
    assert_eq!(zone(&g, n), Zone::Graveyard);
}

#[test]
fn nissas_zero_is_bounded_by_her_loyalty() {
    for (card, offers) in [
        ("Bear Cub", true),
        ("Thragtusk", false),
        ("Forest", true),
        ("Sol Ring", false),
    ] {
        let mut g = game2();
        let n = walker(&mut g, 0, "Nissa, Steward of Elements", 3);
        let t = top(&mut g, 0, &[card]);
        act(&mut g, Action::Loyalty(n, 1));
        run(&mut g, |g| {
            assert_eq!(offered(g).len(), usize::from(offers), "{card}");
            g.legal_actions()[0]
        });
        assert_eq!(zone(&g, t[0]) == Zone::Battlefield, offers, "{card}");
        if !offers {
            assert_eq!(g.players[0].library.last(), Some(&t[0]));
        }
        assert!(!g.obj(t[0]).tapped);
    }
}

#[test]
fn nissa_scries_and_wakes_lands() {
    let mut g = game2();
    let n = walker(&mut g, 0, "Nissa, Steward of Elements", 6);
    let lands: Vec<ObjId> = named(&g, 0, "Forest")[..2].to_vec();
    for &l in &lands {
        g.objects[l.0 as usize].tapped = true;
    }
    act(&mut g, Action::Loyalty(n, 2));
    let mut k = 0;
    run(&mut g, |_| {
        k += 1;
        Action::Target(obj(lands[k - 1]))
    });
    for &l in &lands {
        assert!(!g.obj(l).tapped && g.types_of(l).creature && g.types_of(l).land);
        assert_eq!((g.power(l), g.toughness(l)), (5, 5));
        assert!(g.keywords(l).has(Keywords::FLYING) && g.keywords(l).has(Keywords::HASTE));
        assert!(g.has_subtype(l, "Elemental"));
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(lands[0]).creature);

    let mut g = game2();
    let n = walker(&mut g, 0, "Nissa, Steward of Elements", 3);
    act(&mut g, Action::Loyalty(n, 0));
    let mut asked = false;
    run(&mut g, |g| {
        asked = true;
        first(g)
    });
    assert!(asked && g.obj(n).loyalty == 5);
}

#[test]
fn dihada_guards_a_legend_until_your_next_turn() {
    let mut g = multi(4);
    let d = walker(&mut g, 0, "Dihada, Binder of Wills", 5);
    let bear = put(&mut g, 2, "Bear Cub");
    let k = put(&mut g, 2, "Krenko, Mob Boss");
    let has = |g: &Game| {
        [Keywords::VIGILANCE, Keywords::LIFELINK, Keywords::INDESTRUCTIBLE]
            .iter()
            .all(|&w| g.keywords(k).has(w))
    };
    act(&mut g, Action::Loyalty(d, 0));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&bear));
        pick(vec![obj(k)])(g)
    });
    assert!(has(&g));
    for (turn, seat) in [(4, 1), (5, 2), (6, 3)] {
        turn_of(&mut g, turn, seat);
        assert!(has(&g), "still there on seat {seat}'s turn");
    }
    turn_of(&mut g, 7, 0);
    assert!(!g.keywords(k).has(Keywords::INDESTRUCTIBLE) && !g.keywords(k).has(Keywords::LIFELINK));
}

#[test]
fn dihada_takes_legends_and_makes_treasures() {
    let mut g = game2();
    let d = walker(&mut g, 0, "Dihada, Binder of Wills", 5);
    let t = top(
        &mut g,
        0,
        &[
            "Krenko, Mob Boss",
            "Murder",
            "Hearthhull, the Worldseed",
            "Forest",
            "Shock",
        ],
    );
    act(&mut g, Action::Loyalty(d, 1));
    run(&mut g, |g| match offered(g).len() {
        2 => Action::Pick(t[0]),
        _ => Action::No, // the other legendary card goes to the graveyard
    });
    assert_eq!(zone(&g, t[0]), Zone::Hand);
    assert_eq!(count(&g, &t, Zone::Graveyard), 3);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
    assert_eq!(zone(&g, t[4]), Zone::Library);
}

#[test]
fn dihada_takes_everything_for_a_turn() {
    let mut g = multi(4);
    let d = walker(&mut g, 0, "Dihada, Binder of Wills", 11);
    let theirs = put(&mut g, 2, "Bear Cub");
    let ring = put(&mut g, 3, "Sol Ring");
    let mine = put(&mut g, 0, "Elvish Warrior");
    for c in [theirs, ring, mine] {
        g.objects[c.0 as usize].tapped = true;
    }
    let land = named(&g, 2, "Forest")[0];
    act(&mut g, Action::Loyalty(d, 2));
    settle(&mut g);
    for c in [theirs, ring, mine] {
        assert_eq!(g.obj(c).controller, 0);
        assert!(!g.obj(c).tapped && g.keywords(c).has(Keywords::HASTE));
    }
    assert_eq!(g.obj(land).controller, 2);
    attack_with(&mut g, &[(theirs, 1)], first);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (
            g.obj(theirs).controller,
            g.obj(ring).controller,
            g.obj(mine).controller
        ),
        (2, 3, 0)
    );
}

// ---- the Sidequest ----

#[test]
fn sidequest_catches_a_card_then_becomes_a_land() {
    let name = "Sidequest: Catch a Fish // Cooking Campsite";
    let mut g = game2();
    let s = put(&mut g, 0, name);
    let t = top(&mut g, 0, &["Murder"]);
    // Nothing to take: it stays an enchantment. (The Murder is then drawn.)
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(s).enchantment && zone(&g, t[0]) == Zone::Hand);
    assert!(tokens(&g, 0, "Food").is_empty());
    let t = top(&mut g, 0, &["Bear Cub"]);
    turn_of(&mut g, 7, 0); // `advance` takes the first answer: the card
    assert_eq!(zone(&g, t[0]), Zone::Hand);
    assert!(g.types_of(s).land && !g.types_of(s).enchantment);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    // The land: {3}, {T}, sacrifice an artifact.
    let a = put(&mut g, 0, "Bear Cub");
    let b = put(&mut g, 1, "Bear Cub");
    let food = tokens(&g, 0, "Food")[0];
    activate(&mut g, s, 0);
    settle(&mut g);
    assert!(g.obj(s).tapped && zone(&g, food) != Zone::Battlefield);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 0));
}

// ---- cards at this lane's hook points that aren't this lane's ----

#[test]
fn other_cards_play_the_same_with_the_hooks_on() {
    // The same turn with and without one of this lane's cards in the game (in an opponent's library,
    // where nothing reads it): a planeswalker and an entering creature, combat damage to a player,
    // the end step.
    let play = |with: bool| {
        let mut g = game2();
        g.players[1].library.truncate(40);
        if with {
            let c = g.add_card(1, cid("Cream of the Crop"), Zone::Exile);
            assert_eq!(zone(&g, c), Zone::Exile);
        }
        put(&mut g, 0, "Impact Tremors");
        put(&mut g, 0, "Soul Warden");
        let a = put(&mut g, 0, "Elvish Warrior");
        let w = hand(&mut g, 0, "Garruk Wildspeaker");
        cast_with(&mut g, w, first);
        let c = hand(&mut g, 0, "Mulldrifter");
        cast_with(&mut g, c, first);
        attack_with(&mut g, &[(a, 1)], first);
        let mid = (life(&g), g.obj(w).loyalty, g.players[0].hand.len());
        turn_of(&mut g, 4, 1);
        (mid, life(&g), g.battlefield.len(), g.turn)
    };
    assert_eq!(play(false), play(true));
}

// ---- who sees the cards ----

/// For each time `run` asks this lane's question: whether the cards are everyone's to see.
fn public_at_each_question(g: &mut Game, cast: Action) -> Vec<bool> {
    act(g, cast);
    assert!(!g.w4p4_cards_public(), "nothing is looked at yet");
    let mut seen = Vec::new();
    run(g, |g| {
        if asks(g).is_some() {
            assert_eq!(g.pending, Pending::Decide(0), "only the player looking chooses");
            seen.push(g.w4p4_cards_public());
        } else {
            assert!(!g.w4p4_cards_public(), "{:?}", g.decision);
        }
        first(g)
    });
    assert!(!g.w4p4_cards_public(), "the choice is over");
    seen
}

/// CR 701.20a: "To reveal a card, show that card to all players for a brief time." 701.20e: looking at
/// a card shows it only to the player who looks.
#[test]
fn revealed_and_milled_cards_are_public_and_looked_at_cards_are_not() {
    for n in [2, 4] {
        // Revealed: a land and a creature, one question each.
        let mut g = multi(n);
        top(&mut g, 0, &["Bear Cub", "Forest", "Island"]);
        let s = hand(&mut g, 0, "Green Sun's Twilight");
        assert_eq!(public_at_each_question(&mut g, Action::CastX(s, 2)), [true, true]);

        // Milled: they are in the graveyard.
        let mut g = multi(n);
        top(&mut g, 0, &["Bear Cub", "Forest", "Island", "Shock"]);
        let c = hand(&mut g, 0, "Town Greeter");
        assert_eq!(public_at_each_question(&mut g, Action::Cast(c)), [true]);

        // Looked at, with something to take and with nothing to take.
        let mut g = multi(n);
        top(&mut g, 0, &["Bear Cub", "Shock", "Murder", "Murder", "Shock"]);
        let c = hand(&mut g, 0, "Pulsar Squadron Ace");
        assert_eq!(public_at_each_question(&mut g, Action::Cast(c)), [false]);
        let s = hand(&mut g, 0, "Seismic Sense");
        top(&mut g, 0, &["Bear Cub", "Shock", "Murder"]);
        assert_eq!(public_at_each_question(&mut g, Action::Cast(s)), [false]);
    }
}

/// Another lane's `LookPick` after one of this lane's reveals: this lane says nothing about it.
#[test]
fn another_cards_look_isnt_made_public() {
    for n in [2, 4] {
        let mut g = multi(n);
        top(&mut g, 0, &["Bear Cub", "Forest"]);
        let s = hand(&mut g, 0, "Green Sun's Twilight");
        assert_eq!(public_at_each_question(&mut g, Action::CastX(s, 1)), [true, true]);
        top(&mut g, 0, &["Bear Cub", "Forest", "Island", "Swamp"]);
        let t = hand(&mut g, 0, "Midnight Tilling");
        let mut looks = 0;
        cast_with(&mut g, t, |g| {
            if matches!(g.decision, Some(Decision::LookPick { .. })) {
                looks += 1;
                assert_eq!(asks(g), None);
                assert!(!g.w4p4_cards_public());
            }
            first(g)
        });
        assert_eq!(looks, 1);
    }
}
