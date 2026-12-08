//! Pool-grow round 2 (lane PC): the 55 cards of grow_rounds.json[1]. Engine pieces in game/gr_pc.rs.
//! Cards whose text mentions opponents or players are also tested at 4 seats.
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

#[test]
fn every_round_two_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R2_PC_SCRIPTED {
        supported(name);
    }
}

#[test]
fn the_grown_tokens_are_the_printed_ones() {
    let mut g = game2();
    let evo = hand(&mut g, 0, "Additive Evolution");
    cast_with(&mut g, evo, first);
    let fractal = named(&g, 0, "Fractal");
    assert_eq!(fractal.len(), 1);
    let f = fractal[0];
    assert!(g.is_token(f));
    assert_eq!(
        (g.power(f), g.toughness(f)),
        (3, 3),
        "three +1/+1 counters on a 0/0"
    );
    assert_eq!(
        g.colors_of(f),
        [false, true, false, false, true],
        "green and blue"
    );
    assert!(g.def_of(f).subtypes.iter().any(|s| s == "Fractal"));
    // Sandwurm Convergence's Wurm: a 5/5 green Wurm without trample.
    let defs = &set("CMD").unwrap().defs;
    let wurm = defs
        .iter()
        .find(|d| d.token && d.name == "Wurm" && d.power == 5 && d.keywords == Keywords::NONE);
    assert!(wurm.is_some_and(|d| d.colors == [false, false, false, false, true]));
    let mutant = defs
        .iter()
        .find(|d| d.token && d.name == "Mutant")
        .expect("Mutant token");
    assert_eq!(
        (mutant.power, mutant.toughness, mutant.colors),
        (2, 2, [false, false, false, true, false])
    );
}

#[test]
fn mox_opal_makes_mana_only_with_three_artifacts() {
    let mut g = game2();
    let mox = put(&mut g, 0, "Mox Opal");
    put(&mut g, 0, "Sol Ring");
    assert!(g.mana_sources(0).iter().all(|(x, _)| *x != mox), "two artifacts");
    put(&mut g, 0, "Memnite");
    let from: Vec<_> = g.mana_sources(0).into_iter().filter(|(x, _)| *x == mox).collect();
    assert_eq!(from.len(), 1);
    assert_eq!(from[0].1.colors, [true; 5], "any color");
}

#[test]
fn tinder_wall_sacrifices_for_two_red_and_shoots_what_it_blocks() {
    let mut g = game2();
    let wall = put(&mut g, 0, "Tinder Wall");
    let red: usize = g
        .mana_sources(0)
        .iter()
        .filter(|(x, m)| *x == wall && m.colors[3])
        .count();
    assert_eq!(red, 2, "{{R}}{{R}}");
    // Blocking: its second ability targets only the creature it blocks.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Llanowar Elves");
    g.start_turn(4, 1);
    let wall = put(&mut g, 0, "Tinder Wall");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::Attack(other));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    // Block the Bears with the Wall.
    g.combat.as_mut().unwrap().blocks.push((wall, bears));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let n = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == wall))
        .expect("the {R} ability");
    act(&mut g, n);
    let targets: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(targets, vec![bears], "only the creature it's blocking");
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "2 damage to the 2/2");
    assert_eq!(g.obj(wall).zone, Zone::Graveyard, "sacrificed");
}

#[test]
fn chain_reaction_counts_every_creature_on_the_battlefield() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let a = put(&mut g, 0, "Colossal Dreadmaw"); // 6/6
        let b = put(&mut g, n - 1, "Colossal Dreadmaw");
        let c = put(&mut g, 1, "Grizzly Bears");
        let chain = hand(&mut g, 0, "Chain Reaction");
        cast_with(&mut g, chain, first);
        // 3 creatures: 3 damage to each.
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        assert_eq!(g.obj(a).damage, 3);
        assert_eq!(g.obj(b).damage, 3);
    }
}

