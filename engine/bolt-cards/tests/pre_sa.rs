//! NL Commander precons, lane SA. Scripts in src/scripts/pre_sa.rs. Helpers copied from
//! tests/pre_pb.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

/// A second draw this turn (the draw step was the first), as tests/trc_ta.rs.
fn second_draw(g: &mut Game) {
    let sailor = put(g, 0, "Spectral Sailor");
    act(g, Action::Activate(sailor, 0));
    settle(g);
}

// Parked (need bolt-core pieces; see the lane report). Commanders: Hakbal (each Merfolk explores;
// land from hand else draw), Sidar Jabari (eminence on an attack trigger), Kitt Kanto (tap two on
// each player's turn, reflexive goad), Dina (once-a-turn creature-sacrifice trigger; X = sacrificed
// power gain and counters), Zurgo Stormrender (token-leaves branch on "was attacking"), Ellivere
// (no Virtuous Role token), Osgir (two token copies of an exiled artifact card), Pantlaza (discover
// the entering Dinosaur's toughness once a turn), Anikthea (3/3 Zombie copy of a graveyard
// enchantment). Political Puppets: Arbiter of Knollridge (life becomes the highest), Azorius
// Guildmage (no activated-only ability target), Champion's Helm (hexproof while legendary),
// Chromeshell Crab (exchange control when turned face up), Court Hussar ({W} spent check),
// Crescendo of War (strife-counter pump for attackers / your blockers), Death by Dragons (each
// player but the target creates; no 5/5 Dragon token), Fog Bank and Guard Gomazoa (combat damage
// to/by self prevention static), Goblin Cadets (opponent gains control on block), Gomazoa (tuck
// self and blocked creatures), Insurrection (steal all creatures), Jötun Grunt (graveyard
// cumulative upkeep), Lash Out, Pollen Lullaby, Scattering Stroke, Whirlpool Whelm (clash), Martyr's
// Bond (shared-type sacrifice), Murmurs from Beyond (opponent picks), Numot (pay, then up to two
// lands), Prison Term (moving the Aura on an opponent's creature entering), Punishing Fire (opponent
// gains life graveyard trigger), Ruhan (random opponent, must attack), Spell Crumple (counter to
// library bottom), Spurnmage Advocate (two cards from an opponent's graveyard), Trade Secrets
// (repeat loop chosen by the opponent).
#[test]
fn every_lane_pre_sa_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_SA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn flametongue_kavu_deals_four_to_a_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let k = hand(&mut g, 0, "Flametongue Kavu");
    cast_with(&mut g, k, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn journey_to_nowhere_exiles_until_it_leaves() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let j = hand(&mut g, 0, "Journey to Nowhere");
    cast_with(&mut g, j, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    let j = named(&g, 0, "Journey to Nowhere")[0];
    let shatter = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, shatter, pick(vec![Target::Object(j)]));
    assert_eq!(
        named(&g, 1, "Grizzly Bears").len(),
        1,
        "back under its owner's control"
    );
}

#[test]
fn vision_skeins_each_player_draws_two() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Vision Skeins");
    let (a, b) = (g.players[0].hand.len(), g.players[1].hand.len());
    cast_with(&mut g, v, first);
    assert_eq!(
        (g.players[0].hand.len(), g.players[1].hand.len()),
        (a - 1 + 2, b + 2)
    );
}

#[test]
fn perilous_research_draws_two_then_sacrifices_a_permanent() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Perilous Research");
    let before = g.permanents(0).count();
    let h = g.players[0].hand.len();
    cast_with(&mut g, p, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
    assert_eq!(g.permanents(0).count(), before - 1);
}

#[test]
fn false_prophet_exiles_all_creatures_when_it_dies() {
    let mut g = game2();
    let fp = put(&mut g, 0, "False Prophet");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, fp, first);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn rapacious_one_makes_a_spawn_per_damage() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rapacious One");
    attack(&mut g, r, 1);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 5);
}

#[test]
fn breath_of_darigaaz_kicked_deals_four() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Breath of Darigaaz");
    act(&mut g, Action::CastKicked(b));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![36, 36]);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Breath of Darigaaz");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "1 damage unkicked");
    assert_eq!(life(&g), vec![35, 35]);
}

#[test]
fn brion_flings_the_sacrificed_creatures_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Brion Stoutarm");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(b, 0, angel));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 4);
    assert!(named(&g, 0, "Serra Angel").is_empty());
}

#[test]
fn dominus_of_fealty_borrows_a_permanent_on_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Dominus of Fealty");
    let angel = put(&mut g, 1, "Serra Angel");
    g.objects[angel.0 as usize].tapped = true;
    g.start_turn(5, 0);
    let mut guard = 0;
    while g.step != Step::Main1 {
        guard += 1;
        assert!(guard < 500);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                let l = g.legal_actions();
                if l.contains(&Action::Target(Target::Object(angel))) {
                    Action::Target(Target::Object(angel))
                } else {
                    yes_or_first(&g)
                }
            }
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(angel).controller, 0);
    assert!(!g.obj(angel).tapped);
    assert!(g.keywords(angel).has(Keywords::HASTE));
}
