//! Part 3, Mac lane PA: the wide sweep of unsupported CMD-pool cards (items 17-33). Engine pieces in
//! game/lp_pa.rs. Cards whose text mentions opponents or players are also tested at 4 seats.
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
            for _ in 0..5 {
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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
#[test]
fn every_wide_sweep_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_WIDE_PA_SCRIPTED {
        supported(name);
    }
}

fn token_defs() -> bolt_cards::scripts::Tokens {
    bolt_cards::scripts::Tokens::starting_at(set("CMD").unwrap().card_count())
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps all but `n` of `p`'s untapped lands.
fn leave_untapped(g: &mut Game, p: usize, n: usize) {
    let lands: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect();
    for &x in lands.iter().skip(n) {
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn loreseekers_stone_costs_one_more_per_card_in_hand() {
    let mut g = game2();
    let stone = put(&mut g, 0, "Loreseeker's Stone");
    g.players[0].hand.clear();
    for _ in 0..2 {
        hand(&mut g, 0, "Plains");
    }
    leave_untapped(&mut g, 0, 4);
    assert!(
        !g.legal_actions().contains(&Action::Activate(stone, 0)),
        "{{3}} plus 2 is 5"
    );
    let mut g = game2();
    let stone = put(&mut g, 0, "Loreseeker's Stone");
    g.players[0].hand.clear();
    for _ in 0..2 {
        hand(&mut g, 0, "Plains");
    }
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(stone, 0));
    assert_eq!(before - untapped_lands(&g, 0), 5);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), 5);
}

#[test]
fn gollum_tempts_when_it_leaves_and_returns_from_the_graveyard_for_a_sacrifice() {
    let mut g = game2();
    let gollum = put(&mut g, 0, "Gollum, Patient Plotter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.move_card(gollum, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!(g.ring_bearer(0).is_some(), "the Ring tempted you");
    assert_eq!(g.obj(gollum).zone, Zone::Graveyard);
    let l = g.legal_actions();
    let back = l
        .iter()
        .copied()
        .find(|a| matches!(a, Action::ActivateWith(x, _, v) if *x == gollum && *v == bears))
        .unwrap_or_else(|| panic!("{l:?}"));
    act(&mut g, back);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(gollum).zone, Zone::Hand);
}

#[test]
fn tithe_taker_taxes_opponents_on_your_turn_and_leaves_a_spirit() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        let taker = put(&mut g, 0, "Tithe Taker");
        let opp = n - 1;
        // Your own spells: no tax.
        let ring = hand(&mut g, 0, "Sol Ring");
        let before = untapped_lands(&g, 0);
        act(&mut g, Action::Cast(ring));
        settle(&mut g);
        assert_eq!(before - untapped_lands(&g, 0), 1);
        // An opponent's instant on your turn: {R} plus {1}.
        let bolt = hand(&mut g, opp, "Lightning Bolt");
        advance(&mut g, |g| {
            g.pending == Pending::Priority(opp) && g.items.is_empty()
        });
        let before = untapped_lands(&g, opp);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(taker)));
        assert_eq!(before - untapped_lands(&g, opp), 2);
        settle(&mut g);
        assert_eq!(g.obj(taker).zone, Zone::Graveyard);
        let spirits: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).name == "Spirit")
            .collect();
        assert_eq!(spirits.len(), 1);
        assert_eq!(g.obj(spirits[0]).def, t.spirit_wb);
    }
    // On the opponent's own turn: no tax.
    let mut g = game2();
    put(&mut g, 1, "Tithe Taker");
    let ring = hand(&mut g, 0, "Sol Ring");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!(before - untapped_lands(&g, 0), 1);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// From player 0's first main phase: declares `attacks` and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 || !g.multi_combat {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn ba_sing_se_earthbends_a_land_that_returns_tapped_when_it_dies_or_is_exiled() {
    for exile in [false, true] {
        let mut g = game2();
        let ba = put(&mut g, 0, "Ba Sing Se");
        let forest = put(&mut g, 0, "Forest");
        let theirs = put(&mut g, 1, "Forest");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Activate(ba, 0)));
        act(&mut g, Action::Activate(ba, 0));
        let targets: Vec<Action> = g.legal_actions();
        assert!(targets.contains(&Action::Target(Target::Object(forest))));
        assert!(
            !targets.contains(&Action::Target(Target::Object(theirs))),
            "a land you control"
        );
        act(&mut g, Action::Target(Target::Object(forest)));
        settle(&mut g);
        assert!(g.types_of(forest).creature && g.types_of(forest).land);
        assert_eq!((g.power(forest), g.toughness(forest)), (2, 2));
        assert!(g.keywords(forest).has(Keywords::HASTE));
        if exile {
            g.move_card(forest, Zone::Exile);
        } else {
            g.objects[forest.0 as usize].counters = -2; // dies to state-based actions
        }
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.obj(forest).zone, Zone::Battlefield, "exile {exile}");
        assert!(g.obj(forest).tapped);
        assert!(!g.types_of(forest).creature, "a new object: just a land");
        assert!(g.lppa.earthbent.is_empty());
    }
}

#[test]
fn ba_sing_se_enters_tapped_without_a_basic_land() {
    let mut g = game2();
    let basics: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in basics {
        g.move_card(x, Zone::Graveyard);
    }
    let ba = hand(&mut g, 0, "Ba Sing Se");
    act(&mut g, Action::PlayLand(ba));
    settle(&mut g);
    assert!(g.obj(ba).tapped);
    let mut g = game2();
    let ba = hand(&mut g, 0, "Ba Sing Se");
    act(&mut g, Action::PlayLand(ba));
    settle(&mut g);
    assert!(!g.obj(ba).tapped);
}

#[test]
fn melira_stops_persist_counters_poison_and_opposing_infect() {
    for n in [2, 4] {
        // Persist with Melira: Glen Elendra Archmage returns without a -1/-1 counter.
        let mut g = game_n(n);
        put(&mut g, 0, "Melira, Sylvok Outcast");
        let finks = put(&mut g, 0, "Glen Elendra Archmage");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(finks)));
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(finks).zone, Zone::Battlefield);
        assert_eq!(g.obj(finks).counters, 0);
        // An opponent's infect creature deals ordinary damage to Melira's controller and loses
        // infect; your own toxic isn't affected, but Melira's controller gets no poison.
        let mut g = multi(n);
        let q = n - 1;
        put(&mut g, q, "Melira, Sylvok Outcast");
        let agent = put(&mut g, 0, "Blighted Agent");
        let rat = put(&mut g, 0, "Annex Sentry");
        let life_before = g.players[q].life;
        attack(&mut g, &[(agent, q), (rat, q)]);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[q].poison, 0);
        assert_eq!(
            g.players[q].life,
            life_before - 1 - 1,
            "the Agent's damage is life loss now"
        );
    }
}
