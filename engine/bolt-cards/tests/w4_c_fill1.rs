//! Push 4 core, lane fill1: six cards that held up precon decks. Scripts in src/scripts/w4_c_fill1.rs,
//! engine in bolt-core/src/game/w4c_fill1.rs. Helpers copied from tests/w4_c_set3.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![Target::Object(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

fn to_step(g: &mut Game, turn: u32, step: Step) {
    let mut guard = 0;
    while (g.turn, g.step) != (turn, step)
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 3000 && g.turn <= turn, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

fn aim(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn choose(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

const RED: [bool; 5] = [false, false, false, true, false];

fn size(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn on(x: ObjId) -> Target {
    Target::Object(x)
}

fn lands(g: &Game, p: usize) -> (usize, usize) {
    let all: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    (all.len(), all.iter().filter(|&&x| g.obj(x).tapped).count())
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// `p` casts `name` with an empty stack, in someone's turn.
fn cast(g: &mut Game, p: usize, name: &str, targets: Vec<Target>) -> ObjId {
    pass_to(g, p);
    let card = hand(g, p, name);
    cast_with(g, card, choose(targets));
    card
}

/// The ability the Aura `aura` on `host` gives it.
fn granted(g: &Game, aura: ObjId, host: ObjId) -> Option<Action> {
    let mine = |a: &Action| matches!(a, Action::Activate(x, _) if *x == aura || *x == host);
    g.legal_actions().into_iter().find(mine)
}

#[test]
fn every_lane_fill1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FILL1_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_FILL1_SCRIPTED.len(), 6);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&id), "the top card");
    id
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn face_downs(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.obj(x).face_down).collect()
}

/// Every player's untouched marks: life and hand size.
fn marks(g: &Game) -> Vec<(i32, usize)> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| (p.life, p.hand.len()))
        .collect()
}

// ---- The Warring Triad ----

/// "As long as there are fewer than eight cards in your graveyard, The Warring Triad isn't a creature."
#[test]
fn the_warring_triad_wakes_at_eight_cards() {
    let mut g = multi(4);
    let triad = put(&mut g, 0, "The Warring Triad");
    for _ in 0..8 {
        graveyard(&mut g, 2, "Plains"); // someone else's
    }
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    assert!(!g.types_of(triad).creature && g.types_of(triad).artifact);
    graveyard(&mut g, 0, "Plains");
    assert!(g.types_of(triad).creature && g.types_of(triad).artifact);
    assert_eq!(size(&g, triad), (5, 5));
    for k in [Keywords::FLYING, Keywords::TRAMPLE, Keywords::HASTE] {
        assert!(has(&g, triad, k));
    }
    let gone = g.players[0].graveyard[0];
    g.players[0].graveyard.retain(|&c| c != gone);
    assert!(!g.types_of(triad).creature, "seven again");
}

/// "{T}, Mill a card: Target player adds one mana of any color": the target player says which. It has a
/// target, so it's no mana ability (CR 605.1a) and uses the stack.
#[test]
fn the_warring_triad_gives_the_target_player_a_mana_they_choose() {
    for n in [2, 4] {
        for q in [0, aim(n)] {
            let mut g = multi(n);
            let triad = put(&mut g, 0, "The Warring Triad");
            let top = library(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::Activate(triad, 0));
            let offered = g.legal_actions();
            for p in 0..n {
                assert!(offered.contains(&Action::Target(Target::Player(p))), "seat {p}");
            }
            act(&mut g, Action::Target(Target::Player(q)));
            assert_eq!(g.obj(top).zone, Zone::Graveyard, "milled as a cost");
            assert!(g.obj(triad).tapped && g.items.len() == 1);
            while matches!(g.pending, Pending::Priority(_)) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.pending, Pending::Decide(q), "the player who gets it chooses");
            let colors: Vec<Action> = (0..5).map(Action::Mode).collect();
            assert_eq!(g.legal_actions(), colors);
            act(&mut g, Action::Mode(3));
            let pools: Vec<usize> = (0..n).map(|p| g.players[p].pool.len()).collect();
            let want: Vec<usize> = (0..n).map(|p| usize::from(p == q)).collect();
            assert_eq!(pools, want);
            let red = ManaSource::of(&[bolt_core::Color::ALL[3]]);
            assert_eq!(g.players[q].pool[0], red);
        }
    }
}

