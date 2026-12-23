//! Push 4, lane bugs61: the card types among cards in a graveyard (bolt-core game/w4c_bugs61.rs).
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
};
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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Puts `names` into seat 0's graveyard.
fn fill(g: &mut Game, names: &[&str]) {
    for name in names {
        graveyard(g, 0, name);
    }
}

/// A Treasure token of seat 0 that was just put into the graveyard: no state-based check yet.
fn dead_treasure(g: &mut Game) {
    let treasure = g.defs.iter().position(|d| d.token && d.name == "Treasure");
    let t = g.add_card(0, treasure.expect("a Treasure token"), Zone::Battlefield);
    g.move_card(t, Zone::Graveyard);
    assert!(g.is_token(t) && g.players[0].graveyard.contains(&t));
}

/// All but `k` of seat 0's lands are tapped.
fn leave_untapped(g: &mut Game, k: usize) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= k;
    }
}

/// "Delirium — This creature gets +2/+2 as long as there are four or more card types among cards in your
/// graveyard." (a 1/1)
#[test]
fn delirium_counts_kindred_and_battle() {
    supported("Gnarlwood Dryad");
    for n in [2, 4] {
        for (there, size) in [
            (["Opt", "Strip Mine", "Lignify"], 3), // instant, land, kindred, enchantment
            (["Opt", "Strip Mine", "Pacifism"], 1),
        ] {
            let mut g = multi(n);
            let d = put(&mut g, 0, "Gnarlwood Dryad");
            fill(&mut g, &there);
            assert_eq!(pt(&g, d), (size, size), "{there:?}");
            if size == 1 {
                // No battle is in the pool: Pacifism is one here.
                std::sync::Arc::make_mut(&mut g.defs)[cid("Pacifism")]
                    .types
                    .battle = true;
                assert_eq!(pt(&g, d), (3, 3), "a battle");
            }
        }
    }
}

#[test]
fn delirium_does_not_count_a_dead_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        let d = put(&mut g, 0, "Gnarlwood Dryad");
        fill(&mut g, &["Opt", "Strip Mine", "Bear Cub"]);
        dead_treasure(&mut g);
        assert_eq!(pt(&g, d), (1, 1), "a token isn't a card (CR 111.6)");
        fill(&mut g, &["Sol Ring"]);
        assert_eq!(pt(&g, d), (3, 3));
    }
}

/// "Delirium — This spell costs {2} less to cast": a count of its own until now. {2}{B}{G}, so {B}{G}.
#[test]
fn drag_to_the_roots_costs_less_with_kindred() {
    supported("Drag to the Roots");
    for n in [2, 4] {
        for (third, castable) in [("Lignify", true), ("Pacifism", false)] {
            let mut g = multi(n);
            put(&mut g, 1, "Bear Cub");
            fill(&mut g, &["Opt", "Strip Mine", third]);
            let c = hand(&mut g, 0, "Drag to the Roots");
            let (swamp, forest) = (named(&g, 0, "Swamp")[0], named(&g, 0, "Forest")[0]);
            leave_untapped(&mut g, 0);
            for x in [swamp, forest] {
                g.objects[x.0 as usize].tapped = false;
            }
            assert_eq!(can(&g, Action::Cast(c)), castable, "{third}");
        }
    }
}

/// "This spell costs {1} less to cast for each card type among cards in your graveyard." ({13})
#[test]
fn emrakul_counts_kindred_and_no_dead_token() {
    supported("Emrakul, the Promised End");
    for n in [2, 4] {
        let mut g = multi(n);
        let e = hand(&mut g, 0, "Emrakul, the Promised End");
        fill(&mut g, &["Opt", "Strip Mine", "Lignify"]); // four
        leave_untapped(&mut g, 9);
        assert!(can(&g, Action::Cast(e)), "13 - 4 = 9");
        leave_untapped(&mut g, 8);
        assert!(!can(&g, Action::Cast(e)));
        dead_treasure(&mut g);
        assert!(!can(&g, Action::Cast(e)), "no artifact card");
        fill(&mut g, &["Sol Ring"]);
        assert!(can(&g, Action::Cast(e)), "13 - 5 = 8");
    }
}

/// The token `name`, on the battlefield of `p`.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g.defs.iter().position(|d| d.token && d.name == name);
    let t = g.add_card(p, def.expect("a token"), Zone::Battlefield);
    g.objects[t.0 as usize].since_turn = 0;
    t
}

fn asks(g: &Game, what: &str) -> bool {
    format!("{:?}", g.decision).contains(what)
}

