//! Cards push 5, lane post1: the cards core lane post1's pieces unlock (src/scripts/w5_post1.rs).
//! Helpers copied from handoff/push4/test_helpers.rs. Speed is set directly where a test needs a
//! given speed (`Game::w5cp1.speed`); tests/w5_core_post1.rs plays the speed rules themselves.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

fn set_speed(g: &mut Game, p: usize, n: u8) {
    g.w5cp1.speed[p] = n;
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn wolf_token(g: &Game) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.name == "Wolf" && d.colors == [false, false, false, false, true])
        .expect("green Wolf token")
}

// ---- speed ----

#[test]
fn hazoret_attacks_and_blocks_only_at_max_speed() {
    supported("Hazoret, Godseeker");
    let mut g = game_with(2, 2);
    let h = put(&mut g, 0, "Hazoret, Godseeker");
    to_attacks(&mut g);
    assert_eq!(g.speed(0), 1, "start your engines");
    assert!(!may_attack(&g, h));
    let mut g = game_with(2, 2);
    let h = put(&mut g, 0, "Hazoret, Godseeker");
    set_speed(&mut g, 0, 4);
    to_attacks(&mut g);
    assert!(may_attack(&g, h));
    // Its {1}, {T}: a creature with power 2 or less can't be blocked.
    let mut g = game_with(2, 2);
    let h = put(&mut g, 0, "Hazoret, Godseeker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn speed_demon_draws_and_loses_x_at_end_step() {
    supported("The Speed Demon");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "The Speed Demon");
    set_speed(&mut g, 0, 3);
    let lib = library(&g, 0);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(library(&g, 0), lib - 3);
    assert_eq!(g.players[0].life, 37);
}

#[test]
fn far_fortune_pings_each_opponent_and_adds_one_at_max_speed() {
    supported("Far Fortune, End Boss");
    let mut g = game_with(4, 1);
    let f = put(&mut g, 0, "Far Fortune, End Boss");
    attack_seat(&mut g, &[f], 2);
    assert_eq!(life(&g), vec![40, 39, 35, 39]);
    let mut g = game_with(4, 1);
    let f = put(&mut g, 0, "Far Fortune, End Boss");
    set_speed(&mut g, 0, 4);
    attack_seat(&mut g, &[f], 2);
    // 1 + 1 to each opponent, then 4 + 1 combat damage to seat 2.
    assert_eq!(life(&g), vec![40, 38, 33, 38]);
}

#[test]
fn mendicant_core_copies_an_artifact_spell_at_max_speed() {
    supported("Mendicant Core, Guidelight");
    let mut g = game_with(2, 2);
    let m = put(&mut g, 0, "Mendicant Core, Guidelight");
    assert_eq!(g.power(m), 1);
    set_speed(&mut g, 0, 4);
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(named(&g, 0, "Sol Ring").len(), 2);
    assert_eq!(g.power(m), 3);
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Mendicant Core, Guidelight");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(named(&g, 0, "Sol Ring").len(), 1);
}

#[test]
fn muraganda_raceway_makes_two_at_max_speed() {
    supported("Muraganda Raceway");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Muraganda Raceway");
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(!legal(&g, Action::Cast(stone)));
    set_speed(&mut g, 0, 4);
    assert!(legal(&g, Action::Cast(stone)));
}

#[test]
fn samut_pumps_others_and_discounts_noncreature_spells_by_speed() {
    supported("Samut, the Driving Force");
    let mut g = game_with(2, 0);
    let samut = put(&mut g, 0, "Samut, the Driving Force");
    let bear = put(&mut g, 0, "Grizzly Bears");
    set_speed(&mut g, 0, 2);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 2));
    assert_eq!(g.power(samut), 4);
    let stone = hand(&mut g, 0, "Mind Stone");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(legal(&g, Action::Cast(stone)), "{{2}} less {{2}}");
    assert!(
        !legal(&g, Action::Cast(bears)),
        "creature spells aren't discounted"
    );
}