/// CR 701.17b: a player can't pay a cost of milling more cards than their library has.
#[test]
fn the_warring_triad_needs_a_card_to_mill() {
    let mut g = game2();
    let triad = put(&mut g, 0, "The Warring Triad");
    assert!(g.legal_actions().contains(&Action::Activate(triad, 0)));
    g.players[0].library.clear();
    assert!(!g.legal_actions().contains(&Action::Activate(triad, 0)));
}

// ---- Jeskai Infiltrator ----

/// "This creature can't be blocked as long as you control no other creatures."
#[test]
fn jeskai_infiltrator_cant_be_blocked_alone() {
    let mut g = multi(4);
    let monk = put(&mut g, 0, "Jeskai Infiltrator");
    put(&mut g, 2, "Grizzly Bears");
    assert!(has(&g, monk, Keywords::UNBLOCKABLE));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!has(&g, monk, Keywords::UNBLOCKABLE));
    g.objects[bear.0 as usize].controller = 2;
    assert!(has(&g, monk, Keywords::UNBLOCKABLE));
}

/// "Exile it and the top card of your library in a face-down pile, shuffle that pile, then manifest
/// those cards."
#[test]
fn jeskai_infiltrator_hides_in_the_pile() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let monk = put(&mut g, 0, "Jeskai Infiltrator");
        let top = library(&mut g, 0, "Serra Angel");
        let theirs = library(&mut g, q, "Serra Angel");
        let before = g.obj(monk).zcc;
        let lost = change(&mut g, |g| fight(g, q, &[monk], &[], first));
        let want: Vec<i32> = (0..n).map(|p| if p == q { -2 } else { 0 }).collect();
        assert_eq!(lost, want);
        let mut down = face_downs(&g, 0);
        down.sort();
        let mut pile = vec![monk, top];
        pile.sort();
        assert_eq!(down, pile);
        assert!(g.obj(monk).zcc > before, "a new object (CR 400.7)");
        assert_eq!(g.obj(theirs).zone, Zone::Library);
        for c in pile {
            assert_eq!(size(&g, c), (2, 2));
            assert!(g.types_of(c).creature && !has(&g, c, Keywords::UNBLOCKABLE));
            assert!(!has(&g, c, Keywords::FLYING));
            assert!(!g.obj(c).tapped && g.obj(c).controller == 0);
        }
        assert!((1..n).all(|p| face_downs(&g, p).is_empty()));
        assert_eq!(g.hidden_face_down(q).len(), 2, "an opponent knows neither");
    }
}

/// If it's gone by then, only the library's top card is in the pile.
#[test]
fn jeskai_infiltrator_gone_still_manifests_the_top_card() {
    let mut g = multi(4);
    let monk = put(&mut g, 0, "Jeskai Infiltrator");
    let top = library(&mut g, 0, "Serra Angel");
    declare(&mut g, 2, &[monk]);
    advance(&mut g, |g| !g.items.is_empty());
    let shock = hand(&mut g, 0, "Lightning Bolt");
    pass_to(&mut g, 0);
    cast_with(&mut g, shock, pick(vec![on(monk)]));
    assert_eq!(g.obj(monk).zone, Zone::Graveyard);
    assert_eq!(face_downs(&g, 0), vec![top]);
}

/// Seat 0's Jeskai Infiltrator, owned by `owner`, hits seat `q` with Serra Angel on top of seat 0's
/// library; the other random numbers of the game come from `seed`. (The Infiltrator, the Angel.)
fn hide(n: usize, owner: usize, seed: u64) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let monk = stolen(&mut g, owner, 0, "Jeskai Infiltrator");
    g.determinize(0, seed);
    let top = library(&mut g, 0, "Serra Angel");
    fight(&mut g, aim(n), &[monk], &[], first);
    assert!(g.obj(monk).face_down && g.obj(top).face_down);
    (g, monk, top)
}

/// The attacker's id is known, and ids are shown for face-down permanents too: after the shuffle it may
/// be either card (CR 701.24a).
#[test]
fn jeskai_infiltrators_id_doesnt_give_it_away() {
    let (monk_card, angel_card) = (cid("Jeskai Infiltrator"), cid("Serra Angel"));
    for n in [2, 4] {
        let mut stayed = [false; 2];
        for seed in 1..=16 {
            let (g, monk, top) = hide(n, 0, seed);
            let cards = (g.obj(monk).def, g.obj(top).def);
            assert!([(monk_card, angel_card), (angel_card, monk_card)].contains(&cards));
            stayed[usize::from(cards.0 == monk_card)] = true;
        }
        assert_eq!(stayed, [true; 2], "{n} seats: it's one or the other");
    }
}