/// "At the beginning of your end step, you may sacrifice three other nonland permanents. If you do, return
/// a creature card from your graveyard to the battlefield with a finality counter on it."
#[test]
fn scavengers_talent_does_not_return_a_sacrificed_token() {
    supported("Scavenger's Talent");
    for n in [2, 4] {
        for cards in [0, 1, 2] {
            let mut g = multi(n);
            let talent = put(&mut g, 0, "Scavenger's Talent");
            for level in [0, 1] {
                act(&mut g, Action::Activate(talent, level));
                settle(&mut g);
            }
            let bears: Vec<ObjId> = (0..cards).map(|_| graveyard(&mut g, 0, "Bear Cub")).collect();
            let zombie = token(&mut g, 0, "Zombie");
            let mut given = vec![zombie];
            given.extend((0..2).map(|_| put(&mut g, 0, "Mind Stone")));
            until(&mut g, |g| asks(g, "GrowTalentSacrifice"), first);
            for &x in &given {
                act(&mut g, Action::Pick(x));
            }
            assert_eq!(asks(&g, "GrowTalentReturn"), cards == 2, "{cards} cards");
            if cards == 2 {
                assert!(!can(&g, Action::Pick(zombie)), "no card (CR 111.6)");
                assert!(can(&g, Action::Pick(bears[0])));
                act(&mut g, Action::Pick(bears[1]));
            }
            settle(&mut g);
            assert!(given.iter().all(|&x| zone(&g, x) != Zone::Battlefield));
            let back: Vec<ObjId> = named(&g, 0, "Bear Cub");
            assert_eq!(back, bears.last().copied().into_iter().collect::<Vec<_>>());
            assert!(back.iter().all(|&x| g.obj(x).finality));
        }
    }
}

