//! Cards push 5, lane B. Scripts in src/scripts/w5_b.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn pl(p: usize) -> Vec<Target> {
    vec![Target::Player(p as _)]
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

/// Plays `land` from `p`'s hand and resolves what it triggers with `f`.
fn play_land(g: &mut Game, p: usize, land: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let l = hand(g, p, land);
    act(g, Action::PlayLand(l));
    run(g, f);
    l
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- tests ----

#[test]
fn sidisi_mills_three_and_makes_one_zombie_for_milled_creatures() {
    let mut g = game2();
    for _ in 0..3 {
        top(&mut g, 0, "Grizzly Bears");
    }
    let s = hand(&mut g, 0, "Sidisi, Brood Tyrant");
    cast_with(&mut g, s, first);
    let bears = g.players[0]
        .graveyard
        .iter()
        .filter(|&&c| g.def_of(c).name == "Grizzly Bears")
        .count();
    assert_eq!(bears, 3);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "one or more: one token");
}

#[test]
fn caustic_caterpillar_sacrifices_to_destroy_an_artifact() {
    let mut g = game2();
    let c = put(&mut g, 0, "Caustic Caterpillar");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(t(ring)));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn tormod_makes_a_tapped_zombie_when_petrified_field_returns_a_land() {
    let mut g = game2();
    put(&mut g, 0, "Tormod, the Desecrator");
    let field = put(&mut g, 0, "Petrified Field");
    let forest = graveyard(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(field, 0));
    run(&mut g, pick(t(forest)));
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    assert_eq!(g.obj(field).zone, Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert!(g.obj(z[0]).tapped);
}

#[test]
fn geralfs_messenger_enters_tapped_and_drains_a_far_opponent_at_four_seats() {
    let mut g = multi(4);
    let m = hand(&mut g, 0, "Geralf's Messenger");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
        Action::Target(Target::Player(2))
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert!(g.obj(m).tapped);
    assert!(g.keywords(m).has(Keywords::UNDYING));
}

#[test]
fn piranha_marsh_enters_tapped_and_any_player_loses_one_at_four_seats() {
    let mut g = multi(4);
    let l = play_land(&mut g, 0, "Piranha Marsh", pick(pl(2)));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.obj(l).tapped);
}

#[test]
fn petrified_field_only_returns_land_cards_from_your_graveyard() {
    let mut g = game2();
    let field = put(&mut g, 0, "Petrified Field");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Forest");
    let mine = graveyard(&mut g, 0, "Swamp");
    act(&mut g, Action::Activate(field, 0));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&mine) && !o.contains(&bears) && !o.contains(&theirs));
        Action::Target(Target::Object(mine))
    });
    assert_eq!(g.obj(mine).zone, Zone::Hand);
}

#[test]
fn dark_prophecy_draws_and_drains_you_when_your_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Dark Prophecy");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let n = hand_len(&g, 0);
    murder(&mut g, b);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g), vec![39, 40]);
    murder(&mut g, theirs);
    assert_eq!(hand_len(&g, 0), n + 1, "only yours");
}

#[test]
fn lifegift_gains_for_any_land_entering() {
    let mut g = game2();
    put(&mut g, 0, "Lifegift");
    play_land(&mut g, 0, "Forest", yes_or_first);
    assert_eq!(life(&g), vec![41, 40]);
    turn_of(&mut g, 4, 1);
    play_land(&mut g, 1, "Forest", yes_or_first);
    assert_eq!(life(&g), vec![42, 40]);
}

/// `advance`, answering decisions with Yes when it's offered.
fn advance_yes(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

fn in_graveyard(g: &Game, p: usize, name: &str) -> usize {
    g.players[p]
        .graveyard
        .iter()
        .filter(|&&c| g.def_of(c).name == name)
        .count()
}

#[test]
fn children_of_korlis_gains_back_the_life_lost_this_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Children of Korlis");
    let cd = hand(&mut g, 0, "Crushing Disappointment");
    cast_with(&mut g, cd, first);
    assert_eq!(life(&g), vec![38, 38]);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn dain_deals_damage_per_dwarf_to_each_opponent_at_four_seats() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Dáin of the Ancient Halls");
    put(&mut g, 0, "Dwarven Trader");
    put(&mut g, 2, "Dwarven Trader");
    attack(&mut g, &[(d, 2)], first);
    // 2 Dwarves you control (Dáin and the Trader): 2 to each opponent, plus Dáin's 4 combat damage to seat 2.
    assert_eq!(life(&g), vec![40, 38, 34, 38]);
}