#[test]
fn vnwxt_draws_two_instead_at_max_speed() {
    supported("Vnwxt, Verbose Host");
    let mut g = game_with(2, 1);
    let v = put(&mut g, 0, "Vnwxt, Verbose Host");
    assert!(g.def_of(v).no_max_hand_size);
    set_speed(&mut g, 0, 4);
    let lib = library(&g, 0);
    let opt = hand(&mut g, 0, "Divination");
    cast_with(&mut g, opt, first);
    assert_eq!(library(&g, 0), lib - 4, "each of the two draws is doubled");
}

#[test]
fn zahur_makes_tapped_zombies_at_max_speed() {
    supported("Zahur, Glory's Past");
    let mut g = game_with(2, 5);
    let z = put(&mut g, 0, "Zahur, Glory's Past");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    // Without max speed: the sacrifice surveils, no Zombie.
    act(&mut g, Action::ActivateWith(z, 0, bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert!(tokens(&g, 0, "Zombie").is_empty());
    set_speed(&mut g, 0, 4);
    bolt(&mut g, Target::Object(lions));
    let zs = tokens(&g, 0, "Zombie");
    assert_eq!(zs.len(), 1);
    assert!(tapped(&g, zs[0]));
    // A token dying doesn't count; Zahur itself does.
    bolt(&mut g, Target::Object(zs[0]));
    assert!(tokens(&g, 0, "Zombie").is_empty());
    bolt(&mut g, Target::Object(z));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn aether_syphon_mills_each_opponent_on_draw_at_max_speed() {
    supported("Aether Syphon");
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Aether Syphon");
    set_speed(&mut g, 0, 4);
    let libs: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(library(&g, 0), libs[0] - 1);
    for q in 1..4 {
        assert_eq!(library(&g, q), libs[q] - 2, "seat {q}");
    }
}

#[test]
fn amonkhet_raceway_gives_haste_at_max_speed() {
    supported("Amonkhet Raceway");
    let mut g = game_with(2, 0);
    let r = put(&mut g, 0, "Amonkhet Raceway");
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    assert!(!legal(&g, Action::Activate(r, 0)));
    set_speed(&mut g, 0, 4);
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::HASTE));
}

#[test]
fn embalmed_ascendant_drains_on_deaths_at_max_speed() {
    supported("Embalmed Ascendant");
    let mut g = game_with(4, 2);
    let e = hand(&mut g, 0, "Embalmed Ascendant");
    cast_with(&mut g, e, first);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    bolt(&mut g, Target::Object(z[0]));
    assert_eq!(life(&g), vec![40; 4], "not at max speed");
    let bear = put(&mut g, 0, "Grizzly Bears");
    set_speed(&mut g, 0, 4);
    bolt(&mut g, Target::Object(bear));
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn endrider_spikespitter_exiles_to_play_at_max_speed() {
    supported("Endrider Spikespitter");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Endrider Spikespitter");
    set_speed(&mut g, 0, 4);
    let exiled = g.exile.len();
    turn_of(&mut g, 5, 0);
    assert_eq!(g.exile.len(), exiled + 1);
    let c = *g.exile.last().unwrap();
    assert!(
        legal(&g, Action::PlayLand(c)),
        "the exiled Plains can be played this turn"
    );
}

#[test]
fn gastal_raider_takes_an_instant_or_sorcery_and_grows_at_max_speed() {
    supported("Gastal Raider");
    let mut g = game_with(4, 2);
    let instant = hand(&mut g, 2, "Lightning Bolt");
    let r = hand(&mut g, 0, "Gastal Raider");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else if l.contains(&Action::Pick(instant)) {
            Action::Pick(instant)
        } else if l.contains(&Action::Discard(instant)) {
            Action::Discard(instant)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, instant), Zone::Graveyard);
    assert_eq!(g.power(r), 2);
    set_speed(&mut g, 0, 4);
    assert_eq!((g.power(r), g.toughness(r)), (3, 2));
    assert!(g.keywords(r).has(Keywords::MENACE));
}

#[test]
fn gastal_thrillseeker_pings_target_opponent_and_gets_keywords_at_max_speed() {
    supported("Gastal Thrillseeker");
    let mut g = game_with(4, 2);
    let t = hand(&mut g, 0, "Gastal Thrillseeker");
    cast_with(&mut g, t, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert!(!g.keywords(t).has(Keywords::DEATHTOUCH));
    set_speed(&mut g, 0, 4);
    assert!(g.keywords(t).has(Keywords::DEATHTOUCH) && g.keywords(t).has(Keywords::HASTE));
}

#[test]
fn hour_of_victory_tutors_at_max_speed() {
    supported("Hour of Victory");
    let mut g = game_with(2, 2);
    let h = hand(&mut g, 0, "Hour of Victory");
    cast_with(&mut g, h, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    assert!(!legal(&g, Action::Activate(h, 0)));
    set_speed(&mut g, 0, 4);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick_card);
    assert_eq!(zone(&g, h), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn nesting_bot_leaves_a_servo_and_grows_at_max_speed() {
    supported("Nesting Bot");
    let mut g = game_with(2, 2);
    let b = put(&mut g, 0, "Nesting Bot");
    set_speed(&mut g, 0, 4);
    assert_eq!((g.power(b), g.toughness(b)), (2, 1));
    bolt(&mut g, Target::Object(b));
    assert_eq!(tokens(&g, 0, "Servo").len(), 1);
}

#[test]
fn outpace_oblivion_hits_each_player_without_max_speed() {
    supported("Outpace Oblivion");
    let mut g = game_with(4, 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Outpace Oblivion");
    cast_with(&mut g, o, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    set_speed(&mut g, 2, 4);
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![38, 38, 40, 38]);
}

#[test]
fn point_the_way_fetches_up_to_speed_basics() {
    supported("Point the Way");
    let mut g = game_with(2, 1);
    let p = put(&mut g, 0, "Point the Way");
    set_speed(&mut g, 0, 2);
    let before: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let lands = before.len();
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    let now: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    assert_eq!(now.len(), lands + 2, "two basics in (tapped)");
    let fetched: Vec<ObjId> = now.iter().copied().filter(|x| !before.contains(x)).collect();
    assert_eq!(fetched.len(), 2);
    for x in fetched {
        assert!(tapped(&g, x), "the basics enter tapped");
        assert!(g.types_of(x).land && g.types_of(x).basic, "a basic land");
    }
}

#[test]
fn pride_of_the_road_gives_double_strike_at_max_speed() {
    supported("Pride of the Road");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Pride of the Road");
    let bear = put(&mut g, 0, "Grizzly Bears");
    set_speed(&mut g, 0, 4);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn racers_scoreboard_loots_and_discounts_at_max_speed() {
    supported("Racers' Scoreboard");
    let mut g = game_with(2, 1);
    let s = hand(&mut g, 0, "Racers' Scoreboard");
    let n = g.players[0].hand.len();
    cast_with(&mut g, s, first);
    assert_eq!(g.players[0].hand.len(), n - 1 + 2 - 1);
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Racers' Scoreboard");
    put(&mut g, 0, "Mountain");
    let shock = hand(&mut g, 0, "Lightning Strike");
    assert!(!legal(&g, Action::Cast(shock)));
    set_speed(&mut g, 0, 4);
    assert!(legal(&g, Action::Cast(shock)), "{{1}}{{R}} less {{1}}");
}

#[test]
fn risen_necroregent_makes_a_zombie_at_end_step_at_max_speed() {
    supported("Risen Necroregent");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Risen Necroregent");
    set_speed(&mut g, 0, 4);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn slick_imitator_copies_your_spell_at_max_speed() {
    supported("Slick Imitator");
    let mut g = game_with(4, 2);
    let s = put(&mut g, 0, "Slick Imitator");
    set_speed(&mut g, 0, 4);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, s), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 34, 40]);
}

#[test]
fn spikeshell_harrier_bounces_and_slows_the_fastest_opponent() {
    supported("Spikeshell Harrier");
    let mut g = game_with(4, 2);
    let bear = put(&mut g, 2, "Grizzly Bears");
    for (p, s) in [(0, 2), (1, 1), (2, 3), (3, 2)] {
        set_speed(&mut g, p, s);
    }
    let h = hand(&mut g, 0, "Spikeshell Harrier");
    cast_with(&mut g, h, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!((0..4).map(|p| g.speed(p)).collect::<Vec<_>>(), vec![2, 1, 2, 2]);
    // Tied with another player: no reduction.
    let mut g = game_with(4, 2);
    let bear = put(&mut g, 2, "Grizzly Bears");
    set_speed(&mut g, 2, 3);
    set_speed(&mut g, 1, 3);
    let h = hand(&mut g, 0, "Spikeshell Harrier");
    cast_with(&mut g, h, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(g.speed(2), 3);
}

#[test]
fn avishkar_raceway_loots_at_max_speed() {
    supported("Avishkar Raceway");
    let mut g = game_with(2, 1);
    let r = put(&mut g, 0, "Avishkar Raceway");
    let card = hand(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::ActivateWith(r, 0, card)));
    set_speed(&mut g, 0, 4);
    let n = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(r, 0, card));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n);
}

#[test]
fn endrider_catalyzer_makes_red_red_only_at_max_speed() {
    supported("Endrider Catalyzer");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Endrider Catalyzer");
    let strike = hand(&mut g, 0, "Lightning Strike");
    assert!(!legal(&g, Action::Cast(strike)));
    set_speed(&mut g, 0, 4);
    assert!(legal(&g, Action::Cast(strike)));
}

#[test]
fn surveyors_draw_from_the_graveyard_at_max_speed() {
    for name in [
        "Glitch Ghost Surveyor",
        "Goblin Surveyor",
        "Loxodon Surveyor",
        "Leonin Surveyor",
        "Mutant Surveyor",
    ] {
        supported(name);
        let mut g = game_with(2, 1);
        let s = graveyard(&mut g, 0, name);
        let n = g.def_of(s).activated.len() - 1;
        assert!(!legal(&g, Action::Activate(s, n)), "{name}");
        set_speed(&mut g, 0, 4);
        let h = g.players[0].hand.len();
        act(&mut g, Action::Activate(s, n));
        settle(&mut g);
        assert_eq!(zone(&g, s), Zone::Exile, "{name}");
        assert_eq!(g.players[0].hand.len(), h + 1, "{name}");
    }
    let mut g = game_with(2, 1);
    let l = put(&mut g, 0, "Leonin Surveyor");
    assert!(g.keywords(l).has(Keywords::FIRST_STRIKE), "during your turn");
    let mut h = g.clone();
    advance(&mut h, |g| g.active == 1 && g.step == Step::Main1);
    assert!(
        !h.keywords(l).has(Keywords::FIRST_STRIKE),
        "not during an opponent's turn"
    );
    let m = put(&mut g, 0, "Mutant Surveyor");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!((g.power(m), g.toughness(m)), (3, 4));
}

#[test]
fn kickoff_celebrations_gives_creatures_and_vehicles_haste_at_max_speed() {
    supported("Kickoff Celebrations");
    let mut g = game_with(2, 1);
    let k = hand(&mut g, 0, "Kickoff Celebrations");
    let n = g.players[0].hand.len();
    cast_with(&mut g, k, yes_or_first);
    assert_eq!(g.players[0].hand.len(), n - 1 - 1 + 2, "discarded one, drew two");
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    assert!(!legal(&g, Action::Activate(k, 0)));
    set_speed(&mut g, 0, 4);
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    to_attacks(&mut g);
    assert!(may_attack(&g, bear));
}

#[test]
fn lightwheel_enhancements_casts_from_the_graveyard_at_max_speed() {
    supported("Lightwheel Enhancements");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let l = graveyard(&mut g, 0, "Lightwheel Enhancements");
    let castable = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(*a, Action::Cast(c) | Action::CastFromGraveyard(c) if c == l))
    };
    assert!(!castable(&g));
    set_speed(&mut g, 0, 4);
    assert!(castable(&g));
    let a = if legal(&g, Action::Cast(l)) {
        Action::Cast(l)
    } else {
        Action::CastFromGraveyard(l)
    };
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
}

#[test]
fn starting_column_loots_at_max_speed() {
    supported("Starting Column");
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Starting Column");
    let strike = hand(&mut g, 0, "Lightning Bolt");
    assert!(legal(&g, Action::Cast(strike)), "any color");
    assert!(!legal(&g, Action::Activate(c, 0)));
    set_speed(&mut g, 0, 4);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn max_speed_statics_of_three_creatures() {
    let mut g = game_with(2, 0);
    let o = put(&mut g, 0, "Streaking Oilgorger");
    let s = put(&mut g, 0, "Swiftwing Assailant");
    let w = put(&mut g, 0, "Walking Sarcophagus");
    for n in [
        "Streaking Oilgorger",
        "Swiftwing Assailant",
        "Walking Sarcophagus",
    ] {
        supported(n);
    }
    assert!(!g.keywords(o).has(Keywords::LIFELINK));
    assert_eq!((g.toughness(s), g.power(w), g.toughness(w)), (3, 2, 1));
    set_speed(&mut g, 0, 4);
    assert!(g.keywords(o).has(Keywords::LIFELINK));
    assert!(g.keywords(s).has(Keywords::VIGILANCE));
    assert_eq!((g.toughness(s), g.power(w), g.toughness(w)), (4, 3, 3));
}

// ---- can't attack or block unless; defender ----

#[test]
fn chief_wargs_company_attacks_only_with_two_other_wolves() {
    supported("Chief Warg's Company");
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Chief Warg's Company");
    let w = wolf_token(&g);
    let w1 = g.add_card(0, w, Zone::Battlefield);
    to_attacks(&mut g);
    assert!(!may_attack(&g, c));
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Chief Warg's Company");
    g.add_card(0, w, Zone::Battlefield);
    g.add_card(0, w, Zone::Battlefield);
    to_attacks(&mut g);
    assert!(may_attack(&g, c));
    let _ = w1;
    // Its upkeep Wolf.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Chief Warg's Company");
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 1);
}

#[test]
fn technodrome_fights_only_at_power_six() {
    supported("Technodrome");
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "Technodrome");
    let stone = put(&mut g, 0, "Mind Stone");
    to_attacks(&mut g);
    assert!(!may_attack(&g, t));
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "Technodrome");
    let stone2 = put(&mut g, 0, "Mind Stone");
    let n = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(t, 0, stone2));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 1);
    assert_eq!(g.power(t), 4);
    g.objects[t.0 as usize].counters = 3;
    g.objects[t.0 as usize].tapped = false;
    to_attacks(&mut g);
    assert!(may_attack(&g, t));
    let _ = stone;
}