/// "Threshold — If there are seven or more cards in your graveyard, instead destroy all creatures, then
/// create two 1/1 white Spirit creature tokens with flying." CR 614.15: which of the two is known before
/// the creatures die.
#[test]
fn kirtars_wrath_reads_threshold_before_it_destroys() {
    supported("Kirtar's Wrath");
    for n in [2, 4] {
        for (there, spirits) in [(5, 0), (6, 0), (7, 2)] {
            let mut g = multi(n);
            for _ in 0..there {
                graveyard(&mut g, 0, "Opt");
            }
            let mut doomed: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Bear Cub")).collect();
            doomed.push(put(&mut g, n - 1, "Bear Cub"));
            let c = hand(&mut g, 0, "Kirtar's Wrath");
            cast_with(&mut g, c, first);
            assert!(doomed.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
            assert_eq!(tokens(&g, 0, "Spirit").len(), spirits, "{there} cards");
        }
    }
}

/// "[Its] power is equal to the number of card types among cards in all graveyards and its toughness is
/// equal to that number plus 1."
#[test]
fn goyfs_count_kindred_and_no_dead_token() {
    for name in ["Tarmogoyf", "Barrowgoyf", "Polygoyf"] {
        supported(name);
        for n in [2, 4] {
            let mut g = multi(n);
            let goyf = put(&mut g, 0, name);
            fill(&mut g, &["Opt", "Strip Mine"]);
            assert_eq!(pt(&g, goyf), (2, 3), "{name}");
            graveyard(&mut g, n - 1, "Lignify"); // kindred, enchantment
            assert_eq!(pt(&g, goyf), (4, 5), "{name}");
            dead_treasure(&mut g);
            assert_eq!(pt(&g, goyf), (4, 5), "{name}: no artifact card");
            graveyard(&mut g, n - 1, "Sol Ring");
            assert_eq!(pt(&g, goyf), (5, 6), "{name}");
        }
    }
}

/// "All creatures get -X/-X until end of turn, where X is the number of card types among cards in your
/// graveyard."
#[test]
fn deluge_of_doom_counts_kindred() {
    supported("Deluge of Doom");
    for n in [2, 4] {
        for (third, left) in [("Lignify", (3, 3)), ("Pacifism", (4, 4))] {
            let mut g = multi(n);
            let d = put(&mut g, n - 1, "Colossal Dreadmaw"); // 6/6
            fill(&mut g, &["Opt", third]);
            graveyard(&mut g, 1, "Sol Ring"); // not yours
            let c = hand(&mut g, 0, "Deluge of Doom");
            cast_with(&mut g, c, first);
            assert_eq!(pt(&g, d), left, "{third}");
        }
    }
}

/// A token that was just put into its owner's graveyard: no state-based check yet.
fn dead_token(g: &mut Game, p: usize, name: &str) {
    let t = token(g, p, name);
    g.move_card(t, Zone::Graveyard);
    assert!(g.is_token(t) && g.players[p].graveyard.contains(&t));
}

/// Seat 0 activates the first ability of `x`, whose one color is black; a black Zombie token dies while it
/// resolves. The mana it made.
fn mana_made(g: &mut Game, x: ObjId, f: impl Fn(&Game) -> Action) -> usize {
    act(g, Action::Activate(x, 0));
    // Everyone else passes, so the next pass resolves it.
    for _ in 1..g.n_players() {
        act(g, Action::PassPriority);
    }
    dead_token(g, 0, "Zombie");
    let before = g.players[0].pool.len();
    act(g, Action::PassPriority);
    while matches!(g.pending, Pending::Decide(_)) {
        let a = f(g);
        act(g, a);
    }
    assert!(g.items.is_empty());
    g.players[0].pool.len() - before
}

/// "{2}, {T}: Add {B} for each black creature card in your graveyard." and "{T}: Add X mana of any one color,
/// where X is the number of creature cards in your graveyard."
#[test]
fn mana_per_creature_card_counts_no_token() {
    for name in ["Crypt of Agadeem", "Deathbloom Ritualist"] {
        supported(name);
        for n in [2, 4] {
            let mut g = multi(n);
            let x = put(&mut g, 0, name);
            fill(&mut g, &["Blood Artist", "Blood Artist", "Opt"]);
            assert_eq!(mana_made(&mut g, x, first), 2, "{name}, {n} seats");
        }
    }
}

/// "Destroy target land, then Roiling Terrain deals damage to that land's controller equal to the number of
/// land cards in that player's graveyard."
#[test]
fn roiling_terrain_does_not_count_a_token_land() {
    supported("Roiling Terrain");
    for (n, q) in [(2, 1), (4, 2)] {
        for is_token in [false, true] {
            let mut g = multi(n);
            graveyard(&mut g, q, "Forest");
            let land = match is_token {
                true => token(&mut g, q, "Forest Dryad"),
                false => put(&mut g, q, "Forest"),
            };
            assert!(g.types_of(land).land);
            let c = hand(&mut g, 0, "Roiling Terrain");
            cast_with(&mut g, c, pick(vec![Target::Object(land)]));
            assert_ne!(zone(&g, land), Zone::Battlefield);
            let lost = if is_token { 1 } else { 2 };
            assert_eq!(g.players[q].life, 40 - lost, "token: {is_token}");
        }
    }
}

/// "Descend 8 - When you cast this spell, if there are eight or more permanent cards in your graveyard, copy
/// this spell twice." The Treasures that paid for it are gone before the count, and are no cards.
#[test]
fn bygone_marvels_does_not_count_the_treasures_that_paid_for_it() {
    supported("Bygone Marvels");
    for n in [2, 4] {
        for (there, back) in [(7, 1), (8, 3)] {
            let mut g = multi(n);
            leave_untapped(&mut g, 0);
            let paid = [token(&mut g, 0, "Treasure"), token(&mut g, 0, "Treasure")];
            let cards: Vec<ObjId> = (0..there).map(|_| graveyard(&mut g, 0, "Plains")).collect();
            let c = hand(&mut g, 0, "Bygone Marvels"); // {G}{G}
            act(&mut g, Action::Cast(c));
            let mut next = cards.iter();
            run(&mut g, |g| match g.pending {
                Pending::ChooseTarget(_) => at_object(*next.next().expect("a card")),
                _ => no_or_first(g),
            });
            assert!(paid.iter().all(|&t| zone(&g, t) != Zone::Battlefield));
            let hand = cards.iter().filter(|&&x| zone(&g, x) == Zone::Hand);
            assert_eq!(hand.count(), back, "{there} cards");
        }
    }
}

/// Power and toughness by the cards in graveyards: a dead token isn't one of them.
#[test]
fn creatures_sized_by_graveyards_count_no_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        for p in 0..n {
            graveyard(&mut g, p, "Bear Cub");
        }
        let all: Vec<ObjId> = [
            "Mortivore",
            "Nighthowler",
            "Lhurgoyf",
            "Necrogoyf",
            "Lord of Extinction",
            "Consuming Aberration",
            "Wight of the Reliquary",
            "Jarad, Golgari Lich Lord",
            "Moon-Vigil Adherents",
            "Fiend Artisan",
            "Sewer Nemesis",
        ]
        .into_iter()
        .map(|name| {
            supported(name);
            put(&mut g, 0, name)
        })
        .collect();
        let sizes = |g: &Game| -> Vec<(i32, i32)> { all.iter().map(|&x| pt(g, x)).collect() };
        let before = sizes(&g);
        for p in 0..n {
            dead_token(&mut g, p, "Zombie");
        }
        assert_eq!(sizes(&g), before, "{n} seats");
        for p in 0..n {
            graveyard(&mut g, p, "Bear Cub");
        }
        for (i, (now, then)) in sizes(&g).iter().zip(&before).enumerate() {
            assert!(
                now.0 > then.0,
                "{}: a creature card counts",
                g.def_of(all[i]).name
            );
        }
    }
}