#[test]
fn leyline_of_punishment_stops_life_gain_and_damage_prevention() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Leyline of Punishment");
        let opp = n - 1;
        let turn = g.turn;
        g.damage_to_player_prevented_turn[opp] = Some(turn); // as Riot Control
        let before = life(&g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(opp)]));
        assert_eq!(life(&g)[opp], before[opp] - 3, "damage can't be prevented");
    }
    // Without the Leyline, the prevention holds (control).
    let mut g = game2();
    let turn = g.turn;
    g.damage_to_player_prevented_turn[1] = Some(turn);
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), before);
}

#[test]
fn leyline_of_punishment_means_players_cant_gain_life() {
    let mut g = game2();
    put(&mut g, 1, "Leyline of Punishment");
    let before = g.players[0].life;
    let cards = g.players[0].hand.len();
    let overseer = hand(&mut g, 0, "Inspiring Overseer"); // enters: gain 1 life, draw a card
    cast_with(&mut g, overseer, first);
    assert_eq!(g.players[0].hand.len(), cards + 1, "drew");
    assert_eq!(g.players[0].life, before, "no life gained");
}

#[test]
fn cryptic_command_taps_only_opponents_creatures_and_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let cmd = hand(&mut g, 0, "Cryptic Command");
        let hand_before = g.players[0].hand.len();
        // Modes in pair order: (0,1) (0,2) (0,3) (1,2) (1,3) (2,3): the last is tap + draw.
        let modes: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::CastModal(c, _) if *c == cmd))
            .collect();
        // Six pairs; with no spell to counter, only the three without "counter target spell".
        assert_eq!(
            modes,
            vec![
                Action::CastModal(cmd, 3),
                Action::CastModal(cmd, 4),
                Action::CastModal(cmd, 5)
            ]
        );
        act(&mut g, Action::CastModal(cmd, 5));
        run(&mut g, first);
        assert!(!g.obj(mine).tapped);
        assert!(theirs.iter().all(|&c| g.obj(c).tapped));
        assert_eq!(g.players[0].hand.len(), hand_before, "cast one, drew one");
    }
}

#[test]
fn collective_resistance_escalates_per_extra_mode() {
    let d = &set("CMD").unwrap().defs[cid("Collective Resistance")];
    assert_eq!(d.modes.len(), 7);
    let g = |s: &str| bolt_core::mana::ManaCost::parse(s).unwrap();
    assert_eq!(d.mode_costs[0], g("{0}"));
    assert_eq!(d.mode_costs[3], g("{G}"));
    assert_eq!(d.mode_costs[6], g("{G}{G}"));
    let mut game = game2();
    let ring = put(&mut game, 1, "Sol Ring");
    let res = hand(&mut game, 0, "Collective Resistance");
    act(&mut game, Action::CastModal(res, 0));
    run(&mut game, pick(vec![Target::Object(ring)]));
    assert_eq!(game.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn sandwurm_convergence_keeps_flyers_off_its_controller_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Sandwurm Convergence");
        let angel = put(&mut g, 0, "Serra Angel");
        let bears = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        let l = g.legal_actions();
        let at = |c: ObjId, q: usize| {
            l.contains(&Action::AttackPlayer(c, q)) || (q == 1 && n == 2 && l.contains(&Action::Attack(c)))
        };
        assert!(!at(angel, 1), "a flyer can't attack Sandwurm's controller");
        assert!(at(bears, 1));
        if n > 2 {
            assert!(at(angel, 2), "another player is fine");
        }
    }
    // Its end step Wurm.
    let mut g = game2();
    put(&mut g, 0, "Sandwurm Convergence");
    advance(&mut g, |g| {
        g.step == Step::End
            && g.items.is_empty()
            && g.triggered.is_empty()
            && matches!(g.pending, Pending::Priority(_))
            && !named(g, 0, "Wurm").is_empty()
    });
    let w = named(&g, 0, "Wurm")[0];
    assert_eq!((g.power(w), g.toughness(w)), (5, 5));
    assert!(!g.keywords(w).has(Keywords::TRAMPLE));
}