#[test]
fn lion_turtle_fights_only_with_three_lessons() {
    supported("The Lion-Turtle");
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "The Lion-Turtle");
    graveyard(&mut g, 0, "Restoration Seminar");
    graveyard(&mut g, 0, "Redirect Lightning");
    to_attacks(&mut g);
    assert!(!may_attack(&g, t));
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "The Lion-Turtle");
    for l in ["Restoration Seminar", "Redirect Lightning", "Abandon Attachments"] {
        graveyard(&mut g, 0, l);
    }
    to_attacks(&mut g);
    assert!(may_attack(&g, t));
    let mut g = game_with(2, 0);
    let lt = hand(&mut g, 0, "The Lion-Turtle");
    put(&mut g, 0, "The Lion-Turtle");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Llanowar Elves");
    assert!(legal(&g, Action::Cast(lt)), "any color");
}

#[test]
fn platypus_bear_attacks_despite_defender_with_a_lesson() {
    supported("Platypus-Bear");
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Platypus-Bear");
    to_attacks(&mut g);
    assert!(!may_attack(&g, b));
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Platypus-Bear");
    graveyard(&mut g, 0, "Restoration Seminar");
    to_attacks(&mut g);
    assert!(may_attack(&g, b));
    let mut g = game_with(2, 2);
    let lib = library(&g, 0);
    let b = hand(&mut g, 0, "Platypus-Bear");
    cast_with(&mut g, b, first);
    assert_eq!(library(&g, 0), lib - 2);
}