#[test]
fn blood_divination_sacrifices_a_creature_and_draws_three() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let bd = hand(&mut g, 0, "Blood Divination");
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastWith(bd, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);
}

#[test]
fn grasp_of_darkness_kills_a_four_toughness_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let gr = hand(&mut g, 0, "Grasp of Darkness");
    cast_with(&mut g, gr, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn festering_gulch_pings_a_far_opponent_at_four_seats() {
    let mut g = multi(4);
    let l = play_land(&mut g, 0, "Festering Gulch", |g: &Game| {
        assert!(!can(g, Action::Target(Target::Player(0))), "an opponent");
        Action::Target(Target::Player(2))
    });
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.obj(l).tapped);
}

#[test]
fn sultai_ascendancy_surveils_two_in_your_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Sultai Ascendancy");
    top(&mut g, 0, "Grizzly Bears");
    top(&mut g, 0, "Grizzly Bears");
    top(&mut g, 1, "Grizzly Bears");
    advance_yes(&mut g, |g| (g.turn, g.step) == (5, Step::Main1));
    assert_eq!(in_graveyard(&g, 0, "Grizzly Bears"), 2);
    assert_eq!(in_graveyard(&g, 1, "Grizzly Bears"), 0, "your upkeep only");
}

#[test]
fn refocus_untaps_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let r = hand(&mut g, 0, "Refocus");
    let n = hand_len(&g, 0);
    cast_with(&mut g, r, pick(t(b)));
    assert!(!g.obj(b).tapped);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn crushing_disappointment_drains_every_player_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Crushing Disappointment");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![38, 38, 38, 38]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0] + 1, n[1], n[2], n[3]]);
}

#[test]
fn obliterating_bolt_exiles_what_it_kills() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Obliterating Bolt");
    cast_with(&mut g, o, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Exile);
}

/// `advance`, answering everything that isn't priority, attacks or blocks with `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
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

fn after_end_step(g: &Game) -> bool {
    g.step == Step::End
        && g.items.is_empty()
        && g.triggered.is_empty()
        && matches!(g.pending, Pending::Priority(_))
}

#[test]
fn hyrax_tower_scout_untaps_any_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let h = hand(&mut g, 0, "Hyrax Tower Scout");
    cast_with(&mut g, h, pick(t(b)));
    assert!(!g.obj(b).tapped);
}

#[test]
fn breaching_hippocamp_untaps_another_creature_of_yours() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let h = hand(&mut g, 0, "Breaching Hippocamp");
    act(&mut g, Action::Cast(h));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&b) && !o.contains(&theirs) && !o.contains(&h));
        Action::Target(Target::Object(b))
    });
    assert!(!g.obj(b).tapped);
}

#[test]
fn utopia_tree_and_abzan_banner_make_mana_and_the_banner_draws() {
    let mut g = game2();
    let tree = put(&mut g, 0, "Utopia Tree");
    let banner = put(&mut g, 0, "Abzan Banner");
    assert!(g.def_of(tree).mana.is_some() && g.def_of(banner).mana.is_some());
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(banner, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(banner).zone, Zone::Graveyard);
}

#[test]
fn boltwing_marauder_pumps_a_target_when_another_creature_enters() {
    let mut g = game2();
    let m = put(&mut g, 0, "Boltwing Marauder");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(t(m)));
    assert_eq!(pt(&g, m), (7, 4));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, m), (5, 4));
}

#[test]
fn astarion_feeds_on_a_far_opponent_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Astarion, the Decadent");
    let c = hand(&mut g, 0, "Crushing Disappointment");
    cast_with(&mut g, c, first);
    advance_with(&mut g, after_end_step, mode_then(0, pl(2)));
    assert_eq!(life(&g), vec![38, 38, 36, 38]);
}