#[test]
fn stranglehold_stops_only_its_controllers_opponents_searching() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Stranglehold");
        let opp = n - 1;
        for q in [0, opp] {
            top(&mut g, q, "Forest");
        }
        // An opponent's Rampant Growth finds nothing.
        g.start_turn(5, opp);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        let lands = |g: &Game, q: usize| g.permanents(q).filter(|&x| g.types_of(x).land).count();
        let before = lands(&g, opp);
        let rg = hand(&mut g, opp, "Rampant Growth");
        cast_with(&mut g, rg, |g: &Game| {
            let l = g.legal_actions();
            assert!(
                !l.iter()
                    .any(|a| matches!(a, Action::Pick(c) if g.obj(*c).zone == Zone::Library)),
                "no library card offered"
            );
            l[0]
        });
        assert_eq!(lands(&g, opp), before);
    }
    // Its controller still searches.
    let mut g = game2();
    put(&mut g, 0, "Stranglehold");
    top(&mut g, 0, "Forest");
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let before = lands(&g);
    let rg = hand(&mut g, 0, "Rampant Growth");
    cast_with(&mut g, rg, first);
    assert_eq!(lands(&g), before + 1);
}

#[test]
fn hexing_squelcher_gives_other_creatures_ward_pay_two_life() {
    let mut g = game2();
    put(&mut g, 1, "Hexing Squelcher");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let life0 = g.players[0].life;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, yes_or_first); // pay the 2 life
    assert_eq!(g.players[0].life, life0 - 2, "ward—pay 2 life");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    // My own creature: no ward from an opponent's Squelcher.
    let shock = hand(&mut g, 0, "Shock");
    let life0 = g.players[0].life;
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Object(mine)));
    run(&mut g, first);
    assert_eq!(g.players[0].life, life0);
}

#[test]
fn destiny_spinner_makes_enchantment_spells_uncounterable() {
    let mut g = game2();
    put(&mut g, 0, "Destiny Spinner");
    let ench = hand(&mut g, 0, "Sandwurm Convergence");
    let cs = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(ench));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(cs));
    act(&mut g, Action::Target(Target::Object(ench)));
    run(&mut g, first);
    assert_eq!(g.obj(ench).zone, Zone::Battlefield, "can't be countered");
    // The land: an X/X with X the enchantments you control (Spinner + Sandwurm = 2).
    let forest = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let spinner = named(&g, 0, "Destiny Spinner")[0];
    act(&mut g, Action::Activate(spinner, 0));
    run(&mut g, pick(vec![Target::Object(forest)]));
    assert!(g.types_of(forest).creature && g.types_of(forest).land);
    assert_eq!((g.power(forest), g.toughness(forest)), (2, 2));
    assert!(g.keywords(forest).has(Keywords::TRAMPLE) && g.keywords(forest).has(Keywords::HASTE));
}

#[test]
fn vishgraz_grows_with_each_opponents_poison() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let v = put(&mut g, 0, "Vishgraz, the Doomhive");
        assert_eq!(g.power(v), 3);
        for q in 1..n {
            g.players[q].poison = 2;
        }
        g.players[0].poison = 5; // its controller's own don't count
        assert_eq!(g.power(v), 3 + 2 * (n as i32 - 1));
        assert_eq!(g.toughness(v), 3 + 2 * (n as i32 - 1));
    }
    let mut g = game2();
    let v = hand(&mut g, 0, "Vishgraz, the Doomhive");
    cast_with(&mut g, v, first);
    assert_eq!(named(&g, 0, "Phyrexian Mite").len(), 3);
}

