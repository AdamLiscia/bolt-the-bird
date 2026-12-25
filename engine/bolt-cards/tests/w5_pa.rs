//! Cards push 5, lane PA: Commander precon cards (src/scripts/w5_pa.rs). Helpers from handoff/push4/test_helpers.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

#[test]
fn stitch_together_returns_to_hand_or_with_threshold_to_the_battlefield() {
    for threshold in [false, true] {
        let mut g = game2();
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let filler = if threshold { 6 } else { 5 };
        for _ in 0..filler {
            graveyard(&mut g, 0, "Plains");
        }
        let c = hand(&mut g, 0, "Stitch Together");
        cast_with(&mut g, c, pick(vec![obj(angel)]));
        // Seven cards with the angel (and the spell's not there yet as it resolves).
        let want = if threshold { Zone::Battlefield } else { Zone::Hand };
        assert_eq!(zone(&g, angel), want, "threshold {threshold}");
        if threshold {
            assert_eq!(g.obj(angel).controller, 0);
        }
    }
}

#[test]
fn overseer_of_the_damned_may_destroy_and_makes_zombies_for_opponents_nontoken_deaths() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Llanowar Elves");
    let mine = put(&mut g, 0, "Memnite");
    let c = hand(&mut g, 0, "Overseer of the Damned");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(theirs))) {
            Action::Target(obj(theirs))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(
        zone(&g, theirs),
        Zone::Graveyard,
        "the may destroy, at a non-adjacent opponent"
    );
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1, "seat 2's nontoken creature died");
    assert!(g.obj(z[0]).tapped);
    assert!(g.def_of(z[0]).colors[2] && g.power(z[0]) == 2 && g.toughness(z[0]) == 2);
    // Your own creature dying makes nothing.
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(mine)]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "own creature");
    // An opponent's token dying makes nothing either; their nontoken creature does.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let tok = z[0];
    g.objects[tok.0 as usize].controller = 3;
    cast_with(&mut g, bolt, pick(vec![obj(tok)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0, "the stolen token died");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(other)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "seat 2's elves");
    assert!(tokens(&g, 1, "Zombie").is_empty() && tokens(&g, 2, "Zombie").is_empty());
}

#[test]
fn overseer_of_the_damned_destroy_is_optional() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Overseer of the Damned");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            asked = true;
            Action::No
        } else if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else {
            l[0]
        }
    });
    assert!(asked, "the destroy is a may");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn devastation_tide_bounces_every_nonland_permanent() {
    let mut g = game_n(3);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let land = g.permanents(1).find(|&x| g.def_of(x).types.land).unwrap();
    let c = hand(&mut g, 0, "Devastation Tide");
    cast_with(&mut g, c, first);
    assert_eq!(
        [zone(&g, bears), zone(&g, ring), zone(&g, land)],
        [Zone::Hand, Zone::Hand, Zone::Battlefield]
    );
    assert_eq!(g.obj(bears).controller, 2, "to its owner's hand");
}

#[test]
fn devastation_tide_has_miracle() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = top(&mut g, 0, "Devastation Tide");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(g.decision, Some(Decision::LpNsMiracleReveal { card: c }));
    act(&mut g, Action::Yes);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::CastAlternative(c));
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 2, "{{1}}{{U}}");
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn clouds_limit_break_cross_slash_takes_only_a_tapped_creature() {
    let mut g = game2();
    let up = put(&mut g, 1, "Grizzly Bears");
    let down = put(&mut g, 1, "Serra Angel");
    tap(&mut g, down);
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&down) && !offered.contains(&up));
    act(&mut g, Action::Target(obj(down)));
    settle(&mut g);
    assert_eq!(
        [zone(&g, up), zone(&g, down)],
        [Zone::Battlefield, Zone::Graveyard]
    );
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 2, "{{1}}{{W}} + {{0}}");
}

#[test]
fn clouds_limit_break_blade_beam_one_tapped_creature_per_controller() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Serra Angel");
    let x = put(&mut g, 3, "Llanowar Elves");
    let untapped = put(&mut g, 1, "Memnite");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for id in [a, b, x, mine] {
        tap(&mut g, id);
    }
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&untapped));
    act(&mut g, Action::Target(obj(a)));
    let next = object_targets(&g);
    assert!(!next.contains(&b), "seat 2 already has a target");
    assert!(next.contains(&x) && next.contains(&mine));
    act(&mut g, Action::Target(obj(x)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        [
            zone(&g, a),
            zone(&g, b),
            zone(&g, x),
            zone(&g, untapped),
            zone(&g, mine)
        ],
        [
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Battlefield
        ]
    );
}

#[test]
fn clouds_limit_break_omnislash_destroys_every_tapped_creature() {
    let mut g = multi(3);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let up = put(&mut g, 2, "Memnite");
    for id in [a, b, mine] {
        tap(&mut g, id);
    }
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(
        [zone(&g, a), zone(&g, b), zone(&g, mine), zone(&g, up)],
        [
            Zone::Graveyard,
            Zone::Graveyard,
            Zone::Graveyard,
            Zone::Battlefield
        ]
    );
}

#[test]
fn phantom_nantuko_prevents_damage_by_losing_a_counter_and_grows_by_tapping() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Phantom Nantuko");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.obj(c).counters, 2);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(
        (g.obj(c).counters, g.obj(c).damage),
        (1, 0),
        "prevented, one counter off"
    );
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "summoning sick"
    );
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(c).counters, 2);
}

// ---- Round 2 ----

#[test]
fn drana_shrinks_the_target_by_x_and_grows_by_x() {
    let mut g = game2();
    let drana = put(&mut g, 0, "Drana, Kalastria Bloodchief");
    let angel = put(&mut g, 1, "Serra Angel");
    act(
        &mut g,
        Action::ActivateX {
            id: drana,
            n: 0,
            victim: None,
            x: 3,
        },
    );
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 1));
    assert_eq!((g.power(drana), g.toughness(drana)), (7, 4));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.toughness(angel), 4, "until end of turn");
    assert_eq!(g.power(drana), 4);
}