/// A card someone else owns can be told apart from yours (it goes to its owner's zones), so those two
/// keep their ids.
#[test]
fn a_stolen_jeskai_infiltrator_keeps_its_id() {
    for n in [2, 4] {
        for seed in 1..=8 {
            let (g, monk, top) = hide(n, n - 1, seed);
            assert_eq!(g.obj(monk).def, cid("Jeskai Infiltrator"));
            assert_eq!(g.obj(top).def, cid("Serra Angel"));
            assert_eq!((g.obj(monk).owner, g.obj(top).owner), (n - 1, 0));
            for c in [monk, top] {
                assert_eq!((g.obj(c).zone, g.obj(c).controller), (Zone::Battlefield, 0));
            }
        }
    }
}

/// A token is no card, so it can't be manifested (CR 701.40a manifests cards): only the library's top
/// card is.
#[test]
fn a_token_jeskai_infiltrator_manifests_only_the_top_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let monk = put(&mut g, 0, "Jeskai Infiltrator");
        cast(&mut g, 0, "Cackling Counterpart", vec![on(monk)]);
        let copies = tokens(&g, 0, "Jeskai Infiltrator");
        assert_eq!(copies.len(), 1);
        g.objects[copies[0].0 as usize].since_turn = 0;
        let top = library(&mut g, 0, "Serra Angel");
        fight(&mut g, aim(n), &copies, &[], first);
        assert_eq!(face_downs(&g, 0), vec![top], "{n} seats");
        assert_eq!(g.obj(top).def, cid("Serra Angel"));
        assert!(!alive(&g, copies[0]), "exiled");
        assert!(alive(&g, monk) && !g.obj(monk).face_down, "it dealt no damage");
    }
}

/// Its trigger copied with Strionic Resonator: the copy resolves first and hides it. The trigger still on
/// the stack keeps its ability (CR 113.7a), whichever card is behind its source's id by then.
#[test]
fn jeskai_infiltrators_second_trigger_still_works() {
    let mut moved = false;
    for seed in 1..=8 {
        let mut g = multi(4);
        let monk = put(&mut g, 0, "Jeskai Infiltrator");
        let resonator = put(&mut g, 0, "Strionic Resonator");
        g.determinize(0, seed);
        let next = library(&mut g, 0, "Shivan Dragon");
        let top = library(&mut g, 0, "Serra Angel");
        declare(&mut g, 2, &[monk]);
        advance(&mut g, |g| !g.items.is_empty());
        pass_to(&mut g, 0);
        act(&mut g, Action::Activate(resonator, 0));
        settle(&mut g);
        let mut down = face_downs(&g, 0);
        down.sort();
        let mut want = vec![monk, next, top];
        want.sort();
        assert_eq!(down, want, "seed {seed}");
        assert_eq!(g.obj(next).def, cid("Shivan Dragon"), "alone in the second pile");
        moved |= g.obj(monk).def != cid("Jeskai Infiltrator");
    }
    assert!(moved, "it never changed places");
}

// ---- Demonic Covenant ----

/// "Whenever one or more Demons you control attack a player, you draw a card and lose 1 life", once for
/// each player attacked.
#[test]
fn demonic_covenant_pays_for_each_player_the_demons_attack() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        put(&mut g, 0, "Demonic Covenant");
        let one = put(&mut g, 0, "Bloodcrusher of Khorne");
        let two = put(&mut g, 0, "Griselbrand");
        let before = marks(&g);
        declare(&mut g, q, &[one, two]);
        settle(&mut g);
        let after = marks(&g);
        assert_eq!(after[0], (before[0].0 - 1, before[0].1 + 1), "{n} seats");
        assert_eq!(after[1..], before[1..], "nobody else draws or loses life");
    }
    let mut g = multi(4);
    put(&mut g, 0, "Demonic Covenant");
    let one = put(&mut g, 0, "Bloodcrusher of Khorne");
    let two = put(&mut g, 0, "Griselbrand");
    let before = marks(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(one, 1));
    act(&mut g, Action::AttackPlayer(two, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(marks(&g)[0], (before[0].0 - 2, before[0].1 + 2));
}

#[test]
fn demonic_covenant_ignores_other_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Demonic Covenant");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let before = marks(&g);
    declare(&mut g, 1, &[bear]);
    settle(&mut g);
    assert_eq!(marks(&g), before);
}