#[test]
fn eshki_counts_the_spells_power() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let e = put(&mut g, 0, "Eshki, Temur's Roar");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw"); // 6/6
        let before = life(&g);
        let cards = g.players[0].hand.len();
        cast_with(&mut g, maw, first);
        assert_eq!(g.obj(e).counters, 1);
        assert_eq!(g.players[0].hand.len(), cards, "cast one, drew one");
        for q in 1..n {
            assert_eq!(life(&g)[q], before[q] - 3, "Eshki's power after its counter");
        }
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let cards = g.players[0].hand.len();
        cast_with(&mut g, bears, first);
        assert_eq!(g.obj(e).counters, 2);
        assert_eq!(g.players[0].hand.len(), cards - 1, "power 2: no card");
    }
}

#[test]
fn raph_and_mikey_put_a_creature_in_attacking_and_the_regalia_a_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rm = put(&mut g, 0, "Raph & Mikey, Troublemakers");
        top(&mut g, 0, "Grizzly Bears");
        top(&mut g, 0, "Forest");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == rm))
            .unwrap();
        act(&mut g, a);
        act(&mut g, Action::FinishAttacks);
        run(&mut g, first);
        let bears = named(&g, 0, "Grizzly Bears");
        assert_eq!(bears.len(), 1);
        assert!(g.obj(bears[0]).tapped);
        assert!(
            g.combat.as_ref().unwrap().attackers.contains(&bears[0]),
            "tapped and attacking"
        );
        assert_eq!(
            g.def_of(*g.players[0].library.first().unwrap()).name,
            "Forest",
            "the rest on the bottom"
        );
    }
    let mut g = game2();
    let reg = put(&mut g, 0, "The Regalia");
    let crew = put(&mut g, 0, "Grizzly Bears");
    top(&mut g, 0, "Mountain");
    top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(reg, 0, crew)); // crew 1
    run(&mut g, first);
    assert!(g.types_of(reg).creature);
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(reg));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
    let mountain = named(&g, 0, "Mountain").into_iter().find(|&x| g.obj(x).tapped);
    assert!(mountain.is_some(), "the land enters tapped");
}

#[test]
fn slumbering_trudge_enters_with_three_minus_x_stun_counters() {
    for (x, stun, tapped) in [(0u8, 3, true), (2, 1, true), (3, 0, false)] {
        let mut g = game2();
        let t = hand(&mut g, 0, "Slumbering Trudge");
        act(&mut g, Action::CastX(t, x));
        run(&mut g, first);
        assert_eq!(g.obj(t).zone, Zone::Battlefield);
        assert_eq!(g.obj(t).stun, stun, "X = {x}");
        assert_eq!(g.obj(t).tapped, tapped, "X = {x}");
    }
}

#[test]
fn mana_sculpt_adds_the_mana_spent_with_a_wizard() {
    let mut g = game2();
    let maw = hand(&mut g, 0, "Colossal Dreadmaw");
    let sculpt = hand(&mut g, 1, "Mana Sculpt");
    let wiz = g
        .defs
        .iter()
        .position(|d| d.types.creature && !d.token && d.subtypes.iter().any(|s| s == "Wizard"))
        .expect("a Wizard");
    let w = g.add_card(1, wiz, Zone::Battlefield);
    g.objects[w.0 as usize].since_turn = 0;
    act(&mut g, Action::Cast(maw));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(sculpt));
    act(&mut g, Action::Target(Target::Object(maw)));
    run(&mut g, first);
    assert_eq!(g.obj(maw).zone, Zone::Graveyard);
    assert!(
        g.next_main_colorless.iter().any(|&(p, n, _, _)| p == 1 && n == 6),
        "{:?}",
        g.next_main_colorless
    );
}

#[test]
fn slash_pings_each_opponent_and_makes_a_mutant_when_attacking() {
    for n in [2, 4] {
        let mut g = multi(n);
        let slash = put(&mut g, 0, "Slash, Reptile Rampager");
        let before = life(&g);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        for q in 1..n {
            assert_eq!(life(&g)[q], before[q] - 2);
        }
        assert_eq!(life(&g)[0], before[0]);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == slash))
            .unwrap();
        act(&mut g, a);
        act(&mut g, Action::FinishAttacks);
        run(&mut g, first);
        assert_eq!(named(&g, 0, "Mutant").len(), 1);
    }
}