#[test]
fn bloodspore_thrinax_devours_and_feeds_the_next_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Memnite");
    let b = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Bloodspore Thrinax");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!([zone(&g, a), zone(&g, b)], [Zone::Graveyard, Zone::Graveyard]);
    assert_eq!(g.obj(c).counters, 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(bears).counters, 2, "X = Thrinax's counters");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn kaseto_makes_a_creature_unblockable_and_a_snake_bigger() {
    let mut g = game2();
    let kaseto = put(&mut g, 0, "Kaseto, Orochi Archmage");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(kaseto, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.power(bears), 2, "not a Snake");
    act(&mut g, Action::Activate(kaseto, 0));
    run(&mut g, pick(vec![obj(kaseto)]));
    assert!(g.keywords(kaseto).has(Keywords::UNBLOCKABLE));
    assert_eq!(
        (g.power(kaseto), g.toughness(kaseto)),
        (4, 4),
        "Kaseto is a Snake"
    );
}

#[test]
fn novijen_counts_every_creature_that_entered_this_turn() {
    let mut g = game2();
    let novijen = put(&mut g, 0, "Novijen, Heart of Progress");
    let old = put(&mut g, 0, "Grizzly Bears");
    let mine = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, mine, first);
    let theirs = hand(&mut g, 1, "Llanowar Elves");
    g.move_card(theirs, Zone::Battlefield);
    let n = g.def_of(novijen).activated.len() - 1;
    act(&mut g, Action::Activate(novijen, n));
    settle(&mut g);
    assert_eq!(
        [g.obj(old).counters, g.obj(mine).counters, g.obj(theirs).counters],
        [0, 1, 1]
    );
}

#[test]
fn loaming_shaman_shuffles_the_targeted_players_chosen_cards() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 2, "Serra Angel")).collect();
    let other = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Loaming Shaman");
    act(&mut g, Action::Cast(c));
    let mut picks = vec![Target::Player(2), obj(cards[0]), obj(cards[1])];
    picks.reverse();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Some(t) = picks.last().copied() {
            if l.contains(&Action::Target(t)) {
                picks.pop();
                return Action::Target(t);
            }
        }
        assert!(
            !l.contains(&Action::Target(obj(other))),
            "only seat 2's graveyard"
        );
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(
        [
            zone(&g, cards[0]),
            zone(&g, cards[1]),
            zone(&g, cards[2]),
            zone(&g, other)
        ],
        [Zone::Library, Zone::Library, Zone::Graveyard, Zone::Graveyard]
    );
    assert!(g.players[2].library.contains(&cards[0]));
}

#[test]
fn victorys_herald_gives_every_attacker_flying_and_lifelink() {
    let mut g = game2();
    let herald = put(&mut g, 0, "Victory's Herald");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Memnite");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(herald));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    for x in [herald, bears] {
        assert!(g.keywords(x).has(Keywords::FLYING) && g.keywords(x).has(Keywords::LIFELINK));
    }
    assert!(!g.keywords(home).has(Keywords::LIFELINK), "not attacking");
}

#[test]
fn hamletback_goliath_may_grow_by_any_entering_creatures_power() {
    for yes in [true, false] {
        let mut g = game2();
        let goliath = put(&mut g, 0, "Hamletback Goliath");
        g.objects[goliath.0 as usize].controller = 0;
        let angel = hand(&mut g, 1, "Serra Angel");
        g.move_card(angel, Zone::Battlefield);
        let mut asked = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                asked = true;
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            } else {
                l[0]
            }
        });
        assert!(asked, "a may");
        assert_eq!(
            g.obj(goliath).counters,
            if yes { 4 } else { 0 },
            "an opponent's creature too"
        );
    }
}

#[test]
fn sublime_exhalation_costs_one_less_per_opponent() {
    let mut g = game_with(4, 1);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Memnite");
    let c = hand(&mut g, 0, "Sublime Exhalation");
    cast_with(&mut g, c, first);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 4, "{{6}}{{W}} less three");
    assert_eq!(
        [zone(&g, bears), zone(&g, mine)],
        [Zone::Graveyard, Zone::Graveyard]
    );
}

#[test]
fn clan_defiance_can_choose_all_three_modes() {
    let mut g = multi(4);
    let flier = put(&mut g, 1, "Serra Angel");
    let ground = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Clan Defiance");
    act(&mut g, Action::CastModal(c, 6)); // modes 0, 1 and 2
    act(&mut g, Action::Amount(2));
    assert!(
        !object_targets(&g).contains(&ground),
        "the first slot needs flying"
    );
    act(&mut g, Action::Target(obj(flier)));
    assert!(!object_targets(&g).contains(&flier), "the second needs no flying");
    act(&mut g, Action::Target(obj(ground)));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(g.obj(flier).damage, 2);
    assert_eq!(zone(&g, ground), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn realm_seekers_enters_with_every_hand_and_trades_a_counter_for_a_land() {
    let mut g = game2();
    let total = g.players[0].hand.len() + g.players[1].hand.len();
    let c = hand(&mut g, 0, "Realm Seekers");
    cast_with(&mut g, c, first);
    assert_eq!(
        g.obj(c).counters as usize,
        total,
        "cast from hand, so not counted"
    );
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, first);
    assert_eq!(g.obj(c).counters as usize, total - 1);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn consuming_vapors_makes_the_target_sacrifice_and_rebounds() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Consuming Vapors");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(life(&g)[0], 44, "the angel's toughness");
    assert_eq!(zone(&g, c), Zone::Exile, "rebound");
}

#[test]
fn heliods_intervention_destroys_x_or_gains_twice_x() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let other = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Heliod's Intervention");
    act(&mut g, Action::CastModal(c, 0));
    act(&mut g, Action::Amount(1));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(
        [zone(&g, ring), zone(&g, other)],
        [Zone::Graveyard, Zone::Battlefield]
    );
    let c = hand(&mut g, 0, "Heliod's Intervention");
    act(&mut g, Action::CastModal(c, 1));
    act(&mut g, Action::Amount(3));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 46]);
}

// ---- Round 3 ----

#[test]
fn day_of_destiny_pumps_only_your_legendary_creatures() {
    let mut g = game2();
    let legend = put(&mut g, 0, "Kaseto, Orochi Archmage");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Drana, Kalastria Bloodchief");
    put(&mut g, 0, "Day of Destiny");
    assert_eq!((g.power(legend), g.toughness(legend)), (4, 4));
    assert_eq!(g.power(plain), 2);
    assert_eq!(g.power(theirs), 4);
}

#[test]
fn vengeful_dead_drains_each_opponent_for_any_zombie_dying() {
    let mut g = multi(4);
    let dead = put(&mut g, 0, "Vengeful Dead");
    let other = put(&mut g, 2, "Vengeful Dead");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(bears)]));
    assert_eq!(life(&g), vec![40, 40, 40, 40], "not a Zombie");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(other)]));
    // Both Vengeful Deads see seat 2's Zombie die: seat 0's hits seats 1-3, seat 2's own hits 0, 1, 3.
    assert_eq!(life(&g), vec![39, 38, 39, 38]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(dead)]));
    assert_eq!(life(&g), vec![39, 37, 38, 37], "itself");
}