#[test]
fn astarion_friends_gains_the_life_gained_this_turn() {
    let mut g = game2();
    put(&mut g, 0, "Astarion, the Decadent");
    put(&mut g, 0, "Lifegift");
    play_land(&mut g, 0, "Forest", yes_or_first);
    assert_eq!(life(&g), vec![41, 40]);
    advance_with(&mut g, after_end_step, mode_then(1, vec![]));
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn braulios_counts_lands_and_puts_one_in_when_attacking() {
    let mut g = game2();
    let b = put(&mut g, 0, "Braulios of Pheres Band");
    assert_eq!(pt(&g, b), (25, 25));
    hand(&mut g, 0, "Forest");
    attack(&mut g, &[(b, 1)], yes_or_first);
    assert_eq!(pt(&g, b), (26, 26));
}

#[test]
fn fume_spitter_puts_a_minus_counter() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fume Spitter");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(pt(&g, b), (1, 1));
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
}

#[test]
fn unspeakable_symbol_pays_three_life_for_a_counter() {
    let mut g = game2();
    let u = put(&mut g, 0, "Unspeakable Symbol");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(u, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(life(&g), vec![37, 40]);
    assert_eq!(counters(&g, b), 1);
}

#[test]
fn undying_evil_returns_the_creature_with_a_counter() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Undying Evil");
    cast_with(&mut g, u, pick(t(b)));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(t(b)));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1, "returned");
    assert_eq!(counters(&g, back[0]), 1);
}

#[test]
fn zo_zu_punishes_whoever_plays_a_land_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Zo-Zu the Punisher");
    play_land(&mut g, 0, "Forest", first);
    assert_eq!(life(&g), vec![38, 40, 40, 40]);
    turn_of(&mut g, 5, 2);
    play_land(&mut g, 2, "Forest", first);
    assert_eq!(life(&g), vec![38, 40, 38, 40]);
}

#[test]
fn herald_of_kozilek_is_colorless_and_discounts_colorless_spells() {
    let mut g = game2();
    let h = put(&mut g, 0, "Herald of Kozilek");
    assert_eq!(g.def_of(h).colors, [false; 5]);
    let ring = hand(&mut g, 0, "Sol Ring");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    assert!(can(&g, Action::Cast(ring)), "{{1}} less: free");
    assert!(!can(&g, Action::Cast(bears)));
}

#[test]
fn doctor_doom_wins_when_the_last_card_is_drawn() {
    let mut g = game2();
    let d = put(&mut g, 0, "Doctor Doom, Unrivaled");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 40]);
    assert!(!g.players[1].lost);
    g.objects[d.0 as usize].tapped = false;
    let keep = g.players[0].library.pop().expect("a card");
    g.players[0].library.clear();
    g.players[0].library.push(keep);
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert!(g.players[1].lost, "you win");
}

#[test]
fn grim_affliction_puts_a_counter_then_proliferates() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let gr = hand(&mut g, 0, "Grim Affliction");
    act(&mut g, Action::Cast(gr));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return Action::Target(Target::Object(b));
        }
        asked = true;
        let l = g.legal_actions();
        if l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else {
            yes_or_first(g)
        }
    });
    assert!(asked, "proliferate asks");
    assert_eq!(g.obj(b).zone, Zone::Graveyard, "two -1/-1 counters");
}

#[test]
fn bladestitched_skaab_gives_other_zombies_power() {
    let mut g = game2();
    let s = put(&mut g, 0, "Bladestitched Skaab");
    let z = put(&mut g, 0, "Gravedigger");
    let theirs = put(&mut g, 1, "Gravedigger");
    assert_eq!(pt(&g, z), (3, 2));
    assert_eq!(pt(&g, theirs), (2, 2));
    assert_eq!(pt(&g, s), (2, 3));
}