#[test]
fn warleaders_call_pumps_and_pings_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Warleader's Call");
        let before = life(&g);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!(g.power(bears), 3);
        for q in 1..n {
            assert_eq!(life(&g)[q], before[q] - 1);
        }
    }
}

#[test]
fn brokers_ascendancy_feeds_creatures_and_planeswalkers_at_your_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Brokers Ascendancy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::End && g.obj(bears).counters > 0);
    run(&mut g, first);
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn tainted_strike_grants_infect() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ts = hand(&mut g, 0, "Tainted Strike");
    cast_with(&mut g, ts, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    let life1 = g.players[1].life;
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].poison, 3);
    assert_eq!(g.players[1].life, life1);
}

#[test]
fn obelisk_of_urd_pumps_the_chosen_type() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let ob = hand(&mut g, 0, "Obelisk of Urd");
    cast_with(&mut g, ob, |g: &Game| {
        let l = g.legal_actions();
        if let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() {
            let i = options.iter().position(|t| t == "Bear").expect("Bear offered");
            return Action::Mode(i as u8);
        }
        l[0]
    });
    let pumped = [bears, elf]
        .iter()
        .filter(|&&c| g.power(c) > g.def_of(c).power)
        .count();
    assert_eq!(pumped, 1, "one creature type chosen");
}

// ---- batch 2 ----

#[test]
fn belladonna_took_counts_its_resolutions_each_turn() {
    let mut g = game2();
    put(&mut g, 0, "Belladonna Took");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let (life0, hand0) = (g.players[0].life, g.players[0].hand.len());
    let evo = hand(&mut g, 0, "Additive Evolution"); // one token
    cast_with(&mut g, evo, first);
    assert_eq!(g.players[0].life, life0 + 1, "first: 1 life");
    let vish = hand(&mut g, 0, "Vishgraz, the Doomhive"); // three Mites
    cast_with(&mut g, vish, first);
    assert_eq!(
        g.players[0].hand.len(),
        hand0 + 1,
        "second: a card (two added, two cast)"
    );
    assert_eq!(g.obj(bears).counters, 1, "third: a counter on each creature");
    assert_eq!(g.players[0].life, life0 + 1, "the fourth does nothing");
}

#[test]
fn brokers_confluence_may_repeat_modes() {
    let d = &set("CMD").unwrap().defs[cid("Brokers Confluence")];
    assert_eq!(d.modes.len(), 10, "every multiset of three modes");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bc = hand(&mut g, 0, "Brokers Confluence");
    // The multisets in order: 000 001 002 011 012 022 111 112 122 222; 3 is (proliferate, phase, phase).
    act(&mut g, Action::CastModal(bc, 3));
    act(&mut g, Action::Target(Target::Object(bears)));
    act(&mut g, Action::Target(Target::Object(elves)));
    run(&mut g, first);
    let out = |g: &Game, c: ObjId| g.phased_out.iter().any(|e| e.0 == c);
    assert!(out(&g, bears) && out(&g, elves), "phased out");
}

#[test]
fn dictate_of_the_twin_gods_doubles_every_sources_damage() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, n - 1, "Dictate of the Twin Gods");
        let before = life(&g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(n - 1)]));
        assert_eq!(life(&g)[n - 1], before[n - 1] - 6);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
        assert_eq!(life(&g)[0], before[0] - 6, "its controller too");
    }
}

#[test]
fn groundchuck_adds_green_for_each_land_tapped() {
    let mut g = game2();
    let forest = put(&mut g, 0, "Mountain");
    let before = g.mana_sources(0).iter().filter(|(x, _)| *x == forest).count();
    put(&mut g, 0, "Groundchuck & Dirtbag");
    let after: Vec<_> = g
        .mana_sources(0)
        .into_iter()
        .filter(|(x, _)| *x == forest)
        .collect();
    assert_eq!(after.len(), before + 1);
    assert!(after
        .iter()
        .any(|(_, m)| m.colors == [false, false, false, false, true]));
}