// ---- a base P/T static with a condition ----

#[test]
fn doc_ock_is_eight_eight_with_eight_cards_in_graveyard() {
    supported("Doc Ock, Sinister Scientist");
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Doc Ock, Sinister Scientist");
    assert_eq!((g.power(d), g.toughness(d)), (4, 5));
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    assert_eq!((g.power(d), g.toughness(d)), (4, 5));
    graveyard(&mut g, 0, "Plains");
    assert_eq!((g.power(d), g.toughness(d)), (8, 8));
    assert!(
        !g.keywords(d).has(Keywords::HEXPROOF),
        "Doc Ock alone isn't another Villain"
    );
    put(&mut g, 0, "Batroc the Leaper");
    assert!(g.keywords(d).has(Keywords::HEXPROOF));
}

// ---- cost reductions from a count ----

#[test]
fn lashwhip_predator_costs_two_less_against_three_creatures() {
    supported("Lashwhip Predator");
    let mut g = game_with(4, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Forest");
    }
    let l = hand(&mut g, 0, "Lashwhip Predator");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(l)));
    put(&mut g, 3, "Grizzly Bears");
    assert!(legal(&g, Action::Cast(l)), "three among the opponents");
}

#[test]
fn chitin_gravestalker_costs_one_less_per_artifact_or_creature_card() {
    supported("Chitin Gravestalker");
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let c = hand(&mut g, 0, "Chitin Gravestalker");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert!(!legal(&g, Action::Cast(c)));
    graveyard(&mut g, 0, "Memnite");
    assert!(legal(&g, Action::Cast(c)), "{{5}}{{B}} less 3");
}

