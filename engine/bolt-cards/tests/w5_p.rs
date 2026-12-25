//! Cards push 5, lane P. Scripts in src/scripts/w5_p.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

/// Passes priority until seat `q` has it, with whatever is on the stack still there.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn libs(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].library.len()).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

#[test]
fn every_lane_w5_p_card_is_supported() {
    // Parked:
    for name in bolt_cards::scripts::W5_P_SCRIPTED {
        supported(name);
    }
}

#[test]
fn lightning_helix_deals_three_and_gains_three() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Lightning Helix");
    cast_with(&mut g, h, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![43, 37]);
}

#[test]
fn glimpse_the_unthinkable_mills_the_target_player_ten() {
    let mut g = game_n(4);
    let before = libs(&g);
    let c = hand(&mut g, 0, "Glimpse the Unthinkable");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 10, before[3]]);
}

#[test]
fn take_vengeance_destroys_only_a_tapped_creature() {
    let mut g = game2();
    let tapped = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, tapped);
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Take Vengeance");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&tapped));
    assert!(!offered.contains(&untapped));
    run(&mut g, pick(vec![Target::Object(tapped)]));
    assert_eq!(g.obj(tapped).zone, Zone::Graveyard);
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
}

#[test]
fn ardent_elementalist_returns_an_instant() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let e = hand(&mut g, 0, "Ardent Elementalist");
    cast_with(&mut g, e, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn filigree_familiar_gains_two_and_draws_on_death() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Filigree Familiar");
    cast_with(&mut g, f, first);
    assert_eq!(life(&g)[0], 42);
    let before = hand_len(&g, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(f)]));
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn corpse_dance_returns_the_top_creature_with_buyback() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let top = graveyard(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Corpse Dance");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, first);
    assert_eq!(g.obj(c).zone, Zone::Hand, "bought back");
    let back = named(&g, 0, "Llanowar Elves");
    assert_eq!(back.len(), 1);
    assert!(g.keywords(back[0]).has(Keywords::HASTE));
    assert!(named(&g, 0, "Grizzly Bears").is_empty());
    let _ = top;
    turn_of(&mut g, 4, 1);
    assert!(
        named(&g, 0, "Llanowar Elves").is_empty(),
        "exiled at the end step"
    );
}

#[test]
fn treasured_find_returns_a_card_and_exiles_itself() {
    let mut g = game2();
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Treasured Find");
    cast_with(&mut g, c, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn wylie_duke_gains_and_draws_when_tapped() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wylie Duke, Atiin Hero");
    let tapper = put(&mut g, 0, "Arashin Sunshield");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(tapper, 0));
    run(&mut g, pick(vec![Target::Object(w)]));
    assert!(g.obj(w).tapped);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn titanic_ultimatum_pumps_and_grants_until_end_of_turn() {
    let mut g = game_with(2, 7);
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Titanic Ultimatum");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(b), g.toughness(b)), (7, 7));
    for k in [Keywords::FIRST_STRIKE, Keywords::TRAMPLE, Keywords::LIFELINK] {
        assert!(g.keywords(b).has(k));
    }
    assert_eq!(g.power(theirs), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(b), 2);
}

#[test]
fn adeliz_pumps_wizards_on_instants() {
    let mut g = game2();
    let a = put(&mut g, 0, "Adeliz, the Cinder Wind");
    let bears = put(&mut g, 0, "Grizzly Bears");
    bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!((g.power(a), g.toughness(a)), (3, 3));
    assert_eq!(g.power(bears), 2, "not a Wizard");
}

#[test]
fn precinct_captain_makes_a_soldier_on_combat_damage_at_four_seats() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Precinct Captain");
    attack_seat(&mut g, &[c], 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
}

#[test]
fn winds_of_rebuke_bounces_and_each_player_mills_two() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let before = libs(&g);
    let c = hand(&mut g, 0, "Winds of Rebuke");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(bears).owner, 2);
    let want: Vec<usize> = before.iter().map(|n| n - 2).collect();
    assert_eq!(libs(&g), want);
}

#[test]
fn splinter_destroys_a_tapped_creature_and_draws_with_another_player() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    tap(&mut g, bears);
    let s = hand(&mut g, 0, "Splinter, Aging Champion");
    cast_with(&mut g, s, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = hands(&g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(s)));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(hands(&g), vec![before[0], before[1], before[2] + 1, before[3]]);
}

#[test]
fn high_noon_allows_one_spell_and_sacrifices_for_five() {
    let mut g = game_with(2, 7);
    let h = put(&mut g, 0, "High Noon");
    bolt_at(&mut g, 1);
    settle(&mut g);
    let second = hand(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::Cast(second)));
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 32]);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
}