#[test]
fn mindless_automaton_grows_by_discarding_and_draws_for_two_counters() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mindless Automaton");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).counters, 2);
    let junk = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(m, 0, junk));
    settle(&mut g);
    assert_eq!(zone(&g, junk), Zone::Graveyard);
    assert_eq!(g.obj(m).counters, 3);
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(m, 1));
    settle(&mut g);
    assert_eq!(g.obj(m).counters, 1);
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 1)),
        "needs two counters"
    );
}

#[test]
fn thunderwolf_cavalry_counters_each_other_creature_you_control() {
    let mut g = game2();
    let cav = put(&mut g, 0, "Thunderwolf Cavalry");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Memnite");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(cav));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 36);
    assert_eq!(
        [g.obj(cav).counters, g.obj(bears).counters, g.obj(theirs).counters],
        [0, 1, 0]
    );
}

#[test]
fn world_shaper_may_mill_and_returns_lands_when_it_dies() {
    let mut g = game2();
    let ws = put(&mut g, 0, "World Shaper");
    let land = graveyard(&mut g, 0, "Forest");
    let spell = graveyard(&mut g, 0, "Lightning Bolt");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let bolt2 = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt2, pick(vec![obj(ws)]));
    assert_eq!(zone(&g, ws), Zone::Graveyard);
    assert_eq!(
        [zone(&g, land), zone(&g, spell)],
        [Zone::Battlefield, Zone::Graveyard]
    );
    assert!(g.obj(land).tapped);
    let _ = bolt;
    // The attack trigger asks.
    let mut g = game2();
    let ws = put(&mut g, 0, "World Shaper");
    let lib = g.players[0].library.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(ws));
    act(&mut g, Action::FinishAttacks);
    let mut asked = false;
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            asked = true;
            Action::Yes
        } else {
            first(g)
        }
    });
    assert!(asked);
    assert_eq!(g.players[0].library.len(), lib - 3);
}

// ---- Round 4 ----

#[test]
fn weatherlight_crews_and_digs_for_a_historic_card() {
    let mut g = game2();
    let wl = put(&mut g, 0, "Weatherlight");
    let angel = put(&mut g, 0, "Serra Angel");
    let ring = top(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(wl, 0, angel));
    run(&mut g, first);
    assert!(g.obj(angel).tapped, "crewed by the angel, the player's choice");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(wl));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(0)) || g.step == Step::Main2
    });
    assert!(
        g.legal_actions().contains(&Action::Pick(ring)),
        "a historic card is offered"
    );
    act(&mut g, Action::Pick(ring));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 36);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn scepter_of_celebration_makes_a_citizen_per_combat_damage() {
    let mut g = game2();
    let scepter = put(&mut g, 0, "Scepter of Celebration");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(scepter, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    let citizens = tokens(&g, 0, "Citizen");
    assert_eq!(citizens.len(), 4);
    let colors = g.def_of(citizens[0]).colors;
    assert!(colors[0] && colors[4] && g.power(citizens[0]) == 1);
}

#[test]
fn burakos_fills_one_party_slot_and_drains_the_defending_player() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Burakos, Party Leader");
    put(&mut g, 0, "Kaseto, Orochi Archmage"); // a Wizard
    let def = g.def_of(b);
    for sub in ["Orc", "Cleric", "Rogue", "Warrior", "Wizard"] {
        assert!(def.subtypes.iter().any(|s| s == sub), "{sub}");
    }
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    // Burakos and Kaseto: two members (one creature fills one role).
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn wingspan_mentor_gives_a_flying_counter_and_grows_fliers() {
    let mut g = game2();
    let human = put(&mut g, 0, "Wingspan Mentor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Wingspan Mentor");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        if offered.contains(&bears) {
            Action::Target(obj(bears))
        } else {
            first(g)
        }
    });
    assert!(!offered.contains(&human), "non-Human only");
    assert!(g.keywords(bears).has(Keywords::FLYING));
    act(&mut g, Action::Activate(human, 0));
    settle(&mut g);
    assert_eq!(
        [g.obj(bears).counters, g.obj(angel).counters, g.obj(c).counters],
        [1, 1, 0]
    );
}

fn all_tokens(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.is_token(x)).count()
}

/// Attacks with `who` (each at seat 1) and plays to the second main phase.
fn attack_with(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn sins_of_the_father_edicts_makes_klingons_per_opponent_and_drains_for_exiled_creatures() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let saga = hand(&mut g, 0, "Sins of the Father");
    cast_with(&mut g, saga, first);
    assert!(
        bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard),
        "each opponent sacrificed"
    );
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 3, "one per opponent");
    let memnite = graveyard(&mut g, 2, "Memnite");
    let forest = graveyard(&mut g, 2, "Forest");
    advance(&mut g, |g| {
        g.turn == 11 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    // Seat 2's graveyard held two creature cards (its sacrificed Bears and Memnite).
    assert_eq!(
        [zone(&g, bears[1]), zone(&g, memnite), zone(&g, forest)],
        [Zone::Exile; 3]
    );
    assert_eq!(zone(&g, bears[0]), Zone::Graveyard, "only the target's graveyard");
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert_eq!(zone(&g, saga), Zone::Graveyard, "sacrificed after III");
}

#[test]
fn glory_to_the_empire_makes_klingons_per_opponent_and_gives_melee() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let glory = hand(&mut g, 0, "Glory to the Empire!");
    cast_with(&mut g, glory, first);
    let klingons = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(klingons.len(), 3);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::AttackPlayer(klingons[0], 1));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    // Two opponents attacked: each attacker got +2/+2.
    assert_eq!(life(&g), vec![40, 36, 36, 40]);
}

#[test]
fn deliver_from_chaos_makes_borg_equal_to_the_exiled_mana_value() {
    let mut g = game2();
    let myr = put(&mut g, 1, "Myr Enforcer");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Deliver from Chaos");
    cast_with(&mut g, c, pick(vec![obj(myr)]));
    assert_eq!(zone(&g, myr), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Borg").len(), 7);
    let c = hand(&mut g, 0, "Deliver from Chaos");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Exile, "a noncreature artifact too");
    assert_eq!(tokens(&g, 0, "Borg").len(), 8);
}

