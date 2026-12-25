//! Cards push 5, lane I. Scripts in src/scripts/w5_i.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

/// Declines optional targets and questions.
fn none(g: &Game) -> Action {
    let l = g.legal_actions();
    for a in [Action::No, Action::PassPriority] {
        if l.contains(&a) {
            return a;
        }
    }
    panic!("nothing to decline: {l:?}")
}

fn crew_with(g: &mut Game, vehicle: ObjId, ability: usize, c: ObjId) {
    act(g, Action::ActivateWith(vehicle, ability, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert!(g.types_of(vehicle).creature && g.types_of(vehicle).artifact);
}

fn station_with(g: &mut Game, craft: ObjId, c: ObjId, n: i32) {
    act(g, Action::ActivateWith(craft, 0, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(craft).kind_counters, n);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

#[test]
fn every_lane_w5_i_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_I_SCRIPTED {
        supported(name);
    }
}

fn black_mana(g: &Game, p: usize) -> usize {
    g.players[p]
        .pool
        .iter()
        .filter(|m| m.colors == [false, false, true, false, false])
        .count()
}

#[test]
fn urzas_command_shrinks_opponents_creatures_and_makes_a_tapped_powerstone_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Urza's Command");
    // Pairs in order 01 02 03 12 13 23: mode 0 is -2/-0 and the Powerstone.
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, mine), (2, 2));
    for &b in &theirs {
        assert_eq!(pt(&g, b), (0, 2), "every opponent's");
    }
    let p = tokens(&g, 0, "Powerstone");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs[1]), (2, 2), "until end of turn");
}

#[test]
fn urzas_command_makes_a_tapped_construct_then_scries_and_draws() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Urza's Command");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 5));
    settle(&mut g);
    let k = tokens(&g, 0, "Construct");
    assert_eq!(k.len(), 1);
    assert!(g.obj(k[0]).tapped);
    assert_eq!(pt(&g, k[0]), (2, 2), "Sol Ring and itself");
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
}

#[test]
fn portable_hole_exiles_a_cheap_opposing_permanent_until_it_leaves() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let big = put(&mut g, 1, "Aggressive Mammoth");
    let mine = put(&mut g, 0, "Sol Ring");
    let h = hand(&mut g, 0, "Portable Hole");
    act(&mut g, Action::Cast(h));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&ring) && !o.contains(&big) && !o.contains(&mine));
        Action::Target(Target::Object(ring))
    });
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(t(h)));
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    let back = named(&g, 1, "Sol Ring");
    assert_eq!(back.len(), 1, "returned to its owner");
}

#[test]
fn kabira_takedown_deals_damage_per_creature_or_is_played_as_a_tapped_land() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let m = put(&mut g, 1, "Aggressive Mammoth");
    let k = hand(&mut g, 0, "Kabira Takedown // Kabira Plateau");
    cast_with(&mut g, k, pick(t(m)));
    assert_eq!(g.obj(m).damage, 3);
    let mut g = game2();
    let k = hand(&mut g, 0, "Kabira Takedown // Kabira Plateau");
    act(&mut g, Action::PlayLand(k));
    settle(&mut g);
    assert_eq!(g.def_of(k).name, "Kabira Plateau");
    assert!(g.types_of(k).land && g.obj(k).tapped);
}

#[test]
fn jagged_barrens_enters_tapped_and_pings_a_chosen_opponent_at_four_seats() {
    let mut g = multi(4);
    let j = hand(&mut g, 0, "Jagged Barrens");
    act(&mut g, Action::PlayLand(j));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
        Action::Target(Target::Player(2))
    });
    assert!(g.obj(j).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn multiversal_recruitment_copies_without_legendary_and_flashes_back() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kraum, Violent Cacophony");
    let c = hand(&mut g, 0, "Multiversal Recruitment");
    cast_with(&mut g, c, pick(t(k)));
    let copies: Vec<ObjId> = named(&g, 0, "Kraum, Violent Cacophony")
        .into_iter()
        .filter(|&x| g.is_token(x))
        .collect();
    assert_eq!(copies.len(), 1);
    assert!(!g.types_of(copies[0]).legendary);
    assert_eq!(g.obj(k).zone, Zone::Battlefield, "no legend rule");
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(can(&g, Action::CastFlashback(c)));
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(t(k)));
    assert_eq!(named(&g, 0, "Kraum, Violent Cacophony").len(), 3);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn archfiend_of_sorrows_shrinks_every_opponents_creatures_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let big = put(&mut g, 2, "Aggressive Mammoth");
    let a = hand(&mut g, 0, "Archfiend of Sorrows");
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for &b in &theirs {
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
    assert_eq!(pt(&g, big), (6, 6));
}

#[test]
fn archfiend_of_sorrows_unearths_as_a_sorcery() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let a = graveyard(&mut g, 0, "Archfiend of Sorrows");
    assert!(can(&g, Action::Activate(a, 0)));
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.keywords(a).has(Keywords::HASTE));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "its enters trigger");
    end_step(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Exile);
}

#[test]
fn kraum_grows_and_draws_on_the_second_spell() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kraum, Violent Cacophony");
    let (a, b) = (hand(&mut g, 0, "Mobilize"), hand(&mut g, 0, "Mobilize"));
    let n = hand_len(&g, 0);
    cast_with(&mut g, a, first);
    assert_eq!((counters(&g, k), hand_len(&g, 0)), (0, n - 1));
    cast_with(&mut g, b, first);
    assert_eq!((counters(&g, k), hand_len(&g, 0)), (1, n - 1));
}

#[test]
fn mobilize_untaps_only_your_creatures() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[mine.0 as usize].tapped = true;
    g.objects[theirs.0 as usize].tapped = true;
    let m = hand(&mut g, 0, "Mobilize");
    cast_with(&mut g, m, first);
    assert!(!g.obj(mine).tapped);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn blood_vassal_sacrifices_for_two_black() {
    let mut g = game2();
    let v = put(&mut g, 0, "Blood Vassal");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(black_mana(&g, 0), 2);
}

#[test]
fn molten_vortex_discards_a_land_to_deal_two() {
    let mut g = game2();
    let v = put(&mut g, 0, "Molten Vortex");
    let land = hand(&mut g, 0, "Mountain");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(v, 0, bear)), "a land card");
    act(&mut g, Action::ActivateWith(v, 0, land));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
}