#[test]
fn vernal_equinox_lets_any_player_flash_creatures_and_enchantments() {
    let mut g = game2();
    put(&mut g, 0, "Vernal Equinox");
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let divination = hand(&mut g, 1, "Divination");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(bears)), "a creature at instant speed");
    assert!(!l.contains(&Action::Cast(divination)), "not a sorcery");
}

#[test]
fn kindred_charge_copies_the_chosen_type_with_haste() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    let kc = hand(&mut g, 0, "Kindred Charge");
    cast_with(&mut g, kc, |g: &Game| {
        if let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() {
            return Action::Mode(options.iter().position(|t| t == "Bear").unwrap() as u8);
        }
        g.legal_actions()[0]
    });
    let copies: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(copies.len(), 2);
    assert!(copies
        .iter()
        .all(|&c| g.def_of(c).name == "Grizzly Bears" && g.keywords(c).has(Keywords::HASTE)));
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(
        g.permanents(0).filter(|&x| g.is_token(x)).count(),
        0,
        "exiled at the end step"
    );
}

#[test]
fn march_of_the_world_ooze_sets_six_six_and_makes_elephants_off_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "March of the World Ooze");
        let elf = put(&mut g, 0, "Llanowar Elves");
        assert_eq!((g.power(elf), g.toughness(elf)), (6, 6));
        assert!(g.has_subtype(elf, "Ooze") && g.has_subtype(elf, "Elf"));
        let theirs = put(&mut g, 1, "Llanowar Elves");
        assert_eq!(g.power(theirs), 1);
        // An opponent's instant on my turn: an Elephant.
        let shock = hand(&mut g, n - 1, "Shock");
        advance(&mut g, |g| {
            g.pending == Pending::Priority(n - 1) && g.items.is_empty()
        });
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(0)));
        run(&mut g, first);
        let el = named(&g, 0, "Elephant");
        assert_eq!(el.len(), 1);
        assert_eq!(g.power(el[0]), 6, "the Elephant is a 6/6 Ooze too");
    }
}

#[test]
fn rhinos_rampage_destroys_an_artifact_only_on_excess() {
    // Bears get +1/+0 (3 power): 3 to a 1/1 is excess, 3 to a 1/3 is exactly lethal.
    for (theirs, ring_dies) in [("Llanowar Elves", true), ("Maritime Guard", false)] {
        let mut g = game2();
        let maw = put(&mut g, 0, "Grizzly Bears");
        let t = put(&mut g, 1, theirs);
        let ring = put(&mut g, 1, "Sol Ring");
        let rr = hand(&mut g, 0, "Rhino's Rampage");
        cast_with(
            &mut g,
            rr,
            pick(vec![Target::Object(maw), Target::Object(t), Target::Object(ring)]),
        );
        assert_eq!(g.obj(t).zone, Zone::Graveyard, "{theirs} dies to 3");
        assert_eq!(g.obj(ring).zone == Zone::Graveyard, ring_dies, "{theirs}");
    }
}

#[test]
fn valgavoth_triggers_on_an_opponents_first_life_loss_in_their_turn() {
    let mut g = game2();
    let v = put(&mut g, 0, "Valgavoth, Harrower of Souls");
    // My turn: an opponent losing life doesn't count.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(v).counters, 0);
    // Their turn: the first loss only.
    g.start_turn(4, 1);
    let hand0 = g.players[0].hand.len();
    for _ in 0..2 {
        let shock = hand(&mut g, 0, "Shock");
        advance(&mut g, |g| {
            g.pending == Pending::Priority(0) && g.items.is_empty()
        });
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(1)));
        run(&mut g, first);
    }
    assert_eq!(g.obj(v).counters, 1);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

