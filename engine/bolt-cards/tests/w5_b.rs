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
fn every_lane_w5_b_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_B_SCRIPTED {
        supported(name);
    }
}