/// "Attack a player": a Demon attacking a planeswalker doesn't count (CR 508.3a).
#[test]
fn demonic_covenant_ignores_attacks_on_planeswalkers() {
    for n in [2, 4] {
        let q = aim(n);
        for other_attacks_the_player in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Demonic Covenant");
            let one = put(&mut g, 0, "Bloodcrusher of Khorne");
            let two = put(&mut g, 0, "Griselbrand");
            let jace = walker(&mut g, q, "Jace Beleren", 3);
            let before = marks(&g);
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
            act(&mut g, Action::AttackPlaneswalker(one, jace));
            if other_attacks_the_player {
                let at = if n > 2 {
                    Action::AttackPlayer(two, q)
                } else {
                    Action::Attack(two)
                };
                act(&mut g, at);
            }
            act(&mut g, Action::FinishAttacks);
            settle(&mut g);
            let k = usize::from(other_attacks_the_player);
            assert_eq!(marks(&g)[0], (before[0].0 - k as i32, before[0].1 + k));
            assert_eq!(marks(&g)[1..], before[1..]);
        }
    }
}

/// Seat 0's end step with these two cards milled: whether the enchantment is still there.
fn covenant_end(n: usize, cards: [&str; 2]) -> bool {
    let mut g = multi(n);
    let covenant = put(&mut g, 0, "Demonic Covenant");
    let milled = cards.map(|c| library(&mut g, 0, c));
    to_step(&mut g, 3, Step::End);
    let demons = tokens(&g, 0, "Demon");
    assert_eq!(demons.len(), 1);
    assert_eq!(size(&g, demons[0]), (5, 5));
    assert!(has(&g, demons[0], Keywords::FLYING));
    assert!(milled.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert!((1..n).all(|p| g.players[p].graveyard.is_empty() && tokens(&g, p, "Demon").is_empty()));
    let stays = alive(&g, covenant);
    assert!(stays || g.obj(covenant).zone == Zone::Graveyard);
    stays
}

/// "If two cards that share all their card types were milled this way, sacrifice this enchantment."
#[test]
fn demonic_covenant_goes_when_the_milled_cards_share_all_card_types() {
    for n in [2, 4] {
        assert!(covenant_end(n, ["Plains", "Grizzly Bears"]));
        assert!(!covenant_end(n, ["Serra Angel", "Grizzly Bears"]));
    }
    assert!(
        !covenant_end(2, ["Plains", "Strip Mine"]),
        "supertypes don't matter"
    );
    assert!(
        covenant_end(2, ["Wurmcoil Engine", "Grizzly Bears"]),
        "an artifact too"
    );
    assert!(covenant_end(2, ["Wurmcoil Engine", "Sol Ring"]), "a creature too");
    assert!(
        covenant_end(2, ["Demonic Covenant", "Phyrexian Arena"]),
        "kindred is a card type"
    );
    assert!(!covenant_end(2, ["Demonic Covenant", "Demonic Covenant"]));
}

#[test]
fn demonic_covenant_waits_for_your_own_end_step() {
    let mut g = multi(4);
    let covenant = put(&mut g, 2, "Demonic Covenant");
    to_step(&mut g, 3, Step::End);
    assert!(tokens(&g, 2, "Demon").is_empty() && alive(&g, covenant));
}

// ---- Convert to Slime ----

fn four_types(g: &mut Game) {
    for c in ["Opt", "Strip Mine", "Sol Ring", "Grizzly Bears"] {
        graveyard(g, 0, c);
    }
}

fn oozes(g: &Game) -> Vec<(i32, i32)> {
    tokens(g, 0, "Ooze").into_iter().map(|t| size(g, t)).collect()
}

/// "Destroy up to one target artifact, up to one target creature, and up to one target enchantment",
/// and the Ooze's X is their total mana value.
#[test]
fn convert_to_slime_melts_all_three_into_an_ooze() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let ring = put(&mut g, q, "Sol Ring");
        let angel = put(&mut g, q, "Serra Angel");
        let arena = put(&mut g, n - 1, "Phyrexian Arena");
        let bear = put(&mut g, q, "Grizzly Bears");
        four_types(&mut g);
        let c = hand(&mut g, 0, "Convert to Slime");
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g), vec![ring]);
        act(&mut g, Action::Target(on(ring)));
        assert_eq!(object_targets(&g), vec![angel, bear]);
        act(&mut g, Action::Target(on(angel)));
        assert_eq!(object_targets(&g), vec![arena]);
        act(&mut g, Action::Target(on(arena)));
        settle(&mut g);
        for x in [ring, angel, arena] {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        assert!(alive(&g, bear));
        assert_eq!(oozes(&g), vec![(9, 9)]);
        assert!((1..n).all(|p| tokens(&g, p, "Ooze").is_empty()));
    }
}