#[test]
fn rangers_path_fetches_two_forests_tapped() {
    let mut g = game2();
    top(&mut g, 0, "Forest");
    top(&mut g, 0, "Forest");
    let before = named(&g, 0, "Forest");
    let r = hand(&mut g, 0, "Ranger's Path");
    cast_with(&mut g, r, first);
    let new: Vec<ObjId> = named(&g, 0, "Forest")
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect();
    assert_eq!(new.len(), 2);
    assert!(new.iter().all(|&f| g.obj(f).tapped));
}

#[test]
fn princess_irulan_punishes_a_far_opponents_second_draw_at_four_seats() {
    let mut g = multi(4);
    let i = put(&mut g, 0, "Princess Irulan Corrino");
    let n = hand_len(&g, 2);
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, |g: &Game| {
        if can(g, Action::Target(Target::Player(2))) {
            assert!(!can(g, Action::Target(Target::Player(0))), "an opponent");
            Action::Target(Target::Player(2))
        } else {
            first(g)
        }
    });
    assert_eq!(hand_len(&g, 2), n + 2);
    // Your second card: +2. Seat 2's second card: -2 for seat 2 only.
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn hearthborn_battler_pings_a_far_opponent_on_any_second_spell_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Hearthborn Battler");
    let (a, b) = (hand(&mut g, 0, "Shock"), hand(&mut g, 0, "Shock"));
    cast_with(&mut g, a, pick(pl(1)));
    assert_eq!(life(&g), vec![40, 38, 40, 40]);
    act(&mut g, Action::Cast(b));
    let mut k = 0;
    run(&mut g, |g: &Game| {
        k += 1;
        if k == 1 {
            Action::Target(Target::Player(1))
        } else {
            assert!(!can(g, Action::Target(Target::Player(0))), "an opponent");
            Action::Target(Target::Player(2))
        }
    });
    assert_eq!(life(&g), vec![40, 36, 38, 40]);
}

#[test]
fn ruthless_lawbringer_sacrifices_to_destroy_a_nonland_permanent() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let l = hand(&mut g, 0, "Ruthless Lawbringer");
    act(&mut g, Action::Cast(l));
    run(&mut g, |g: &Game| {
        let a = g.legal_actions();
        if a.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else if a.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
}

#[test]
fn basim_draws_once_a_turn_for_historic_spells_and_grows_on_hits() {
    let mut g = game2();
    let b = put(&mut g, 0, "Basim Ibn Ishaq");
    let (r, m) = (hand(&mut g, 0, "Sol Ring"), hand(&mut g, 0, "Mind Stone"));
    let n = hand_len(&g, 0);
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), n);
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
    cast_with(&mut g, m, first);
    assert_eq!(hand_len(&g, 0), n - 1, "once each turn");
    attack(&mut g, &[(b, 1)], first);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(counters(&g, b), 1);
}

#[test]
fn basim_grows_when_it_hits_a_far_opponent_at_four_seats() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Basim Ibn Ishaq");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(b, 2), (bears, 1)], first);
    assert_eq!(
        life(&g),
        vec![40, 38, 38, 40],
        "Basim hit seat 2, the bears seat 1"
    );
    assert_eq!(counters(&g, b), 1, "one counter, on Basim, for its own hit");
    assert_eq!(counters(&g, bears), 0);
}

#[test]
fn buried_treasure_discovers_five_from_the_graveyard() {
    let mut g = game2();
    let bt = graveyard(&mut g, 0, "Buried Treasure");
    let bears = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(bt, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bt).zone, Zone::Exile);
    assert_ne!(g.obj(bears).zone, Zone::Library);
}

#[test]
fn bombadils_song_pumps_and_grants_hexproof() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Bombadil's Song");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&theirs), "yours");
            Action::Target(Target::Object(b))
        } else {
            first(g)
        }
    });
    assert_eq!(pt(&g, b), (3, 3));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn generous_pup_shares_counters_once_each_turn() {
    let mut g = game2();
    let p = put(&mut g, 0, "Generous Pup");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let u = put(&mut g, 0, "Unspeakable Symbol");
    act(&mut g, Action::Activate(u, 0));
    run(&mut g, pick(t(p)));
    assert_eq!(
        (counters(&g, p), counters(&g, b), counters(&g, theirs)),
        (1, 1, 0)
    );
    act(&mut g, Action::Activate(u, 0));
    run(&mut g, pick(t(p)));
    assert_eq!((counters(&g, p), counters(&g, b)), (2, 1), "only once each turn");
}