#[test]
fn the_unagis_ward_lets_the_payer_choose_what_to_tap() {
    // Player 0 has one untapped Mountain (Bolt's {R}) and two more, and four Memnites: ward {4}
    // waterbend is paid with the helpers the player picks, then mana.
    let setup = |g: &mut Game| {
        let unagi = put(g, 1, "The Unagi of Kyoshi Island");
        only_lands(g, 0, "Mountain", 3);
        let crew: Vec<ObjId> = (0..4).map(|_| put(g, 0, "Memnite")).collect();
        let bolt = hand(g, 0, "Lightning Bolt");
        act(g, Action::Cast(bolt));
        act(g, Action::Target(Target::Object(unagi)));
        advance(g, |g| matches!(g.decision, Some(Decision::PayWard { .. })));
        act(g, Action::Yes);
        (unagi, crew)
    };
    let waterbend = |g: &Game| matches!(g.decision, Some(Decision::PayWithObjects { .. }));
    // Two Memnites, then the other {2} with mana (Yes).
    let mut g = game2();
    let (unagi, crew) = setup(&mut g);
    assert!(waterbend(&g));
    assert!(
        !g.legal_actions().contains(&Action::Yes),
        "{{4}} isn't payable with two lands alone"
    );
    act(&mut g, Action::Pick(crew[2]));
    act(&mut g, Action::Pick(crew[0]));
    assert!(g.legal_actions().contains(&Action::Yes));
    act(&mut g, Action::Yes);
    run(&mut g, first);
    assert!(g.obj(crew[0]).tapped && g.obj(crew[2]).tapped);
    assert!(
        !g.obj(crew[1]).tapped && !g.obj(crew[3]).tapped,
        "only the chosen ones"
    );
    assert_eq!(g.obj(unagi).damage, 3, "the Bolt resolved");
    // All four tapped: paid at the fourth, no mana.
    let mut g = game2();
    let (unagi, crew) = setup(&mut g);
    for &c in &crew {
        act(&mut g, Action::Pick(c));
    }
    run(&mut g, first);
    assert!(crew.iter().all(|&c| g.obj(c).tapped));
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count(),
        2
    );
    assert_eq!(g.obj(unagi).damage, 3);
    // Not paying: the Bolt is countered.
    let mut g = game2();
    let (unagi, crew) = setup(&mut g);
    act(&mut g, Action::No);
    run(&mut g, first);
    assert!(crew.iter().all(|&c| !g.obj(c).tapped));
    assert_eq!(g.obj(unagi).damage, 0, "countered");
}

#[test]
fn fynn_gives_two_poison_for_a_deathtouch_hit() {
    // With deathtouch as the damage is dealt: two poison counters.
    let mut g = game2();
    put(&mut g, 0, "Fynn, the Fangbearer");
    let nighthawk = put(&mut g, 0, "Vampire Nighthawk"); // flying, deathtouch, lifelink
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(nighthawk));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].poison, 2);
    // Without deathtouch: no trigger at all.
    let mut g = game2();
    put(&mut g, 0, "Fynn, the Fangbearer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].poison, 0);
    assert_eq!(g.players[1].life, 38);
}

#[test]
fn orcrist_makes_treasures_for_the_chosen_type() {
    let mut g = game2();
    let orc = put(&mut g, 0, "Orcrist, Goblin-cleaver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(orc, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::ChooseCreatureType { .. }))
    });
    let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() else {
        unreachable!()
    };
    act(
        &mut g,
        Action::Mode(options.iter().position(|t| t == "Bear").unwrap() as u8),
    );
    run(&mut g, first);
    assert_eq!(named(&g, 0, "Treasure").len(), 2);
}