/// The Ooze has its size as it enters (CR 111.3), so what looks at its power then sees X.
#[test]
fn convert_to_slimes_ooze_enters_with_its_size() {
    for n in [2, 4] {
        // (your enchantment or creature that watches, all three destroyed, cards drawn)
        for (name, all, draws) in [
            ("Garruk's Uprising", true, 1),
            ("Garruk's Uprising", false, 0),
            ("Welcoming Vampire", true, 0),
            ("Welcoming Vampire", false, 1),
        ] {
            let q = aim(n);
            let mut g = multi(n);
            put(&mut g, 0, name);
            let ring = put(&mut g, q, "Sol Ring");
            let angel = put(&mut g, q, "Serra Angel");
            let arena = put(&mut g, q, "Phyrexian Arena");
            four_types(&mut g);
            let c = hand(&mut g, 0, "Convert to Slime");
            let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            act(&mut g, Action::Cast(c));
            act(&mut g, Action::Target(on(ring)));
            for x in [angel, arena] {
                act(&mut g, if all { Action::Target(on(x)) } else { Action::No });
            }
            settle(&mut g);
            let x = if all { 9 } else { 1 };
            assert_eq!(oozes(&g), vec![(x, x)]);
            for p in 0..n {
                let want = if p == 0 { before[0] - 1 + draws } else { before[p] };
                assert_eq!(g.players[p].hand.len(), want, "{name}, {x}/{x}, seat {p} of {n}");
            }
        }
    }
}