#[test]
fn nut_collector_makes_squirrels_that_grow_with_threshold() {
    let mut g = game2();
    put(&mut g, 0, "Nut Collector");
    advance_yes(&mut g, |g| (g.turn, g.step) == (5, Step::Main1));
    let sq = tokens(&g, 0, "Squirrel");
    assert_eq!(sq.len(), 1);
    assert_eq!(pt(&g, sq[0]), (1, 1));
    for _ in 0..7 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!(pt(&g, sq[0]), (3, 3));
}

#[test]
fn civic_saber_counts_the_equipped_creatures_colors() {
    let mut g = game2();
    let s = put(&mut g, 0, "Civic Saber");
    let m = put(&mut g, 0, "Boros Guildmage");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(t(m)));
    assert_eq!(pt(&g, m), (4, 2));
}

#[test]
fn hearthborn_battler_triggers_on_an_opponents_second_spell_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Hearthborn Battler");
    turn_of(&mut g, 5, 2);
    let (a, b) = (hand(&mut g, 2, "Shock"), hand(&mut g, 2, "Shock"));
    cast_with(&mut g, a, pick(pl(1)));
    assert_eq!(life(&g), vec![40, 38, 40, 40]);
    act(&mut g, Action::Cast(b));
    let mut k = 0;
    run(&mut g, |g: &Game| {
        k += 1;
        if k == 1 {
            Action::Target(Target::Player(1))
        } else {
            assert!(
                !can(g, Action::Target(Target::Player(0))),
                "an opponent of the Battler's controller"
            );
            Action::Target(Target::Player(3))
        }
    });
    assert_eq!(life(&g), vec![40, 36, 40, 38]);
}

#[test]
fn ingris_attackers_ping_each_opponent_and_cadets_get_haste_at_four_seats() {
    let mut g = multi(4);
    let i = put(&mut g, 0, "Ingris Stingerquill");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    let c = tokens(&g, 0, "Cadet");
    assert_eq!(c.len(), 1);
    assert!(g.keywords(c[0]).has(Keywords::HASTE));
    attack(&mut g, &[(b, 2)], first);
    // One ping from the Bears to each opponent, then 2 combat damage to seat 2.
    assert_eq!(life(&g), vec![40, 39, 37, 39]);
}

#[test]
fn crumbling_ashes_destroys_a_withered_creature_in_your_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Crumbling Ashes");
    let f = put(&mut g, 0, "Fume Spitter");
    let theirs = put(&mut g, 1, "Shivan Dragon");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(t(theirs)));
    let clean = put(&mut g, 1, "Grizzly Bears");
    advance_with(
        &mut g,
        |g| (g.turn, g.step) == (5, Step::Main1),
        |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                assert!(!object_targets(g).contains(&clean), "only with a -1/-1 counter");
                Action::Target(Target::Object(theirs))
            } else {
                first(g)
            }
        },
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn mabel_removes_up_to_three_counters() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 3;
    let m = hand(&mut g, 0, "Mabel, Bitter Recluse");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&m), "another");
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(counters(&g, b), 0);
}

#[test]
fn long_lost_lances_gives_first_strike_and_vigilance_on_your_turn() {
    let mut g = game2();
    let l = put(&mut g, 0, "Long-Lost Lances");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(pt(&g, b), (4, 2));
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE) && g.keywords(b).has(Keywords::VIGILANCE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::FIRST_STRIKE), "your turn only");
    assert_eq!(pt(&g, b), (4, 2));
}