#[test]
fn co_option_adjutant_gives_artifact_creatures_a_draw_on_hit() {
    let mut g = game2();
    put(&mut g, 0, "Co-Option Adjutant");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    attack_with(&mut g, &[memnite, bears]);
    assert_eq!(life(&g)[1], 37);
    assert_eq!(
        g.players[0].hand.len(),
        before + 1,
        "only the artifact creature draws"
    );
}

#[test]
fn supplementation_node_gives_artifact_creatures_a_counter_on_hit() {
    let mut g = game2();
    let node = put(&mut g, 0, "Supplementation Node");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[node, memnite, bears]);
    assert_eq!(
        [
            g.obj(node).counters,
            g.obj(memnite).counters,
            g.obj(bears).counters
        ],
        [1, 1, 0]
    );
}

#[test]
fn locutus_of_borg_gives_artifact_creatures_a_borg_on_hit() {
    let mut g = game2();
    let locutus = put(&mut g, 0, "Locutus of Borg");
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[locutus, memnite, bears]);
    assert_eq!(life(&g), vec![43, 34]);
    assert_eq!(
        tokens(&g, 0, "Borg").len(),
        2,
        "Locutus and Memnite, not the Bears"
    );
}

#[test]
fn noxious_ghoul_shrinks_non_zombies_as_any_zombie_enters() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    let nox = hand(&mut g, 0, "Noxious Ghoul");
    cast_with(&mut g, nox, first);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!([g.power(bears), g.power(ghoul), g.power(nox)], [1, 2, 3]);
    // An opponent's Zombie entering counts too.
    let theirs = hand(&mut g, 1, "Diregraf Ghoul");
    g.move_card(theirs, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.power(nox), 3);
}

#[test]
fn headless_rider_makes_a_zombie_for_itself_and_your_nontoken_zombies() {
    let mut g = game2();
    let rider = put(&mut g, 0, "Headless Rider");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(theirs)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0, "not yours");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(ghoul)]));
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(made[0])]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0, "a token Zombie makes none");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(rider)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "itself");
}

#[test]
fn mccoy_grows_your_creatures_as_your_doctors_enter_and_gives_lifelink() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let mccoy = hand(&mut g, 0, "McCoy, Not a Bricklayer");
    cast_with(&mut g, mccoy, first);
    assert_eq!(
        [
            g.obj(bears).counters,
            g.obj(mccoy).counters,
            g.obj(theirs).counters
        ],
        [1, 1, 0]
    );
    let doc = hand(&mut g, 0, "Beverly Crusher, Ship's Doctor");
    g.move_card(doc, Zone::Battlefield);
    settle(&mut g);
    assert_eq!([g.obj(bears).counters, g.obj(doc).counters], [2, 1]);
    let their_doc = hand(&mut g, 1, "Beverly Crusher, Ship's Doctor");
    g.move_card(their_doc, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 2, "not their Doctor");
    let plain = put(&mut g, 0, "Memnite");
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
    assert!(!g.keywords(plain).has(Keywords::LIFELINK), "no counters");
    assert!(!g.keywords(theirs).has(Keywords::LIFELINK));
}

#[test]
fn boggart_shenanigans_pings_a_chosen_player_as_your_goblins_die() {
    let mut g = multi(4);
    put(&mut g, 0, "Boggart Shenanigans");
    let fanatic = put(&mut g, 0, "Mogg Fanatic");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let their_goblin = put(&mut g, 1, "Mogg Fanatic");
    let answer = |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            l[0]
        }
    };
    act(&mut g, Action::Activate(fanatic, 0));
    run(&mut g, answer);
    assert_eq!(zone(&g, fanatic), Zone::Graveyard);
    assert_eq!(
        life(&g),
        vec![40, 40, 38, 40],
        "the Fanatic's 1, then Boggart Shenanigans' 1"
    );
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(bears)]));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(their_goblin)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40], "not a Goblin; not yours");
}

#[test]
fn undead_butler_mills_and_may_exile_itself_to_return_a_creature_card() {
    let mut g = game2();
    let milled = [
        top(&mut g, 0, "Grizzly Bears"),
        top(&mut g, 0, "Forest"),
        top(&mut g, 0, "Plains"),
    ];
    let butler = hand(&mut g, 0, "Undead Butler");
    cast_with(&mut g, butler, first);
    assert!(milled.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bears = milled[0];
    cast_with(&mut g, bolt, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else if l.contains(&Action::Target(obj(butler))) {
            Action::Target(obj(butler))
        } else {
            l[0]
        }
    });
    assert_eq!([zone(&g, butler), zone(&g, bears)], [Zone::Exile, Zone::Hand]);
}

#[test]
fn undead_butler_may_stay_in_the_graveyard() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let butler = put(&mut g, 0, "Undead Butler");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else if l.contains(&Action::Target(obj(butler))) {
            Action::Target(obj(butler))
        } else {
            l[0]
        }
    });
    assert_eq!([zone(&g, butler), zone(&g, bears)], [Zone::Graveyard; 2]);
}