/// Without delirium there's no Ooze, and each of the three may be left out.
#[test]
fn convert_to_slime_without_delirium_or_with_fewer_targets() {
    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let angel = put(&mut g, 2, "Serra Angel");
    let arena = put(&mut g, 2, "Phyrexian Arena");
    let c = hand(&mut g, 0, "Convert to Slime");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    assert_eq!(object_targets(&g), vec![angel], "on to the creature");
    act(&mut g, Action::Target(on(angel)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(alive(&g, ring) && alive(&g, arena) && !alive(&g, angel));
    assert!(
        oozes(&g).is_empty(),
        "their graveyard doesn't count, and yours has no four types"
    );

    untap(&mut g, 0);
    four_types(&mut g);
    let c = hand(&mut g, 0, "Convert to Slime");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    assert_eq!(g.legal_actions(), vec![Action::No], "no creature left");
    act(&mut g, Action::No);
    assert_eq!(object_targets(&g), vec![arena], "on to the enchantment");
    act(&mut g, Action::Target(on(arena)));
    settle(&mut g);
    assert!(alive(&g, ring) && !alive(&g, arena));
    assert_eq!(oozes(&g), vec![(3, 3)]);
}

/// Delirium is looked at after the destruction: your own permanents count.
#[test]
fn convert_to_slime_counts_the_graveyard_afterwards() {
    let mut g = game2();
    let mine = [
        put(&mut g, 0, "Sol Ring"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Phyrexian Arena"),
    ];
    graveyard(&mut g, 0, "Opt");
    cast(&mut g, 0, "Convert to Slime", mine.map(on).to_vec());
    assert_eq!(oozes(&g), vec![(6, 6)]);
}

/// Only what was destroyed counts, and a permanent that's two of the targets once (CR 115.3 lets
/// different words name the same object).
#[test]
fn convert_to_slime_counts_what_was_destroyed_once() {
    let mut g = game2();
    four_types(&mut g);
    let citadel = put(&mut g, 1, "Darksteel Citadel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Convert to Slime", vec![on(citadel), on(bear)]);
    assert!(alive(&g, citadel) && !alive(&g, bear));
    assert_eq!(oozes(&g), vec![(2, 2)]);

    let mut g = game2();
    four_types(&mut g);
    let wurm = put(&mut g, 1, "Wurmcoil Engine");
    let c = hand(&mut g, 0, "Convert to Slime");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(wurm)));
    act(&mut g, Action::Target(on(wurm)));
    settle(&mut g);
    assert!(!alive(&g, wurm));
    assert_eq!(oozes(&g), vec![(6, 6)]);
}

/// Kindred is a card type (CR 205.2a), so an instant, a land and a Kindred Enchantment are four.
#[test]
fn convert_to_slime_counts_kindred() {
    for n in [2, 4] {
        for (third, made) in [("Demonic Covenant", vec![(5, 5)]), ("Phyrexian Arena", vec![])] {
            let mut g = multi(n);
            for c in ["Opt", "Strip Mine", third] {
                graveyard(&mut g, 0, c);
            }
            let angel = put(&mut g, aim(n), "Serra Angel");
            cast(&mut g, 0, "Convert to Slime", vec![on(angel)]);
            assert!(!alive(&g, angel));
            assert_eq!(oozes(&g), made, "{third} at {n} seats");
        }
    }
}

/// Your own Treasure destroyed this way is in your graveyard as delirium is checked, but a token is no
/// card (CR 111.6). A Sol Ring is.
#[test]
fn convert_to_slime_doesnt_count_a_destroyed_token() {
    for n in [2, 4] {
        for token in [true, false] {
            let mut g = multi(n);
            for c in ["Opt", "Strip Mine", "Grizzly Bears"] {
                graveyard(&mut g, 0, c);
            }
            let artifact = if token {
                let is = |c: &bolt_core::CardDef| c.token && c.name == "Treasure";
                let treasure = g.defs.iter().position(is).expect("a Treasure token");
                g.add_card(0, treasure, Zone::Battlefield)
            } else {
                put(&mut g, 0, "Sol Ring")
            };
            assert_eq!(g.is_token(artifact), token);
            let angel = put(&mut g, aim(n), "Serra Angel");
            cast(&mut g, 0, "Convert to Slime", vec![on(artifact), on(angel)]);
            assert!(!alive(&g, artifact) && !alive(&g, angel));
            let made = if token { vec![] } else { vec![(6, 6)] };
            assert_eq!(oozes(&g), made, "{n} seats, token: {token}");
        }
    }
}

// ---- Akoum Hellkite ----

/// Seat 0 plays `land` with Akoum Hellkite out: the trigger is on the stack, aimed at seat `q`.
fn landfall(g: &mut Game, land: ObjId, q: usize) {
    act(g, Action::PlayLand(land));
    while !matches!(g.pending, Pending::Priority(_)) {
        let l = g.legal_actions();
        let at = Action::Target(Target::Player(q));
        act(g, if l.contains(&at) { at } else { l[0] });
    }
    assert_eq!(g.items.len(), 1);
}

/// "This creature deals 1 damage to any target. If that land is a Mountain, this creature deals 2 damage
/// instead."
#[test]
fn akoum_hellkite_burns_more_for_a_mountain() {
    for n in [2, 4] {
        let q = aim(n);
        for (land, moon, dealt) in [
            ("Forest", false, 1),
            ("Mountain", false, 2),
            ("Strip Mine", false, 1),
            ("Strip Mine", true, 2),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Akoum Hellkite");
            if moon {
                put(&mut g, 1, "Blood Moon");
            }
            let c = hand(&mut g, 0, land);
            landfall(&mut g, c, q);
            let lost = change(&mut g, settle);
            let want: Vec<i32> = (0..n).map(|p| if p == q { -dealt } else { 0 }).collect();
            assert_eq!(lost, want, "{land} {moon} at {n} seats");
        }
    }
}

#[test]
fn akoum_hellkite_shoots_creatures_and_ignores_others_lands() {
    let mut g = game2();
    put(&mut g, 1, "Akoum Hellkite");
    let c = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(c));
    assert!(
        g.items.is_empty() && g.triggered.is_empty(),
        "their Hellkite, your land"
    );

    let mut g = game2();
    put(&mut g, 0, "Akoum Hellkite");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(c));
    run(&mut g, pick(vec![on(bear)]));
    assert!(!alive(&g, bear));
}