#[test]
fn every_lane_w5_post1_card_is_supported() {
    for name in bolt_cards::scripts::W5_POST1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Gas Guzzler: [needs:cost] "Sacrifice another creature or Vehicle" (no such sacrifice cost).
    // Howlsquad Heavy: [needs:other] "That token attacks this combat if able" for a created token.
    // Momentum Breaker: [needs:other] each opponent sacrifices a creature or Vehicle of their choice,
    //   discarding if they can't (only creature-or-planeswalker exists).
}

#[test]
fn only_lane_w5_post1_cards_use_the_post1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_POST1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_post1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.enters_counters
                );
                s.contains("LaneW5cPost1") || s.contains("W5cPost1(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str())
                    || ["Perilous Snare", "Eddymurk Crab"].contains(&d.name.as_str()) // w5_stdm2
                    || ["Burnout Bashtronaut", "Patchwork Beastie", "Tiger-Dillo"].contains(&d.name.as_str()) // w5_stdm1
                    || d.name == "Rhonas the Indomitable" // w5_oth2
                    || d.name == "Diamond Weapon" // w5_cnt2
                    || ["Surveillance Phantasm", "Mechan Shieldmate", "Demon Wall"].contains(&d.name.as_str()) // w5_branch
                    || ["Blood for the Blood God!", "Primeval Protector", "Hour of Revelation", "Valiant Changeling", "Cloak and Phaser", "Warp Speed", "Suus Mahna Practitioner", "Astute Terraformer", "Wrath of the Bloodmane", "The Lord of the Eagles", "Dreaded Bat-Cloud", "Punishing Punch", "Orysa, Tide Choreographer", "Diary of Dreams", "Wilt in the Heat"].contains(&d.name.as_str()) // w5_cost1
                    || ["Pteramander", "Nyxborn Behemoth", "Tamiyo's Logbook", "Rime Chill", "Wildvine Pummeler", "Terrific Team-Up", "Survey Mechan", "Starport Security", "Fungal Colossus", "Sanguine Indulgence"].contains(&d.name.as_str()), // w5_cost2
                "{} uses lane post1's pieces",
                d.name
            );
        }
    }
}

#[test]
fn far_fortune_adds_one_to_an_opponents_permanent_not_yours() {
    let mut g = game_with(4, 5);
    put(&mut g, 0, "Far Fortune, End Boss");
    set_speed(&mut g, 0, 4);
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    bolt(&mut g, Target::Object(theirs));
    bolt(&mut g, Target::Object(mine));
    assert_eq!(g.objects[theirs.0 as usize].damage, 4);
    assert_eq!(g.objects[mine.0 as usize].damage, 3);
}

#[test]
fn vnwxt_doubles_each_draw_once_when_dredge_is_declined() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Vnwxt, Verbose Host");
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    set_speed(&mut g, 0, 4);
    let lib = library(&g, 0);
    let d = hand(&mut g, 0, "Divination");
    let mut asked = 0;
    cast_with(&mut g, d, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::No) && l.contains(&Action::Pick(loam)) {
            asked += 1;
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(asked, 2, "dredge is offered for each of Divination's two draws");
    assert_eq!(
        library(&g, 0),
        lib - 4,
        "each declined draw becomes two, never re-doubled"
    );
    assert_eq!(zone(&g, loam), Zone::Graveyard);
}