#[test]
fn spreading_insurrection_steals_and_storm_copies_steal_more() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    tap(&mut g, bears);
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    let c = hand(&mut g, 0, "Spreading Insurrection");
    act(&mut g, Action::Cast(c));
    let mut targeted = 0;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let want = if targeted == 0 { bears } else { elves };
        if l.contains(&Action::Target(obj(want))) {
            targeted += 1;
            Action::Target(obj(want))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(
        [g.obj(bears).controller, g.obj(elves).controller],
        [0, 0],
        "the copy took the Elves"
    );
    assert!(!g.obj(bears).tapped);
    assert!(g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn every_lane_w5_pa_card_is_supported() {
    // Parked, one line per card:
    // Anger: [needs:other] no static ability that works from the graveyard ("as long as this card is in your graveyard and you control a Mountain").
    // Bastion Protector: [needs:other] no static scope for "commander creatures you control" (+2/+2 and indestructible).
    // Necromantic Selection: [needs:choice] return one creature card "put into a graveyard this way" of the caster's choice, as a black Zombie.
    // Destroy Evil: [needs:other] no "creature with toughness 4 or greater" target filter.
    // Multani, Yavimaya's Avatar: [needs:cost][needs:count] return two lands you control as a graveyard activation cost; +1/+1 per land you control and land card in your graveyard.
    // Wild Ricochet: [needs:copy] change the targets of target spell, then copy it.
    // Profane Command: [needs:other] "choose two" modes with X, and "up to X target creatures".
    // Shimmer Myr: [needs:other] artifact spells (only) as though they had flash.
    // Liliana, Death's Majesty: [needs:other] −3 reanimates one target as a black Zombie (no colour-adding reanimate; the +1 and −7 alone would fit).
    // Armory Automaton: [needs:other] attach any number of target Equipment, anyone's, to it (AttachSlotToSource is your Equipment only).
    // Witch's Clinic: [needs:other] no "target commander" filter.
    // Verge Rangers: [needs:branch] play lands from the top only while an opponent controls more lands than you.
    // Arbiter of Knollridge: [needs:multiplayer] each player's life total becomes the highest among all players.
    // Curse of Chaos: [needs:multiplayer][needs:branch] the attacking player (not the enchanted one) may discard, and if they do draws.
    // Scourge of Nel Toth: [needs:cost][needs:zone-cast] cast from the graveyard for {B}{B} and sacrificing two creatures.
    // Fumiko the Lowblood: [needs:count][needs:other] bushido X by attackers; opponents' creatures attack each combat if able.
    // Fleecemane Lion: [needs:counters][needs:other] fixed-N monstrosity and "as long as this is monstrous" statics.
    // Ghoulish Impetus: [needs:other] the Aura returns at the next end step and must be attached (owner's choice of what to enchant).
    // Odric, Lunarch Marshal: [needs:other] keyword sharing across creatures you control.
    // Suffer the Past: [needs:count] a target player plus exactly X target cards from their graveyard; drain per card exiled.
    // Thief of Sanity: [needs:zone-cast] look at three, exile one face down, the rest to the graveyard (LookExileOne puts them on the bottom).
    // Ominous Cemetery: [needs:other] the owner of target creature shuffles it into their library.
    // Blitzball Stadium: [needs:counters][needs:count] support X; draw per kind of counter.
    // Endless Detour: [needs:other] one target that is a spell, nonland permanent or graveyard card, put on top or bottom.
    // Ultimate Magic: Meteor: [needs:zone-cast][needs:choice] cast-from-exile rider picks an artifact or land for each opponent.
    // Interceptor, Shadow's Hound: [needs:zone-cast] graveyard trigger "whenever you attack with one or more legendary creatures" (only the Rats hook exists).
    // Reaper's Scythe: [needs:counters][needs:count] soul counters per player who lost life; job select.
    // Hildibrand Manderville // Gentleman's Rise: [needs:zone-cast] cast it from the graveyard as an Adventure until the end of your next turn.
    // Mindblade Render: [needs:keyword-trigger][needs:multiplayer] once per combat damage to opponents if a Warrior dealt any.
    // Leyline Tyrant: [needs:other] red mana kept between steps; pay any amount of {R} on death.
    // Zimone's Hypothesis: [needs:choice] put a counter on a creature (chosen on resolution); odd/even by power (ChosenParity is mana value).
    // Cobra Trap: [needs:cost][needs:branch] trap alternative cost (an opponent destroyed your noncreature permanent this turn).
    // Nezumi Graverobber // Nighteyes the Desecrator: [needs:other] flip cards.
    // Bathe in Light: [needs:other] radiance (each other creature that shares a colour) with protection from a chosen colour.
    // Razorjaw Oni: [needs:other] no static scope for every black creature (anyone's) can't block.
    // Guard Gomazoa: [needs:other] prevent all combat damage that would be dealt to this creature.
    // Leonin Bladetrap: [needs:other] damage to each attacking creature without flying (no attacking test in mass effects).
    // Spawning Grounds: [needs:token=5/5 green Beast creature token with trample] (the granted land ability is as Squirrel Nest's).
    // Wing Shards: [needs:choice] target player sacrifices an attacking creature of their choice.
    // Titania's Chosen: [needs:other] trigger on any player's green spell.
    // Round 2 parks:
    // Ixidron: [needs:other] turn creatures face down as it enters; P/T by face-down creatures.
    // Reef Worm: [needs:token=3/3 blue Fish creature token with "When this token dies, create a 6/6 blue Whale creature token with 'When this token dies, create a 9/9 blue Kraken creature token.'"] (and the 6/6 Whale, 9/9 Kraken).
    // Domineering Will: [needs:other] target player gains control of up to three target nonattacking creatures; they block if able.
    // Skeletal Scrying: [needs:cost] exile X cards from your graveyard as an additional cost.
    // Infernal Offering: [needs:multiplayer][needs:choice] choose an opponent; each sacrifice and draw; each returns a creature card.
    // Bad Moon: [needs:other] no static scope for every black creature (anyone's).
    // Teysa, Envoy of Ghosts: [needs:other] printed protection from creatures (only granted card-type protection exists).
    // Diabolic Servitude: [needs:other] linked creature: exile it and return the enchantment when it dies, exile it when the enchantment leaves.
    // Melek, Izzet Paragon: [needs:zone-cast][needs:copy] cast instants and sorceries from the top; copy those.
    // Mirror Match: [needs:copy] token copies blocking each attacker, exiled at end of combat.
    // Day of the Dragons: [needs:other] linked exile and return; tokens per creature exiled.
    // Stoneshock Giant: [needs:counters][needs:other] fixed-N monstrosity; opponents' non-fliers can't block this turn.
    // Faith's Fetters: [needs:other] enchanted permanent can't attack or block and its non-mana activated abilities can't be activated.
    // Curse of the Nightly Hunt: [needs:other] creatures enchanted player controls attack each combat if able.
    // Brave the Sands: [needs:other] each creature you control can block an additional creature.
    // Necroplasm: [needs:count] destroy each creature with mana value equal to its counters (dredge exists).
    // Spelltwine: [needs:copy][needs:zone-cast] copy two graveyard cards and cast the copies.
    // Guiltfeeder: [needs:keyword-trigger] "attacks and isn't blocked" (the existing trigger is "attacks a player and isn't blocked").
    // Frenzied Fugue: [needs:other] Aura gains control of enchanted permanent at each upkeep (enchant permanent).
    // Goblin Spymaster: [needs:token=1/1 red Goblin creature token with "Creatures you control attack each combat if able."] for that player.
    // Etched Oracle: [needs:counters] sunburst.
    // Hanna, Ship's Navigator: [needs:other] no "artifact or enchantment card" graveyard filter (artifact_cards and enchantment_cards are AND).
    // Everlasting Torment: [needs:other] damage can't be prevented; all damage as though wither.
    // Sunforger: [needs:zone-cast][needs:cost] unattach cost; search and cast a red or white instant free.
    // Primeval Protector: [needs:cost] {1} less per creature your opponents control.
    // Havengul Lich: [needs:zone-cast] cast a creature card from any graveyard; gains its activated abilities.
    // Shifting Shadow: [needs:other] granted upkeep trigger that reveals until a creature and moves the Aura.
    // Hunter's Prowess: [needs:other] grant "whenever this deals combat damage to a player, draw that many cards".
    // Hungry Lynx: [needs:other] protection from Rats for Cats; Rat token with deathtouch for target opponent.
    // Rout: [needs:cost] flash for {2} more.
    // Curse of Vitality: [needs:other] you and each attacking opponent gain 2 life (only Gold/draw versions exist).
    // Alms Collector: [needs:other] replace an opponent's draw of two or more.
    // Seht's Tiger: [needs:other] player protection from a chosen colour.
    // Ever-Watching Threshold: [needs:multiplayer] trigger when an opponent attacks you or your planeswalkers.
    // Loyal Unicorn: [needs:other] prevent all combat damage to creatures you control this turn.
    // Aura Gnarlid: [needs:other] creatures with lesser power can't block it; +1/+1 per Aura on the battlefield.
    // Daxos of Meletis: [needs:zone-cast] exile top card of that player, gain life by mana value, cast it with any-colour mana this turn.
    // Turntimber Sower: [needs:other] trigger on land cards to your graveyard from anywhere; sacrifice three creatures cost.
    // Flameblast Dragon: [needs:cost] attack trigger "you may pay {X}{R}" for X damage.
    // Jeskai Infiltrator: [needs:other] manifest.
    // Magus of the Balance: [needs:choice] each player keeps lands, cards and creatures down to the fewest.
    // Ainok Survivalist: [needs:other] megamorph.
    // Thieving Amalgam: [needs:other] manifest from an opponent's library.
    // Hooded Hydra: [needs:other] morph; tokens per counter on death.
    // Avacyn's Judgment: [needs:madness] madness X divided damage.
    // Cliffside Rescuer: [needs:other] protection from each of your opponents.
    // Angel of Sanctions: [needs:other] embalm (the exile-until-leaves exists).
    // Halo Fountain: [needs:cost] untap tapped creatures you control as a cost.
    // Round 3 parks:
    // Timothar, Baron of Bats: [needs:other] linked exile with a granted token trigger that returns it.
    // Glass-Cast Heart: [needs:cost] sacrifice thirteen Blood tokens; Vampires-attack trigger.
    // Crossway Troublemakers: [needs:other] no "attacking Vampires you control" scope.
    // Predators' Hour: [needs:zone-cast] granted combat-damage exile-and-play trigger.
    // Swift Reconfiguration: [needs:other] becomes a Vehicle with crew 5, losing other card types.
    // Silkguard: [needs:other] hexproof for Auras, Equipment and modified creatures.
    // Gavel of the Righteous: [needs:cost][needs:counters] equip by removing a counter; double strike at four counters.
    // Rumor Gatherer: [needs:count] "the second time this ability has resolved this turn".
    // Killer Service: [needs:cost][needs:token=4/4 green Rhino Warrior creature token] pay {2} and sacrifice a token.
    // Dogged Detective: [needs:other] graveyard trigger on an opponent's second draw.
    // Determined Iteration: [needs:copy] populate with haste and sacrifice at end step.
    // Reign of the Pit: [needs:count] X/X Demon by total power sacrificed.
    // Fallen Shinobi: [needs:zone-cast] play the exiled cards free.
    // Angler Turtle: [needs:other] opponents' creatures attack each combat if able.
    // Brainstealer Dragon: [needs:zone-cast] exile top of each opponent's library, playable; enters-under-you trigger.
    // Aboleth Spawn: [needs:copy] copy opponents' creatures' enters triggers.
    // Heroes' Podium: [needs:count] +1/+1 per other legendary creature; look at X legendary creature.
    // And They Shall Know No Fear: [needs:other] chosen-type pump (mass effects have only NotChosenType).
    // Deny the Witch: [needs:other] counter a spell or ability; lose life per your creatures.
    // The Flesh Is Weak: [needs:other] creatures with counters become artifacts; nonartifact creatures -1/-1.
    // Defenders of Humanity: [needs:branch][needs:token=2/2 white Astartes Warrior creature token with vigilance] activation only with no creatures, your turn.
    // Vexilus Praetor: [needs:other] commanders have protection from everything.
    // Epistolary Librarian: [needs:zone-cast] free cast by mana value up to attackers.
    // Anrakyr the Traveller: [needs:zone-cast][needs:cost] cast an artifact from hand or graveyard for life.
    // Necron Monolith: [needs:count][needs:token=2/2 black Necron Warrior artifact creature token] per creature card milled.
    // Tomb Blade: [needs:branch][needs:multiplayer] that player loses life per creature unless they sacrifice.
    // Tomb Fortress: [needs:choice] return a creature card of your choice on resolution (not targeted).
    // Drach'Nyen: [needs:count] +X/+0 by the exiled card's power.
    // Seeker of Slaanesh: [needs:other] each opponent attacks with at least one creature.
    // Blood for the Blood God!: [needs:cost] {1} less per creature that died this turn.
    // The Horus Heresy: [needs:other] control for as long as the Saga remains; each player chooses a creature.
    // Aspiring Champion: [needs:other] reveal until a creature, Demon damage.
    // The First Tyrannic War: [needs:other] creature from hand with {X} counters by lands.
    // Magus Lucea Kane: [needs:copy] copy the next X spell or ability.
    // Hierophant Bio-Titan: [needs:cost] remove counters from creatures to reduce the cost.
    // Ravener: [needs:other] ravenous plus "target creature attacks target opponent this turn".
    // Workshop Elders: [needs:other] animate a noncreature artifact as 0/0 with counters.
    // Padeem, Consul of Innovation: [needs:branch] greatest-mana-value artifact condition.
    // Gideon Jura: [needs:other] forced attack on Gideon; becomes a creature.
    // Necrotic Hex: [needs:choice] each player sacrifices six creatures.
    // Battle Screech: [needs:cost] flashback by tapping three white creatures.
    // Heaven // Earth: [needs:zone-cast] aftermath split card.
    // Dance with Calamity: [needs:zone-cast] exile as many as you choose, cast free.
    // Ugin's Mastery: [needs:other] manifest.
    // Stonecoil Serpent: [needs:other] protection from multicolored.
    // Descendants' Fury: [needs:other] reveal until a creature sharing a type.
    // Titan of Littjara: [needs:count] draw per creature sharing a type.
    // Loamcrafter Faun: [needs:count][needs:cost] discard lands, return that many targets.
    // Songbirds' Blessing: [needs:other] reveal until an Aura.
    // Eidolon of Countless Battles: [needs:other] bestow with per-creature and per-Aura scaling.
    // Twice Upon a Time // Unlikely Meeting: [needs:other] two-Doctors cast restriction.
    // Trenzalore Clocktower: [needs:counters][needs:branch] twelve time counters; Time Lord condition.
    // Wreck and Rebuild: [needs:choice] mill then may put a land card onto the battlefield.
    // Psychic Paper: [needs:other] name and creature type changes.
    // Angrath's Marauders: [needs:other] doubling damage from every source you control (only all-source and creature-only doublers exist).
    // Round 4 parks:
    // Unquenchable Fury: [needs:other] granted attack trigger by defending player's hand; return to hand from graveyard.
    // Elemental Mastery: [needs:other] granted {T} tokens by power, exiled at end step.
    // Storm of Forms: [needs:copy][needs:count] copies per kind of counter.
    // Oracle's Vault: [needs:counters][needs:zone-cast] brick counters; free play from exile.
    // Contractual Safeguard: [needs:counters][needs:choice] choose a kind of counter; addendum.
    // Aven Mimeomancer: [needs:counters] feather counters with base 3/1 and flying.
    // Bribe Taker: [needs:counters] counters per kind on your permanents.
    // Family's Favor: [needs:counters] granted remove-a-shield-counter draw trigger.
    // Agent's Toolkit: [needs:counters] move a counter onto an entering creature.
    // Denry Klin, Editor in Chief: [needs:counters] copy each kind of counter.
    // Aven Courier: [needs:counters][needs:choice] choose a kind of counter.
    // Exotic Pets: [needs:counters][needs:token=1/1 blue Fish creature token with "This token can't be blocked."]
    // Skyship Plunderer: [needs:counters] another counter of each kind on a permanent or player.
    // Declaration in Stone: [needs:other] exile all of a controller's creatures with the same name; investigate per nontoken.
    // False Floor: [needs:other] creatures enter tapped; exile all untapped creatures.
    // Sizzling Soloist: [needs:count] "the second time this ability has resolved this turn".
    // Vivien's Stampede: [needs:keyword-trigger] melee; delayed draw per player dealt combat damage.
    // Indulge // Excess: [needs:zone-cast] aftermath.
    // Life of the Party: [needs:copy][needs:multiplayer] each opponent creates a goaded copy.
    // Cabaretti Confluence: [needs:other] choose three with repeats.
    // Maestros Confluence: [needs:other] choose three with repeats.
    // Rekindling Phoenix: [needs:token=0/1 red Elemental creature token with "At the beginning of your upkeep, sacrifice this token and return target card named Rekindling Phoenix from your graveyard to the battlefield. It gains haste until end of turn."]
    // Sinister Concierge: [needs:counters][needs:zone-cast] suspend-granting exile.
    // Waste Management: [needs:other] targets from a single graveyard; kicked exiles a whole graveyard; Rogue per creature card.
    // Oskar, Rubbish Reclaimer: [needs:cost][needs:zone-cast] distinct mana values discount; cast discarded cards.
    // Obscura Charm: [needs:other] no "multicolored permanent card" filter.
    // Riveteers Confluence: [needs:other] choose three with repeats.
    // The Beamtown Bullies: [needs:multiplayer] opponent whose turn it is reanimates for themselves.
    // Mitotic Slime: [needs:token=2/2 green Ooze creature token with "When this token dies, create two 1/1 green Ooze creature tokens."]
    // Mezzio Mugger: [needs:zone-cast] exile top of each library, playable; blitz.
    // Treeshaker Chimera: [needs:other] lure (all creatures able to block it do so).
    // Protection Racket: [needs:multiplayer][needs:branch] each opponent may pay life.
    // Artificer Class: [needs:other] Class levels with reveal-until and token copy.
    // Dissipation Field: [needs:other] trigger on a permanent dealing damage to you.
    // Pursued Whale: [needs:token=1/1 red Pirate creature token with "This token can't block" and "Creatures you control attack each combat if able."]
    // The Akroan War: [needs:other] control for as long as the Saga remains; forced attacks.
    // Stuffy Doll: [needs:other] damage dealt to it redirected to the chosen player.
    // Bonecrusher Giant // Stomp: [needs:other] trigger on becoming the target of a spell (adventure exists).
    // Green Slime: [needs:other] counter an activated or triggered ability from an artifact or enchantment.
    // Venture Forth: [needs:other] reveal until a land; exile with time counters.
    // Grell Philosopher: [needs:other] gain activated abilities of an artifact.
    // Dauthi Horror: [needs:other] can't be blocked by white creatures.
    // Dusk Mangler: [needs:cost] choice of three additional costs.
    // Nihilith: [needs:other] remove time counters while suspended.
    // Archpriest of Iona: [needs:branch] full-party condition (party P/T exists).
    // Order of Whiteclay: [needs:cost] {Q} on its own ability (only granted {Q} exists).
    // Firja's Retribution: [needs:token=4/4 white Angel Warrior creature token with flying and vigilance] and granted Angel abilities.
    // Multiclass Baldric: [needs:branch] keywords by party roles; full-party prevention.
    // Valiant Changeling: [needs:cost] {1} less per creature type, max {5}.
    // Kothophed, Soul Hoarder: [needs:other] trigger on another player's permanent dying.
    // Tenza, Godo's Maul: [needs:branch] extra bonus if legendary, trample if red.
    // Neheb, Dreadhorde Champion: [needs:other] discard any number, draw and add that much {R} kept through the turn.
    // Illuna, Apex of Wishes: [needs:other] mutate.
    // Mana Cannons: [needs:count] colours of the cast spell (the multicolored-cast trigger has no spell).
    // Wondrous Crucible: [needs:random][needs:copy] random graveyard card copied and cast.
    // Glint Raker: [needs:other] reveal that many, artifact to hand.
    // Round 5 parks:
    // Join the Collective: [needs:count] "nonartifact creatures destroyed this way" (ThisWay reads no nonartifact, and Sum floors each term at 0).
    // On the Shoulders of Giants: [needs:other] no static scope for "historic creatures you control" (flying).
    // Tuvok, Chief Tactical Officer: [needs:other] reselect which player or permanent an attacking creature attacks.
    // Chronomantic Escape: [needs:other] "creatures can't attack you until your next turn", and the spell exiling itself with time counters as it resolves.
    // Unification: [needs:other] the owner draws, then shuffles that creature into their library; a Spacecraft from hand or graveyard onto the battlefield.
    // Galvanizing Tenor: [needs:count] goad up to X targets, X the number of opponents attacked (a target count from it).
    // Rite of Oblivion: [needs:cost] sacrificing a nonland permanent as an additional cost to cast.
    // Right of Vengeance: [needs:other] an until-end-of-turn trigger on creatures dealing combat damage to you (destroy that creature).
    // Rite of Ascension: [needs:multiplayer] tokens tapped and attacking, one per opponent attacked (whom each attacks).
    // Own the Day: [needs:cost][needs:other] {1} less per opponent attacked; untap creatures that attacked this turn; extra combat and main phase.
    // The Promise of Kahless: [needs:other] an optional "sacrifice a Klingon or Warrior; if you do" then return all other Klingon and Warrior creature cards.
    // Concerted Effort: [needs:other] creatures gain a keyword if any creature you control has it, for eight keyword groups.
    // Grilka, Widowed Warrior: [needs:other] a threaten that also grants "deals combat damage to a player: that many tapped Treasures".
    // Qo'noS Quartermaster: [needs:other] mana you don't lose as steps and phases end.
    // Curzon Dax, Bound by Blood: [needs:other] one trigger for "another Klingon or Warrior" (two subtypes); creature card with mana value 3 or less from hand on death.
    // Koloth, Tribble Hunter: [needs:token=1/1 white Tribble creature token with "This token can't block."][needs:other] all Tribbles goaded.
    // Colossal Clone Master: [needs:copy] enter as a copy, not legendary, P/T the number of differently named lands.
    // Chief Montgomery Scott: [needs:count] the number of differently named lands; counters by kind for creature or Spacecraft.
    // S.S. Botany Bay: [needs:choice][needs:other] each opponent exiles a graveyard card of their choice; return creature cards exiled with it.
    // Lieutenant Nyota Uhura: [needs:count][needs:zone-cast] differently named lands; cast from among another player's exiled cards.
    // Command Chair: [needs:count] the greatest mana value among commanders you control.
    // Starfleet Communicator: [needs:copy] "When you cast this spell, copy it"; the count of other creatures with a Communicator attached.
    // Extraction Integrant: [needs:keyword-trigger] "Whenever a creature blocks this creature, that creature gets -1/-1" (no blocked-by-each-creature trigger).
    // Gift of Perfection: [needs:other] assimilate from the cards each opponent revealed.
    // Assimilation Assessor: [needs:other] assimilate a creature card exiled with it.
    // Assimilate the Wounded: [needs:other] assimilate; per-opponent graveyard targets put there from the battlefield this turn.
    // Ambulatory Reactor: [needs:other] granting a restricted mana ability (artifact spells and abilities of artifact sources only).
    // Reclamation Specialist: [needs:cost] "Sacrifice an artifact creature" (no artifact-creature sacrifice cost).
    // Borg Incursion: [needs:choice] artifact creatures gain protection from the color of your choice (a group grant with a color chosen).
    // Transwarp Hub: [needs:choice] up to two artifact cards from among the milled cards into your hand.
    // The Best of Both Worlds: [needs:other] assimilate, then exile and return the Borg assimilated with this Saga.
    // Queen's Diamond: [needs:other] mana per charge counter, spendable only on your commander.
    // Optimization Annex: [needs:counters] charge counters put on your artifacts get one more (replacement).
    // Serra Avenger: [needs:other] can't be cast during your first three turns.
    // Wojek Investigator: [needs:count] opponents with more cards in hand than you.
    // Linvala, the Preserver: [needs:other] intervening-if "an opponent has more life than you" / "controls more creatures than you" as their own triggers.
    // Thraben Watcher: [needs:other] no static scope "other nontoken creatures you control" (+1/+1 and vigilance).
    // Always Watching: [needs:other] no static scope "nontoken creatures you control" (+1/+1 and vigilance).
    // Seraph of the Sword: [needs:other] prevent all combat damage dealt to this creature.
    // Tamiyo's Logbook: [needs:cost] costs {1} less to activate per other artifact you control.
    // Launch Mishap: [needs:other] no "creature or planeswalker spell" target filter.
    // Hit the Mother Lode: [needs:count] tapped Treasures equal to 10 minus the discovered card's mana value.
    // Orb of Dragonkind: [needs:other] mana only for Dragon spells and Dragon abilities; reveal a Dragon from the top seven.
    // Challenger Troll: [needs:other] "can't be blocked by more than one creature" for each creature you control with power 4 or greater.
    // Rhonas the Indomitable: [needs:other] can't attack or block unless you control another creature with power 4 or greater.
    // Monstrous Onslaught: [needs:count] X damage divided among any number of targets, X the greatest power among your creatures as cast.
    // Tangleweave Armor: [needs:count] +X/+X, X the greatest mana value among your commanders.
    // Lord of the Undead: [needs:other] no static scope "other Zombie creatures" (anyone's, not the source).
    // Razorlash Transmogrant: [needs:cost] graveyard activation that costs {4} less if an opponent controls four or more nonbasic lands.
    // Goblin Lackey: [needs:other] put a Goblin permanent card from your hand onto the battlefield when it deals damage to a player.
    // Crimson Wisps: [needs:other] target creature becomes red (color change).
    // Conspicuous Snoop: [needs:zone-cast] cast Goblin spells from the top of the library; gains the top card's activated abilities.
    // Howlsquad Heavy: [needs:other] start your engines/max speed; a token that attacks this combat if able.
    // Gruff Triplets: [needs:copy] two token copies of itself; counters on each creature named Gruff Triplets.
    // Lathiel, the Bounteous Dawn: [needs:choice] distribute up to that many +1/+1 counters among any number of targets.
    // Inniaz, the Gale Force: [needs:multiplayer][needs:choice] each player gains control of a permanent of your choice controlled by the player to their right.
    // Soothsaying: [needs:choice] look at the top X and put them back in any order.
    // Fatespinner: [needs:choice] that opponent chooses draw step, main phase or combat phase to skip.
    for name in bolt_cards::scripts::W5_PA_SCRIPTED {
        supported(name);
    }
}