#[test]
fn perilous_forays_sacrifices_a_creature_for_a_tapped_land() {
    let mut g = game2();
    let p = put(&mut g, 0, "Perilous Forays");
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = top(&mut g, 0, "Forest");
    act(&mut g, Action::ActivateWith(p, 0, b));
    run(&mut g, |g: &Game| {
        if can(g, Action::Pick(f)) {
            Action::Pick(f)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(g.obj(f).tapped);
}

#[test]
fn every_lane_w5_b_card_is_supported() {
    // Parked, one line per card (lane B's half: list names 1-100):
    // Lukka, Coppercoat Outcast: [needs:zone-cast] exiled creature cards castable while you control a Lukka; also reveal until a creature card with greater mana value
    // Enlightened Confidant: [needs:branch][needs:count] surveil 1, then take the card back if it was binned and its mana value is at most the life gained this turn
    // Beacon of Immortality: [needs:count] double target player's life total
    // Bilbo's Ring: [needs:other] equip only to a Halfling for {1}; "during your turn" hexproof and can't be blocked on the equipped creature
    // Words of Wilding: [needs:token=2/2 green Bear][needs:other] the next draw this turn replaced by a token (only Words of War's damage version exists)
    // Transmogrify: [needs:other] the exiled creature's controller reveals until a creature card and puts it onto the battlefield, then shuffles the rest in
    // Quest for Renewal: [needs:keyword-trigger][needs:counters] a creature you control becomes tapped; untap during each other player's untap step at four quest counters
    // Emeritus of Woe // Demonic Tutor: [needs:count] becomes prepared if two or more creatures died this turn
    // Mikey & Don, Party Planners: [needs:zone-cast] cast Mutant, Ninja or Turtle spells from the top of your library, with an extra +1/+1 counter
    // Liliana the Repentant: [needs:keyword-trigger] another creature or planeswalker you control enters; exhaust reanimating a creature or planeswalker card
    // Archangel of Wrath: [needs:cost] kicker {B} and/or {R}, kicked once or twice
    // Drivnod, Carnage Dominus: [needs:choice] exile three creature cards from your graveyard as a cost; death-trigger doubling
    // Marina Vendrell's Grimoire: [needs:other] don't lose for 0 life; draw on life gained and discard on life lost, then lose with an empty hand
    // The Astonishing Ant-Man: [needs:counters] remove any number of +1/+1 counters as a cost, tokens equal to that many (no 1/1 green Insect token either)
    // Obelisk Spider: [needs:keyword-trigger] you put one or more -1/-1 counters on a creature; combat damage to a creature puts a -1/-1 counter on it
    // Teferi, Hero of Dominaria: [needs:other] untap up to two lands at the next end step; third from the top; draw-trigger emblem
    // Kuja, Genome Sorcerer // Trance Kuja, Fate Defied: [needs:token=0/1 black Wizard, tapped, "Whenever you cast a noncreature spell, this token deals 1 damage to each opponent."][needs:count] transform at four Wizards
    // Court of Cunning: [needs:multiplayer][needs:branch] any number of target players mill two, ten if you're the monarch
    // Rodolf Duskbringer: [needs:count] reflexive pay {1}{W/B}, reanimate with mana value at most the life gained this turn
    // Wrenn and Six: [needs:zone-cast] emblem granting retrace to instants and sorceries in your graveyard
    // Copperhorn Scout: [needs:other] untap each OTHER creature you control (only an all-creatures untap exists)
    // Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight: [needs:cost] convoke for creature spells; transform by paying {B} at first main
    // Pawpatch Recruit: [needs:copy] offspring; trigger: a creature you control becomes the target of an opponent's spell or ability, other-than-that-creature target
    // Blossoming Tortoise: [needs:cost] activated abilities of lands you control cost {1} less
    // April O'Neil, Human Element: [needs:keyword-trigger] any player casts an artifact, instant or sorcery spell
    // Wriggling Grub: [needs:token=1/1 black and green Worm]
    // Double Major: [needs:copy] copy a creature spell you control, not legendary
    // Lady Octopus, Inspired Inventor: [needs:zone-cast][needs:counters] free artifact spell with mana value at most its ingenuity counters
    // The Ring Goes South: [needs:count] reveal until X land cards, X the legendary creatures you control
    // Geometer's Arthropod: [needs:count] look at the top X, X of the cast spell
    // Gathering Place: [needs:other] {G} or {W} only if it entered this turn or you control a basic land
    // Unctus, Grand Metatect: [needs:other] grants a becomes-tapped loot trigger to other blue creatures; becomes a blue artifact
    // Kibo, Uktabi Prince: [needs:token=colorless artifact Banana, "{T}, Sacrifice this token: Add {R} or {G}. You gain 2 life."][needs:multiplayer] each player creates one
    // Toph, Greatest Earthbender: [needs:count] earthbend X, X the mana spent to cast it
    // Fear of Missing Out: [needs:count] delirium attack trigger, first time each turn, extra combat
    // Rottenmouth Viper: [needs:cost][needs:counters] sacrifice any number of nonland permanents for {1} less each; blight counters
    // Panoptic Mirror: [needs:copy] imprint an instant or sorcery, copy and cast it each upkeep
    // The Ghoul, Gunslinger: [needs:counters] rad counters on target player, Treasure if that player is you
    // Famished Worldsire: [needs:counters] devour land 3
    // Withering Boon: [needs:cost] additional cost: pay 3 life
    // Festergloom: [needs:other] nonblack creatures get -1/-1 until end of turn (no "not this color" group)
    // Desert Were-Worm: [needs:keyword-trigger] attack with total power 12 or greater for the first time each turn, untap attackers, extra combat
    // Champion of the Path: [needs:other] another Elemental enters: it deals damage equal to its power (behold and exile exists)
    // Winota, Joiner of Forces: [needs:choice] a Human from the top six onto the battlefield tapped and attacking (whom it attacks at 3+ seats)
    // Koth, the Geomancer: [needs:branch] if that land is a Mountain, add {R}
    // Archpriest of Shadows: [needs:keyword-trigger] backup 1
    // Anger of the Gods: [needs:other] exile instead of dying for every creature dealt damage (only one-slot ExileIfDiesThisTurn)
    // Fires of Invention: [needs:zone-cast] free casts up to lands' count; two spells a turn, your turn only
    // Joshua, Phoenix's Dominant // Phoenix, Warden of Fire: [needs:count] discard up to two, draw that many; transform
    // Antiquities on the Loose: [needs:branch] +1/+1 counters if cast from anywhere other than your hand (2/2 red and white Spirit exists)
    // Old-Growth Troll: [needs:other] returns as an Aura enchanting a Forest
    // Omnath, Locus of Creation: [needs:count] landfall by how many times it has resolved this turn
    // Nibelheim Aflame: [needs:branch] if cast from a graveyard, discard your hand and draw four
    // Swashbuckler Extraordinaire: [needs:count] sacrifice one or more Treasures, up to that many targets
    // Atraxa, Grand Unifier: [needs:choice] one card of each card type from the top ten
    // Brighthearth Banneret: [needs:cost] Elemental and Warrior spells cost {1} less; reinforce
    // Warren Instigator: [needs:other] trigger: deals damage to an opponent (any damage), then a Goblin from hand
    // Bristlebane Battler: [needs:counters] enters with five -1/-1 counters; remove one when another creature enters
    // Gandalf, Goblins' Bane // Flameshape: [needs:zone-cast] Flameshape's face-down exiled cards playable while you control a Wizard
    // Jeweled Amulet: [needs:other] remembers the mana type spent
    // Golbez, Crystal Collector: [needs:count] if eight or more artifacts, each opponent loses life equal to the returned card's power
    // Submerge: [needs:cost] free if an opponent controls a Forest and you control an Island
    // Karn, Scion of Urza: [needs:choice][needs:counters] an opponent chooses the card; silver counters
    // Thorin, Mountain-king: [needs:other] attach any number of Equipment, reflexive on attaching
    // Yorion, Sky Nomad: [needs:other] companion; blink any number of your nonland permanents until the next end step
    // Charred Foyer // Warped Space: [needs:other] Room (door halves)
    // Strangleroot Geist: already supported (keywords only), no script needed
    for name in bolt_cards::scripts::W5_B_SCRIPTED {
        supported(name);
    }
}