/// The land is looked at as the ability resolves: Blood Moon gone by then, it's no Mountain.
#[test]
fn akoum_hellkite_looks_as_it_resolves() {
    let mut g = game2();
    put(&mut g, 0, "Akoum Hellkite");
    let moon = put(&mut g, 1, "Blood Moon");
    let land = hand(&mut g, 0, "Strip Mine");
    landfall(&mut g, land, 1);
    let c = hand(&mut g, 0, "Disenchant");
    let lost = change(&mut g, |g| cast_with(g, c, pick(vec![on(moon)])));
    assert!(!alive(&g, moon));
    assert_eq!(lost, vec![0, -1]);
}

/// CR 608.2h: a land that left is looked at as it last existed. What made it a Mountain may have left in
/// the same event: right before it, the land still was one.
#[test]
fn akoum_hellkite_remembers_a_land_that_left() {
    for (land, other, dealt) in [
        ("Mountain", "Grizzly Bears", 2),
        ("Forest", "Grizzly Bears", 1),
        ("Strip Mine", "Blood Moon", 2),
        ("Strip Mine", "Grizzly Bears", 1),
    ] {
        let mut g = game2();
        put(&mut g, 0, "Akoum Hellkite");
        let other = put(&mut g, 0, other);
        let played = hand(&mut g, 0, land);
        landfall(&mut g, played, 1);
        let c = hand(&mut g, 0, "Temporal Tribulation");
        let lost = change(&mut g, |g| {
            act(g, Action::Cast(c));
            let mut want = vec![on(played), on(other)];
            run(g, move |g| {
                let l = g.legal_actions();
                let i = want.iter().position(|&t| l.contains(&Action::Target(t)));
                i.map_or(l[0], |i| Action::Target(want.remove(i)))
            });
        });
        assert_eq!(g.obj(played).zone, Zone::Exile);
        assert_eq!(g.obj(other).zone, Zone::Exile);
        assert_eq!(lost, vec![0, -dealt], "{land}");
    }
}

// ---- Odric, Lunarch Marshal ----

const ODRICS: [Keywords; 12] = [
    Keywords::FIRST_STRIKE,
    Keywords::FLYING,
    Keywords::DEATHTOUCH,
    Keywords::DOUBLE_STRIKE,
    Keywords::HASTE,
    Keywords::HEXPROOF,
    Keywords::INDESTRUCTIBLE,
    Keywords::LIFELINK,
    Keywords::MENACE,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::VIGILANCE,
];

fn shared(g: &Game, x: ObjId) -> Vec<Keywords> {
    ODRICS.into_iter().filter(|&k| has(g, x, k)).collect()
}

/// Everything your creatures have, all of them get, and nobody else's.
#[test]
fn odric_shares_every_keyword_on_his_list() {
    for n in [2, 4] {
        let mut g = multi(n);
        let odric = put(&mut g, 0, "Odric, Lunarch Marshal");
        let bear = put(&mut g, 0, "Grizzly Bears");
        for c in [
            "Zetalpa, Primal Dawn",
            "Goblin Chieftain",
            "Invisible Stalker",
            "Vampire of the Dire Moon",
            "Skyraker Giant",
            "Relentless Dead",
            "Knight Exemplar",
        ] {
            put(&mut g, 0, c);
        }
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        assert!(shared(&g, bear).is_empty());
        to_step(&mut g, 3, Step::BeginCombat);
        assert_eq!(shared(&g, bear), ODRICS);
        assert_eq!(shared(&g, odric), ODRICS);
        assert!(!has(&g, bear, Keywords::UNBLOCKABLE), "not on the list");
        assert_eq!(size(&g, bear), (2, 2));
        assert!(shared(&g, theirs).is_empty());
        let late = put(&mut g, 0, "Grizzly Bears");
        assert!(shared(&g, late).is_empty(), "came too late (CR 611.2c)");
        // Until end of turn, and at the beginning of each combat, theirs too.
        to_step(&mut g, 4, Step::Main1);
        assert!(shared(&g, bear).is_empty());
        to_step(&mut g, 4, Step::BeginCombat);
        assert_eq!(shared(&g, bear), ODRICS);
        assert!(shared(&g, theirs).is_empty());
    }
}