#[test]
fn doors_of_durin_puts_a_revealed_creature_in_attacking() {
    let mut g = game2();
    put(&mut g, 0, "Doors of Durin");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves"); // an Elf: hexproof
    let top_card = top(&mut g, 0, "Maritime Guard"); // no trample of its own
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    // Scry 2: keep both on top (the first answer may bottom: answer No to bottoming).
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        match &g.decision {
            Some(Decision::May) => Action::Yes,
            Some(Decision::ScryOrder { kept, .. }) if kept.contains(&top_card) => Action::Pick(top_card),
            _ if l.contains(&Action::No) => Action::No,
            _ => l[0],
        }
    });
    if g.obj(top_card).zone == Zone::Battlefield {
        assert!(g.obj(top_card).tapped);
        assert!(g.combat.as_ref().unwrap().attackers.contains(&top_card));
        assert!(g.keywords(top_card).has(Keywords::HEXPROOF));
        assert!(!g.keywords(top_card).has(Keywords::TRAMPLE), "no Dwarf");
    } else {
        panic!("Maritime Guard stayed at {:?}", g.obj(top_card).zone);
    }
}

// ---- batch 3 ----

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn everything_comes_to_dust_spares_the_convokers_kin() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..7).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let elf = put(&mut g, 0, "Llanowar Elves"); // a mana source: doesn't convoke
    let their_bear = put(&mut g, 1, "Grizzly Bears");
    let their_maw = put(&mut g, 1, "Colossal Dreadmaw");
    let ring = put(&mut g, 1, "Sol Ring");
    only_lands(&mut g, 0, "Plains", 3);
    g.objects[elf.0 as usize].tapped = true;
    let dust = hand(&mut g, 0, "Everything Comes to Dust");
    assert!(
        g.legal_actions().contains(&Action::Cast(dust)),
        "seven Bears convoke for {{7}}"
    );
    cast_with(&mut g, dust, first);
    assert!(
        bears.iter().all(|&b| g.obj(b).zone == Zone::Battlefield),
        "convokers stay"
    );
    assert_eq!(g.obj(their_bear).zone, Zone::Battlefield, "a Bear shares a type");
    assert_eq!(g.obj(their_maw).zone, Zone::Exile);
    assert_eq!(g.obj(elf).zone, Zone::Exile, "didn't convoke");
    assert_eq!(g.obj(ring).zone, Zone::Exile, "all artifacts");
}

#[test]
fn winnowing_keeps_each_players_chosen_creatures_kin() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mut bears = Vec::new();
        let mut elves = Vec::new();
        for q in 0..n {
            bears.push(put(&mut g, q, "Grizzly Bears"));
            bears.push(put(&mut g, q, "Grizzly Bears"));
            elves.push(put(&mut g, q, "Llanowar Elves"));
        }
        let w = hand(&mut g, 0, "Winnowing");
        cast_with(&mut g, w, |g: &Game| {
            if let Some(Decision::PickOneOf { cards, .. }) = g.decision.clone() {
                // The caster chooses a Bear for each player.
                return Action::Pick(
                    *cards
                        .iter()
                        .find(|&&c| g.def_of(c).name == "Grizzly Bears")
                        .unwrap(),
                );
            }
            g.legal_actions()[0]
        });
        assert!(
            bears.iter().all(|&b| g.obj(b).zone == Zone::Battlefield),
            "Bears share a type"
        );
        assert!(
            elves.iter().all(|&e| g.obj(e).zone == Zone::Graveyard),
            "{n} seats"
        );
    }
}

#[test]
fn dazzling_theater_gives_creature_spells_convoke_and_prop_room_untaps() {
    let mut g = game2();
    let room = hand(&mut g, 0, "Dazzling Theater // Prop Room");
    cast_with(&mut g, room, first);
    assert_eq!(g.obj(room).zone, Zone::Battlefield);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    only_lands(&mut g, 0, "Plains", 0);
    let maw = hand(&mut g, 0, "Grizzly Bears");
    assert!(
        g.legal_actions().contains(&Action::Cast(maw)),
        "two green creatures convoke {{1}}{{G}}"
    );
    // Prop Room (the locked right door) does nothing yet; cast as its own half it untaps.
    let mut g = game2();
    let room = hand(&mut g, 0, "Dazzling Theater // Prop Room");
    act(&mut g, Action::CastOmen(room));
    run(&mut g, first);
    assert_eq!(g.obj(room).zone, Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(!g.obj(bears).tapped, "untapped in the other player's untap step");
}