/// Only what one of your own creatures has as it resolves; it stays if that creature leaves.
#[test]
fn odric_shares_only_what_yours_have_as_it_resolves() {
    let mut g = multi(4);
    put(&mut g, 0, "Odric, Lunarch Marshal");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let dead = put(&mut g, 0, "Vampire of the Dire Moon");
    put(&mut g, 2, "Serra Angel");
    to_step(&mut g, 3, Step::BeginCombat);
    let want = vec![Keywords::DEATHTOUCH, Keywords::LIFELINK];
    assert_eq!(shared(&g, bear), want);
    bolt(&mut g, 0, on(dead));
    assert!(!alive(&g, dead));
    assert_eq!(shared(&g, bear), want);
}

/// Skulk (CR 702.118b): "a creature with skulk can't be blocked by creatures with greater power". One
/// creature has it: printed (Cybermat, Forgotten Creation: the engine keeps it in two ways) or given to it
/// until end of turn, as The Master, Mesmerist gives it.
#[test]
fn odric_shares_skulk() {
    for n in [2, 4] {
        for (source, skulks) in [
            ("Cybermat", true),
            ("Forgotten Creation", true),
            ("Llanowar Elves", true), // given it
            ("Llanowar Elves", false),
        ] {
            let q = aim(n);
            let mut g = multi(n);
            put(&mut g, 0, "Odric, Lunarch Marshal");
            let bear = put(&mut g, 0, "Grizzly Bears");
            let other = put(&mut g, 0, source);
            if source == "Llanowar Elves" && skulks {
                let given = (other, g.obj(other).zcc, g.turn);
                g.w4c_dmgtrig2.skulk.push(given);
            }
            let big = put(&mut g, q, "Skyraker Giant"); // 4/3
            let small = put(&mut g, q, "Grizzly Bears");
            declare(&mut g, q, &[bear]);
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
            let l = g.legal_actions();
            let block = |blocker| {
                l.contains(&Action::Block {
                    blocker,
                    attacker: bear,
                })
            };
            assert!(block(small), "{source}: equal power");
            assert_eq!(block(big), !skulks, "{source}");
        }
    }
}

// ---- nothing else changes ----

/// Two games in lockstep, the second with this lane's cards in exile (so every hook they use is on) where
/// the first has Plains: existing cards play exactly the same.
fn my_cards_change_nothing(n: usize, seed: u64) {
    let start = |mine: bool| {
        let mut g = game_with(n, 4);
        g.multi_combat = n > 2;
        for p in 0..n {
            for c in [
                "Grizzly Bears",
                "Serra Angel",
                "Wall of Omens",
                "Mind Stone",
                "Llanowar Elves",
            ] {
                put(&mut g, p, c);
            }
            walker(&mut g, p, "Jace Beleren", 3);
            for c in [
                "Murder",
                "Giant Growth",
                "Lightning Bolt",
                "Disenchant",
                "Rancor",
                "Unsummon",
            ] {
                hand(&mut g, p, c);
            }
        }
        for name in bolt_cards::scripts::W4_C_FILL1_SCRIPTED {
            let card = if mine { cid(name) } else { cid("Plains") };
            g.add_card(0, card, Zone::Exile);
        }
        g
    };
    let (mut a, mut b) = (start(false), start(true));
    let mut x = seed;
    for step in 0..500 {
        assert_eq!(a.pending, b.pending, "step {step}");
        assert_eq!(a.items, b.items, "step {step}");
        assert_eq!(life(&a), life(&b), "step {step}");
        if a.is_over() {
            break;
        }
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "step {step}");
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let choice = l[(x >> 33) as usize % l.len()];
        assert_eq!(
            act(&mut a, choice),
            act(&mut b, choice),
            "step {step}: {choice:?}"
        );
        for (o, q) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (o.zone, o.zcc, o.counters, o.tapped, o.controller),
                (q.zone, q.zcc, q.counters, q.tapped, q.controller),
                "step {step}"
            );
        }
    }
}

#[test]
fn games_without_my_cards_stay_the_same() {
    for seed in 41..=44 {
        my_cards_change_nothing(2, seed);
    }
    for seed in 51..=52 {
        my_cards_change_nothing(4, seed);
    }
}
