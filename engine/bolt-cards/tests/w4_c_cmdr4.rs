//! Cards push 4, core lane cmdr4: precon commanders. Scripts in src/scripts/w4_c_cmdr4.rs; the rules
//! are bolt-core game/w4c_cmdr4.rs. Helpers copied from tests/w4_c_castcost.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, StackItem, StackKind, Step, Target,
    W4cAddcostAsk, W4cCmdr4Ask, Zone,
};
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any way to cast `c` is offered.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastFlashback(x)
            | Action::CastAlternative(x) | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
    })
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands of each basic type.
fn leave_each(g: &mut Game, p: usize, n: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// What the spell being cast asks now, if it does (lane addcost's questions).
fn cost_asked(g: &Game) -> Option<W4cAddcostAsk> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cAddcostPick(k),
            ..
        }) => Some(*k),
        _ => None,
    }
}

/// What this lane asks now, if it does.
fn asked(g: &Game) -> Option<W4cCmdr4Ask> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cCmdr4Pick(k),
            ..
        }) => Some(*k),
        _ => None,
    }
}

/// Answers this lane's questions with `picks` in order, anything else with the first legal answer.
fn picks(picks: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut picks = picks.into_iter();
    move |g: &Game| match asked(g) {
        Some(_) => picks.next().expect("an answer"),
        None => first(g),
    }
}

/// Chooses `targets` in order, then no more; anything else gets the first legal answer.
fn targets(targets: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut targets = targets.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => targets
            .next()
            .map_or(Action::No, |x| Action::Target(Target::Object(x))),
        _ => first(g),
    }
}

/// Declares `attacks` (attacker, player attacked) and stops with priority once blocks are declared.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let multi = Action::AttackPlayer(a, q);
        let a = if can(g, multi) { multi } else { Action::Attack(a) };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes, with no blocks, to `p`'s priority in the declare blockers step.
fn to_blocks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
}

/// An `n`-seat game led by `name`, cast from the command zone with `cast` for `mana` lands, then
/// put back there and cast again for {2} more (CR 903.8). It's on the battlefield as this returns.
fn cast_twice(n: usize, name: &str, cast: fn(ObjId) -> Action, mana: usize) -> (Game, ObjId) {
    let mut g = game_led_by(n, 5, name);
    g.multi_combat = n > 2;
    let c = g.commanders[0].expect("a commander");
    for tax in [0, 2] {
        leave_each(&mut g, 0, 5);
        assert!(can(&g, cast(c)), "{:?}", g.legal_actions());
        act(&mut g, cast(c));
        assert_eq!(tapped_lands(&g, 0), mana + tax, "{name}, {n} seats");
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        if tax == 0 {
            g.move_card(c, Zone::Graveyard);
            assert_eq!(zone(&g, c), Zone::Command);
        }
    }
    (g, c)
}

fn token_def(name: &str) -> usize {
    let defs = &set("CMD").unwrap().defs;
    defs.iter()
        .position(|d| d.token && d.name == name)
        .expect("a token")
}

/// A planeswalker for `p` with `loyalty` counters.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[x.0 as usize].attached_to = Some((to, zcc));
}

#[test]
fn supported_cards() {
    for name in bolt_cards::scripts::W4_C_CMDR4_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Prossh, Skyraider of Kher

#[test]
fn prossh_makes_a_kobold_for_each_mana_spent_tax_included() {
    for n in [2, 4] {
        let (mut g, prossh) = cast_twice(n, "Prossh, Skyraider of Kher", Action::Cast, 6);
        let kobolds = tokens(&g, 0, "Kobolds of Kher Keep");
        assert_eq!(kobolds.len(), 6 + 8);
        assert_eq!((g.power(kobolds[0]), g.toughness(kobolds[0])), (0, 1));
        assert!(
            !can(&g, Action::ActivateWith(prossh, 0, prossh)),
            "another creature"
        );
        act(&mut g, Action::ActivateWith(prossh, 0, kobolds[0]));
        settle(&mut g);
        assert_eq!((g.power(prossh), g.toughness(prossh)), (6, 5));
        assert_eq!(tokens(&g, 0, "Kobolds of Kher Keep").len(), 13);
    }
}

#[test]
fn prossh_countered_still_makes_its_kobolds() {
    let mut g = game2();
    let prossh = hand(&mut g, 0, "Prossh, Skyraider of Kher");
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(prossh));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(counter));
    run(&mut g, targets(vec![prossh]));
    assert_eq!(zone(&g, prossh), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Kobolds of Kher Keep").len(), 6);
}

// ---------------------------------------------------------------- Dogmeat, Ever Loyal

#[test]
fn dogmeat_mills_five_then_returns_an_aura_or_equipment() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dog = hand(&mut g, 0, "Dogmeat, Ever Loyal");
        let sword = library(&mut g, 0, "Bonesplitter");
        let aura = graveyard(&mut g, 0, "Rancor");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Bonesplitter");
        let size = g.players[0].library.len();
        act(&mut g, Action::Cast(dog));
        run(&mut g, |g| match asked(g) {
            Some(k) => {
                assert_eq!(k, W4cCmdr4Ask::AuraOrEquipmentToHand);
                assert_eq!(g.players[0].library.len(), size - 5);
                let l = g.legal_actions();
                assert!(l.contains(&Action::Pick(sword)), "the card just milled too");
                assert!(l.contains(&Action::Pick(aura)));
                assert_eq!(l.len(), 2, "not {bear:?} or {theirs:?}, and it isn't a may");
                Action::Pick(sword)
            }
            None => first(g),
        });
        assert_eq!((zone(&g, sword), zone(&g, aura)), (Zone::Hand, Zone::Graveyard));
    }
}

#[test]
fn dogmeat_makes_junk_for_each_enchanted_or_equipped_attacker() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Dogmeat, Ever Loyal");
        let [a, b, c, home] = [(); 4].map(|_| put(&mut g, 0, "Grizzly Bears"));
        let splitter = put(&mut g, 0, "Bonesplitter");
        let rancor = put(&mut g, 0, "Rancor");
        let second = put(&mut g, 0, "Rancor");
        attach(&mut g, splitter, a);
        attach(&mut g, rancor, b);
        attach(&mut g, second, home);
        attack(&mut g, &[(a, 1), (b, n - 1), (c, 1)]);
        to_blocks(&mut g, 0);
        assert_eq!(tokens(&g, 0, "Junk").len(), 2, "{n} seats");
    }
}

#[test]
fn dogmeat_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Dogmeat, Ever Loyal", Action::Cast, 3);
    }
}

// ---------------------------------------------------------------- Strefan, Maurer Progenitor

#[test]
fn strefan_makes_blood_for_each_player_who_lost_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Strefan, Maurer Progenitor");
        for q in [0, n - 1] {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            run(&mut g, |g| match g.pending {
                Pending::ChooseTarget(_) => Action::Target(Target::Player(q)),
                _ => first(g),
            });
        }
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(tokens(&g, 0, "Blood").len(), 2, "{n} seats");
        advance(&mut g, |g| g.turn == 5);
        assert_eq!(
            tokens(&g, 0, "Blood").len(),
            2,
            "no one lost life, and it's your end step only"
        );
    }
}

/// CR 800.4i: what a player who has left the game did is still known. (With two players the game
/// is over by then.)
#[test]
fn strefan_counts_a_player_who_lost_life_and_left() {
    let mut g = multi(4);
    put(&mut g, 0, "Strefan, Maurer Progenitor");
    g.players[2].life = 3;
    for q in [2, 1] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(q)),
            _ => first(g),
        });
    }
    assert_eq!(g.seats().count(), 3, "player 2 has left");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2);
    // Not again on your next turn, when nobody loses life.
    advance(&mut g, |g| g.turn > 4 && g.active == 0);
    advance(&mut g, |g| g.active != 0);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2);
}

/// Strefan attacking seat 1 of `n` with three Blood tokens and a Vampire and a Bear in hand, with the
/// attack trigger resolving.
fn strefan_attacks(n: usize, answers: impl Fn(&[ObjId], ObjId) -> Vec<Action>) -> (Game, ObjId, usize) {
    let mut g = multi(n);
    let strefan = put(&mut g, 0, "Strefan, Maurer Progenitor");
    let vampire = hand(&mut g, 0, "Vampire Nighthawk");
    hand(&mut g, 0, "Grizzly Bears");
    let blood = token_def("Blood");
    let bloods: Vec<ObjId> = (0..3).map(|_| g.add_card(0, blood, Zone::Battlefield)).collect();
    let mut answers = answers(&bloods, vampire).into_iter();
    attack(&mut g, &[(strefan, 1)]);
    run(&mut g, |g| match asked(g) {
        Some(_) => {
            let a = answers.next().expect("an answer");
            assert!(can(g, a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => first(g),
    });
    let left = tokens(&g, 0, "Blood").len();
    (g, vampire, left)
}

#[test]
fn strefan_trades_two_bloods_for_an_attacking_vampire() {
    for n in [2, 4] {
        let q = n - 1;
        let (g, vampire, left) = strefan_attacks(n, |b, v| {
            let mut a = vec![Action::Pick(b[2]), Action::Pick(b[0]), Action::Pick(v)];
            if n > 2 {
                a.push(Action::ChoosePlayer(q));
            }
            a
        });
        assert_eq!(left, 1);
        let combat = g.combat.as_ref().expect("combat");
        assert!(combat.attackers.contains(&vampire) && g.obj(vampire).tapped);
        if n > 2 {
            assert!(
                combat.attacked.contains(&(vampire, q)),
                "not only the player Strefan attacks"
            );
        }
        assert!(g.keywords(vampire).has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn strefans_vampire_can_attack_a_planeswalker() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let strefan = put(&mut g, 0, "Strefan, Maurer Progenitor");
        let vampire = hand(&mut g, 0, "Vampire Nighthawk");
        let blood = token_def("Blood");
        let bloods = [(); 2].map(|_| g.add_card(0, blood, Zone::Battlefield));
        let mine = walker(&mut g, 0, "Nahiri, the Lithomancer", 3);
        let theirs = walker(&mut g, q, "Lord Windgrace", 5);
        attack(&mut g, &[(strefan, 1)]);
        run(&mut g, |g| match asked(g) {
            Some(W4cCmdr4Ask::FirstBlood) => Action::Pick(bloods[0]),
            Some(W4cCmdr4Ask::SecondBlood) => Action::Pick(bloods[1]),
            Some(W4cCmdr4Ask::VampireFromHand) => Action::Pick(vampire),
            Some(k) => {
                assert_eq!(k, W4cCmdr4Ask::AttackWhat);
                assert_eq!(
                    g.legal_actions().len(),
                    n,
                    "each opponent and the one planeswalker"
                );
                assert!(!can(g, Action::Pick(mine)), "your own");
                Action::Pick(theirs)
            }
            None => first(g),
        });
        let combat = g.combat.as_ref().expect("combat");
        assert!(combat.attackers.contains(&vampire) && g.obj(vampire).tapped);
        assert!(combat.at_planeswalker.contains(&(vampire, theirs)));
        let before = life(&g);
        to_main2(&mut g, first);
        assert_eq!(g.obj(theirs).loyalty, 5 - 2, "{n} seats");
        if n > 2 {
            assert_eq!(life(&g)[q], before[q], "not the player");
        }
    }
}

#[test]
fn strefan_may_decline_either_half() {
    let (g, vampire, left) = strefan_attacks(2, |_, _| vec![Action::No]);
    assert_eq!((left, zone(&g, vampire)), (3, Zone::Hand));
    let answers = |b: &[ObjId], _| vec![Action::Pick(b[0]), Action::Pick(b[1]), Action::No];
    let (g, vampire, left) = strefan_attacks(2, answers);
    assert_eq!((left, zone(&g, vampire)), (1, Zone::Hand));
}

#[test]
fn strefan_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Strefan, Maurer Progenitor", Action::Cast, 4);
    }
}

// ---------------------------------------------------------------- Anikthea, Hand of Erebos

#[test]
fn anikthea_copies_an_enchantment_as_a_zombie_with_menace() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Anikthea, Hand of Erebos");
        let study = graveyard(&mut g, 0, "Rhystic Study");
        let aura = graveyard(&mut g, 0, "Pacifism");
        let theirs = graveyard(&mut g, 1, "Rhystic Study");
        act(&mut g, Action::Cast(card));
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => {
                assert_eq!(object_targets(g), [study], "not {aura:?} or {theirs:?}");
                assert!(can(g, Action::No), "up to one");
                Action::Target(Target::Object(study))
            }
            _ => first(g),
        });
        assert_eq!(zone(&g, study), Zone::Exile);
        let copy = tokens(&g, 0, "Rhystic Study")[0];
        assert_eq!((g.power(copy), g.toughness(copy)), (3, 3));
        assert!(g.types_of(copy).creature && g.types_of(copy).enchantment);
        assert!(g.has_subtype(copy, "Zombie"));
        assert_eq!(g.def_of(copy).colors, [false, false, true, false, false]);
        assert!(g.keywords(copy).has(Keywords::MENACE) && g.keywords(card).has(Keywords::MENACE));
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 1, "Courser of Kruphix");
        assert!(!g.keywords(bear).has(Keywords::MENACE) && !g.keywords(other).has(Keywords::MENACE));
    }
}

#[test]
fn anikthea_triggers_as_she_attacks_too() {
    let mut g = game2();
    let card = put(&mut g, 0, "Anikthea, Hand of Erebos");
    let study = graveyard(&mut g, 0, "Rhystic Study");
    attack(&mut g, &[(card, 1)]);
    run(&mut g, targets(vec![study]));
    assert_eq!(tokens(&g, 0, "Rhystic Study").len(), 1);
}

#[test]
fn anikthea_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Anikthea, Hand of Erebos", Action::Cast, 5);
    }
}

// ---------------------------------------------------------------- Nahiri, the Lithomancer

#[test]
fn nahiri_attaches_an_equipment_to_the_new_soldier() {
    for n in [2, 4] {
        for equip in [true, false] {
            let mut g = multi(n);
            let nahiri = walker(&mut g, 0, "Nahiri, the Lithomancer", 3);
            let loyalty = g.obj(nahiri).loyalty;
            let splitter = put(&mut g, 0, "Bonesplitter");
            let theirs = put(&mut g, 1, "Bonesplitter");
            act(&mut g, Action::Loyalty(nahiri, 0));
            run(&mut g, |g| match asked(g) {
                Some(k) => {
                    assert_eq!(k, W4cCmdr4Ask::EquipmentForToken);
                    assert!(!can(g, Action::Pick(theirs)) && can(g, Action::No));
                    if equip {
                        Action::Pick(splitter)
                    } else {
                        Action::No
                    }
                }
                None => first(g),
            });
            let kor = tokens(&g, 0, "Kor Soldier")[0];
            assert_eq!(g.power(kor), if equip { 3 } else { 1 });
            assert_eq!(g.obj(nahiri).loyalty, loyalty + 2);
        }
    }
}

#[test]
fn nahiri_attaches_it_to_the_soldier_you_choose_of_two() {
    for n in [2, 4] {
        for k in [0, 1] {
            let mut g = multi(n);
            put(&mut g, 0, "Anointed Procession");
            let nahiri = walker(&mut g, 0, "Nahiri, the Lithomancer", 3);
            let splitter = put(&mut g, 0, "Bonesplitter");
            act(&mut g, Action::Loyalty(nahiri, 0));
            let mut asks = Vec::new();
            run(&mut g, |g| match asked(g) {
                Some(W4cCmdr4Ask::EquipmentForToken) => Action::Pick(splitter),
                Some(a) => {
                    asks.push(a);
                    let kors = tokens(g, 0, "Kor Soldier");
                    assert_eq!(g.legal_actions().len(), 2);
                    Action::Pick(kors[k])
                }
                None => first(g),
            });
            assert_eq!(asks, [W4cCmdr4Ask::WhichToken]);
            let powers: Vec<i32> = tokens(&g, 0, "Kor Soldier").iter().map(|&x| g.power(x)).collect();
            assert_eq!(powers, if k == 0 { [3, 1] } else { [1, 3] });
        }
    }
}

#[test]
fn nahiri_puts_an_equipment_from_hand_or_graveyard() {
    for from in 0..3 {
        let mut g = game2();
        let nahiri = walker(&mut g, 0, "Nahiri, the Lithomancer", 3);
        let held = hand(&mut g, 0, "Bonesplitter");
        let dead = graveyard(&mut g, 0, "Loxodon Warhammer");
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Loyalty(nahiri, 1));
        run(&mut g, |g| match asked(g) {
            Some(_) => {
                assert!(!can(g, Action::Pick(ring)));
                [Action::Pick(held), Action::Pick(dead), Action::No][from]
            }
            None => first(g),
        });
        assert_eq!(zone(&g, held) == Zone::Battlefield, from == 0);
        assert_eq!(zone(&g, dead) == Zone::Battlefield, from == 1);
    }
}

#[test]
fn nahiri_forges_the_blade() {
    let mut g = game2();
    let nahiri = walker(&mut g, 0, "Nahiri, the Lithomancer", 3);
    assert!(!can(&g, Action::Loyalty(nahiri, 2)));
    g.objects[nahiri.0 as usize].loyalty = 10;
    act(&mut g, Action::Loyalty(nahiri, 2));
    settle(&mut g);
    let blade = tokens(&g, 0, "Stoneforged Blade")[0];
    let bear = put(&mut g, 0, "Grizzly Bears");
    leave_each(&mut g, 0, 0);
    act(&mut g, Action::Activate(blade, 0)); // equip {0}, with no mana
    run(&mut g, targets(vec![bear]));
    assert_eq!((g.power(bear), g.toughness(bear)), (7, 7));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert!(g.keywords(blade).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn nahiri_from_the_command_zone() {
    for n in [2, 4] {
        let (g, c) = cast_twice(n, "Nahiri, the Lithomancer", Action::Cast, 5);
        assert_eq!(g.obj(c).loyalty, 3);
    }
}

// ---------------------------------------------------------------- Lord Windgrace

#[test]
fn windgrace_draws_two_for_a_land() {
    for n in [2, 4] {
        for land in [true, false] {
            let mut g = multi(n);
            let lord = walker(&mut g, 0, "Lord Windgrace", 5);
            let plains = hand(&mut g, 0, "Plains");
            let bear = hand(&mut g, 0, "Grizzly Bears");
            let cards = g.players[0].hand.len();
            let what = if land { plains } else { bear };
            act(&mut g, Action::Loyalty(lord, 0));
            run(&mut g, picks(vec![Action::Pick(what)]));
            assert_eq!(zone(&g, what), Zone::Graveyard);
            assert_eq!(g.players[0].hand.len(), cards - 1 + if land { 2 } else { 1 });
        }
    }
}

#[test]
fn windgrace_draws_with_nothing_to_discard() {
    let mut g = game2();
    let lord = walker(&mut g, 0, "Lord Windgrace", 5);
    for x in g.players[0].hand.clone() {
        g.move_card(x, Zone::Graveyard);
    }
    act(&mut g, Action::Loyalty(lord, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn windgrace_returns_up_to_two_lands() {
    let mut g = game2();
    let lord = walker(&mut g, 0, "Lord Windgrace", 5);
    let lands = [(); 3].map(|_| graveyard(&mut g, 0, "Plains"));
    graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(lord, 1));
    assert_eq!(object_targets(&g), lands);
    run(&mut g, targets(vec![lands[0], lands[2]]));
    let back = lands.map(|x| zone(&g, x) == Zone::Battlefield);
    assert_eq!(back, [true, false, true]);
}

/// The first target sees the second one enter, and a land that was there sees both. (The second
/// target seeing the first one needs lane bugs19: CR 603.6a.)
#[test]
fn windgraces_lands_are_seen_as_they_enter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lord = walker(&mut g, 0, "Lord Windgrace", 5);
        put(&mut g, 0, "Wastes"); // six names
        let field = graveyard(&mut g, 0, "Field of the Dead");
        let wilds = graveyard(&mut g, 0, "Evolving Wilds");
        act(&mut g, Action::Loyalty(lord, 1));
        run(&mut g, targets(vec![field, wilds]));
        assert_eq!([field, wilds].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
        assert_eq!(tokens(&g, 0, "Zombie").len(), 2, "itself and the other");
        // With only one target left, that one still comes back.
        g.move_card(lord, Zone::Exile);
        let lord = walker(&mut g, 0, "Lord Windgrace", 5);
        let more = [(); 2].map(|_| graveyard(&mut g, 0, "Plains"));
        act(&mut g, Action::Loyalty(lord, 1));
        for x in more {
            act(&mut g, Action::Target(Target::Object(x)));
        }
        g.move_card(more[0], Zone::Exile);
        settle(&mut g);
        assert_eq!(more.map(|x| zone(&g, x)), [Zone::Exile, Zone::Battlefield]);
        assert_eq!(tokens(&g, 0, "Zombie").len(), 3, "the Field sees it");
    }
}

#[test]
fn windgrace_destroys_six_and_makes_cat_warriors() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lord = walker(&mut g, 0, "Lord Windgrace", 5);
        g.objects[lord.0 as usize].loyalty = 12;
        let theirs: Vec<ObjId> = (0..7).map(|i| put(&mut g, 1 + i % (n - 1), "Sol Ring")).collect();
        act(&mut g, Action::Loyalty(lord, 2));
        assert!(named(&g, 1, "Plains")
            .iter()
            .all(|x| !object_targets(&g).contains(x)));
        run(&mut g, targets(theirs[..6].to_vec()));
        let gone: Vec<bool> = theirs.iter().map(|&x| zone(&g, x) == Zone::Graveyard).collect();
        assert_eq!(gone, [true, true, true, true, true, true, false]);
        let cats = tokens(&g, 0, "Cat Warrior");
        assert_eq!((cats.len(), g.power(cats[0])), (6, 2));
        assert!(cats.iter().all(|&x| g.keywords(x).has(Keywords::FORESTWALK)));
        assert_eq!(g.obj(lord).loyalty, 1);
    }
}

#[test]
fn windgrace_from_the_command_zone() {
    for n in [2, 4] {
        let (g, c) = cast_twice(n, "Lord Windgrace", Action::Cast, 5);
        assert_eq!(g.obj(c).loyalty, 5);
    }
}

// ---------------------------------------------------------------- Esika // The Prismatic Bridge

const ESIKA: &str = "Esika, God of the Tree // The Prismatic Bridge";

#[test]
fn esika_gives_other_legends_vigilance_and_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Prossh, Skyraider of Kher");
        let theirs = put(&mut g, n - 1, "Prossh, Skyraider of Kher");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let vigilance = |g: &Game, x| g.keywords(x).has(Keywords::VIGILANCE);
        let esika = put(&mut g, 0, ESIKA);
        assert!(vigilance(&g, esika) && vigilance(&g, mine));
        assert!(!vigilance(&g, bear) && !vigilance(&g, theirs));
        // A Plains, Esika and the other legend: not the four mana of {2}{G}{G} until a Forest helps.
        leave_each(&mut g, 0, 0);
        let plains = named(&g, 0, "Plains")[0];
        g.objects[plains.0 as usize].tapped = false;
        let eidolon = hand(&mut g, 0, "Eidolon of Blossoms");
        assert!(!can(&g, Action::Cast(eidolon)), "three mana");
        let forest = named(&g, 0, "Forest")[0];
        g.objects[forest.0 as usize].tapped = false;
        act(&mut g, Action::Cast(eidolon));
        assert!(g.obj(esika).tapped && g.obj(mine).tapped && !g.obj(bear).tapped);
    }
}

/// The abilities of `x` that player 0 can activate now.
fn usable(g: &Game, x: ObjId) -> Vec<usize> {
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| match a {
        Action::Activate(y, n) if y == x => Some(n),
        _ => None,
    })
    .collect()
}

/// The colors of each mana `x` makes when it's tapped to pay.
fn made(g: &Game, x: ObjId) -> Vec<[bool; 5]> {
    let v = g.mana_sources(0).into_iter();
    v.filter(|s| s.0 == x).map(|s| s.1.colors).collect()
}

/// A legend's own mana ability and the one Esika gives it stay two abilities: one tap makes the
/// mana of one of them, as that one says.
#[test]
fn esikas_mana_isnt_mixed_with_a_legends_own() {
    for n in [2, 4] {
        // "{T}: Add {C} for each Halfling you control."
        let mut g = multi(n);
        let esika = put(&mut g, 0, ESIKA);
        let hobbits = put(&mut g, 0, "The Notary Hobbits");
        put(&mut g, 0, "Shire Shirriff");
        put(&mut g, 0, "Archivist of Oghma");
        assert_eq!(made(&g, hobbits), [[false; 5]; 3], "{{C}}{{C}}{{C}}");
        assert_eq!(made(&g, esika), [[true; 5]]);
        let given = usable(&g, hobbits);
        assert_eq!(given.len(), 1);
        act(&mut g, Action::Activate(hobbits, given[0]));
        settle(&mut g);
        assert!(g.obj(hobbits).tapped);
        assert_eq!(g.players[0].pool.len(), 1, "one mana of any color");
        assert_eq!(g.players[0].pool[0].colors, [true; 5]);
        assert!(usable(&g, hobbits).is_empty() && made(&g, hobbits).is_empty());
    }
}

#[test]
fn esikas_mana_has_no_restriction_of_the_legends_own() {
    for n in [2, 4] {
        for (legend, spell, land) in [
            // "Spend this mana only to cast an artifact spell ..."
            ("Osgood, Operation Double", "Grizzly Bears", Some("Forest")),
            // "... Spend this mana only to cast creature spells ..."
            ("Gwenna, Eyes of Gaea", "Lightning Bolt", None),
        ] {
            let mut g = multi(n);
            let esika = put(&mut g, 0, ESIKA);
            let x = put(&mut g, 0, legend);
            let card = hand(&mut g, 0, spell);
            leave_each(&mut g, 0, 0);
            tap(&mut g, esika);
            if let Some(land) = land {
                let l = named(&g, 0, land)[0];
                g.objects[l.0 as usize].tapped = false;
            }
            assert!(
                !can(&g, Action::Cast(card)),
                "{legend}'s own mana can't pay for it"
            );
            let given = usable(&g, x);
            assert_eq!(given.len(), 1, "{legend}");
            act(&mut g, Action::Activate(x, given[0]));
            settle(&mut g);
            act(&mut g, Action::Cast(card));
            let face = Target::Player(1);
            run(&mut g, pick(vec![face]));
            assert_ne!(zone(&g, card), Zone::Hand, "{legend}");
        }
    }
}

/// A copy with exceptions keeps them as Esika gives it an ability.
#[test]
fn esika_gives_a_changed_copy_mana_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = put(&mut g, 0, "Anikthea, Hand of Erebos");
        let sythis = graveyard(&mut g, 0, "Sythis, Harvest's Hand");
        attack(&mut g, &[(card, 1)]);
        run(&mut g, targets(vec![sythis]));
        let copy = tokens(&g, 0, "Sythis, Harvest's Hand")[0];
        g.objects[copy.0 as usize].since_turn = 0;
        assert!(made(&g, copy).is_empty());
        let esika = put(&mut g, 0, ESIKA);
        assert_eq!(made(&g, copy), [[true; 5]]);
        assert_eq!((g.power(copy), g.toughness(copy)), (3, 3));
        assert!(g.has_subtype(copy, "Zombie") && g.keywords(copy).has(Keywords::VIGILANCE));
        assert_eq!(g.def_of(copy).colors, [false, false, true, false, false]);
        // Without Esika they have it no more.
        g.move_card(esika, Zone::Exile);
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(made(&g, copy).is_empty());
        assert_eq!(g.power(copy), 3);
    }
}

#[test]
fn the_bridge_reveals_until_a_creature_or_planeswalker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bridge = hand(&mut g, 0, ESIKA);
        act(&mut g, Action::CastModal(bridge, 1));
        assert_eq!(tapped_lands(&g, 0), 5);
        settle(&mut g);
        assert_eq!(g.def_of(bridge).name, "The Prismatic Bridge");
        advance(&mut g, |g| g.active == n - 1 && g.step == Step::Main1);
        let deep = library(&mut g, 0, "Grizzly Bears");
        let walker = library(&mut g, 0, "Nahiri, the Lithomancer");
        let rings = [(); 2].map(|_| library(&mut g, 0, "Sol Ring"));
        advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
        assert_eq!(zone(&g, walker), Zone::Battlefield);
        let library = &g.players[0].library;
        assert!(library[..2].iter().all(|x| rings.contains(x)), "on the bottom");
        assert!(
            library.contains(&deep) || g.players[0].hand.contains(&deep),
            "not reached"
        );
    }
}

#[test]
fn esika_is_cast_from_the_command_zone_as_either_face() {
    for n in [2, 4] {
        let (g, c) = cast_twice(n, ESIKA, Action::Cast, 3);
        assert_eq!(g.def_of(c).name, ESIKA);
        let (mut g, c) = cast_twice(n, ESIKA, |c| Action::CastModal(c, 1), 5);
        assert_eq!(g.def_of(c).name, "The Prismatic Bridge");
        // One tax for both faces.
        g.move_card(c, Zone::Graveyard);
        leave_each(&mut g, 0, 5);
        act(&mut g, Action::Cast(c));
        assert_eq!(tapped_lands(&g, 0), 3 + 4);
        settle(&mut g);
        assert_eq!(g.def_of(c).name, ESIKA);
    }
}

#[test]
fn the_bridge_needs_its_five_colors_and_the_tax() {
    let mut g = game_led_by(2, 5, ESIKA);
    let c = g.commanders[0].expect("a commander");
    leave_each(&mut g, 0, 1);
    assert!(can(&g, Action::CastModal(c, 1)));
    g.objects[c.0 as usize].command_zone_casts = 1;
    assert!(!can(&g, Action::CastModal(c, 1)), "{{2}} more");
    leave_each(&mut g, 0, 2);
    assert!(can(&g, Action::CastModal(c, 1)) && can(&g, Action::Cast(c)));
}

// ---------------------------------------------------------------- Jared Carthalion

#[test]
fn jared_makes_a_kavu_of_all_colors() {
    for n in [2, 4] {
        let mut g = multi(n);
        let jared = walker(&mut g, 0, "Jared Carthalion", 5);
        act(&mut g, Action::Loyalty(jared, 0));
        settle(&mut g);
        let kavu = tokens(&g, 0, "Kavu")[0];
        assert_eq!((g.power(kavu), g.toughness(kavu)), (3, 3));
        assert!(g.keywords(kavu).has(Keywords::TRAMPLE));
        assert_eq!(g.def_of(kavu).colors, [true; 5]);
        assert_eq!(g.obj(jared).loyalty, 6);
    }
}

#[test]
fn jared_counts_the_colors_of_each_target() {
    for n in [2, 4] {
        let mut g = multi(n);
        let jared = walker(&mut g, 0, "Jared Carthalion", 5);
        let dragon = put(&mut g, 0, "Prossh, Skyraider of Kher");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(jared, 1));
        run(&mut g, targets(vec![dragon, bear]));
        assert_eq!([dragon, bear, other].map(|x| counters(&g, x)), [3, 1, 0]);
        let mut g = multi(n);
        let jared = walker(&mut g, 0, "Jared Carthalion", 5);
        let thopter = put(&mut g, 0, "Ornithopter");
        act(&mut g, Action::Loyalty(jared, 1));
        run(&mut g, targets(vec![thopter]));
        assert_eq!(counters(&g, thopter), 0, "no color");
    }
}

#[test]
fn jared_returns_a_multicolored_card() {
    for all_colors in [true, false] {
        let mut g = game2();
        let jared = walker(&mut g, 0, "Jared Carthalion", 7);
        assert!(!can(&g, Action::Loyalty(jared, 2)), "no target");
        let five = graveyard(&mut g, 0, "The Ur-Dragon");
        let three = graveyard(&mut g, 0, "Prossh, Skyraider of Kher");
        graveyard(&mut g, 0, "Grizzly Bears");
        let cards = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(jared, 2));
        assert_eq!(object_targets(&g), [five, three]);
        let card = if all_colors { five } else { three };
        run(&mut g, targets(vec![card]));
        assert_eq!(zone(&g, card), Zone::Hand);
        assert_eq!(g.players[0].hand.len(), cards + if all_colors { 2 } else { 1 });
        assert_eq!(tokens(&g, 0, "Treasure").len(), if all_colors { 2 } else { 0 });
    }
}

#[test]
fn jared_from_the_command_zone() {
    for n in [2, 4] {
        let (g, c) = cast_twice(n, "Jared Carthalion", Action::Cast, 5);
        assert_eq!(g.obj(c).loyalty, 5);
    }
}

// ---------------------------------------------------------------- Gavi, Nest Warden

/// The number of `c`'s cycling ability.
fn cycling(g: &Game, c: ObjId) -> usize {
    let abilities = &g.def_of(c).activated;
    abilities
        .iter()
        .position(|a| a.from_hand_discard)
        .expect("cycling")
}

#[test]
fn gavi_cycles_the_first_card_each_turn_for_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Gavi, Nest Warden");
        let [a, b, c] = [(); 3].map(|_| hand(&mut g, 0, "Tranquil Thicket"));
        let k = cycling(&g, a);
        leave_each(&mut g, 0, 0);
        let cards = g.players[0].hand.len();
        assert!(can(&g, Action::Activate(a, k)) && can(&g, Action::Activate(b, k)));
        act(&mut g, Action::Activate(a, k)); // {G} can't be paid: nothing to ask
        assert_eq!(asked(&g), None);
        settle(&mut g);
        assert_eq!((zone(&g, a), g.players[0].hand.len()), (Zone::Graveyard, cards));
        assert!(!can(&g, Action::Activate(b, k)), "the first card only");
        // The next turn, another player's: free again, or for {G}.
        advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
        leave_each(&mut g, 0, 1);
        act(&mut g, Action::Activate(b, k));
        assert_eq!(asked(&g), Some(W4cCmdr4Ask::FreeCycling));
        act(&mut g, Action::Yes);
        settle(&mut g);
        assert_eq!((zone(&g, b), tapped_lands(&g, 0)), (Zone::Graveyard, 20));
        assert_eq!(tokens(&g, 0, "Dinosaur Cat").len(), 0, "one card drawn this turn");
        act(&mut g, Action::Activate(c, k));
        assert_eq!(asked(&g), None);
        assert_eq!(tapped_lands(&g, 0), 21, "{{G}} for the second");
        settle(&mut g);
        let cat = tokens(&g, 0, "Dinosaur Cat")[0];
        assert_eq!((g.power(cat), g.toughness(cat)), (2, 2));
        assert_eq!(g.def_of(cat).colors, [true, false, false, true, false]);
    }
}

#[test]
fn gavi_counts_a_card_cycled_for_its_cost_or_before_she_came() {
    for before in [true, false] {
        let mut g = game2();
        library(&mut g, 0, "Gavi, Nest Warden");
        let [a, b] = [(); 2].map(|_| hand(&mut g, 0, "Tranquil Thicket"));
        let k = cycling(&g, a);
        if !before {
            put(&mut g, 0, "Gavi, Nest Warden");
        }
        act(&mut g, Action::Activate(a, k));
        if !before {
            act(&mut g, Action::No);
        }
        assert_eq!(tapped_lands(&g, 0), 1);
        settle(&mut g);
        if before {
            put(&mut g, 0, "Gavi, Nest Warden");
        }
        leave_each(&mut g, 0, 0);
        assert!(!can(&g, Action::Activate(b, k)));
    }
}

#[test]
fn gavi_replaces_x_and_life_in_a_cycling_cost() {
    let mut g = game2();
    put(&mut g, 0, "Gavi, Nest Warden");
    let typhoon = hand(&mut g, 0, "Shark Typhoon");
    let wraith = hand(&mut g, 0, "Street Wraith");
    let (x, w) = (cycling(&g, typhoon), cycling(&g, wraith));
    let mut h = g.clone();
    act(&mut g, Action::Activate(typhoon, x)); // {0}: X is 0, so the Shark is a 0/0
    settle(&mut g);
    assert_eq!((tapped_lands(&g, 0), zone(&g, typhoon)), (0, Zone::Graveyard));
    assert_eq!(tokens(&g, 0, "Shark").len(), 0);
    act(&mut h, Action::Activate(wraith, w));
    act(&mut h, Action::Yes);
    settle(&mut h);
    assert_eq!((life(&h)[0], zone(&h, wraith)), (40, Zone::Graveyard));
}

#[test]
fn gavi_is_only_for_her_controller() {
    let mut g = multi(4);
    put(&mut g, 1, "Gavi, Nest Warden");
    let a = hand(&mut g, 0, "Tranquil Thicket");
    leave_each(&mut g, 0, 0);
    let k = cycling(&g, a);
    assert!(!can(&g, Action::Activate(a, k)));
}

#[test]
fn gavi_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Gavi, Nest Warden", Action::Cast, 5);
    }
}

// ---------------------------------------------------------------- Anhelo, the Painter

/// Targets the players `who` in order; anything else gets the first legal answer.
fn at_players(who: Vec<usize>) -> impl FnMut(&Game) -> Action {
    let mut who = who.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        let yes = Action::Yes; // new targets for the copy
        match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(who.next().expect("another target"))),
            _ if l.contains(&yes) => yes,
            _ => l[0],
        }
    }
}

#[test]
fn anhelo_gives_the_first_instant_casualty() {
    for n in [2, 4] {
        let mut g = multi(n);
        let anhelo = put(&mut g, 0, "Anhelo, the Painter");
        assert!(g.keywords(anhelo).has(Keywords::DEATHTOUCH));
        let bear = put(&mut g, 0, "Grizzly Bears");
        let small = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let next = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        while cost_asked(&g).is_none() {
            assert!(matches!(g.pending, Pending::ChooseTarget(_)));
            act(&mut g, Action::Target(Target::Player(1)));
        }
        assert_eq!(cost_asked(&g), Some(W4cAddcostAsk::Casualty));
        assert!(can(&g, Action::No) && can(&g, Action::Pick(bear)));
        assert!(!can(&g, Action::Pick(small)), "power 2 or greater");
        assert!(!can(&g, Action::Pick(theirs)));
        act(&mut g, Action::Pick(bear));
        run(&mut g, at_players(vec![n - 1, n - 1]));
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        let lost: i32 = life(&g).iter().map(|l| 40 - l).sum();
        assert_eq!(lost, 6, "the spell and its copy");
        assert!(life(&g)[n - 1] < 40);
        act(&mut g, Action::Cast(next));
        assert_eq!(cost_asked(&g), None, "only the first");
        run(&mut g, at_players(vec![1]));
        assert_eq!(cost_asked(&g), None);
    }
}

#[test]
fn anhelo_waits_for_an_instant_or_sorcery() {
    let mut g = game2();
    put(&mut g, 0, "Anhelo, the Painter");
    let ring = hand(&mut g, 0, "Sol Ring");
    let study = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(ring));
    assert_eq!(cost_asked(&g), None);
    settle(&mut g);
    act(&mut g, Action::Cast(study));
    assert_eq!(cost_asked(&g), Some(W4cAddcostAsk::Casualty));
    let cards = g.players[0].hand.len();
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 2, "declined: drawn once");
}

#[test]
fn anhelo_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Anhelo, the Painter", Action::Cast, 3);
    }
}

// ---------------------------------------------------------------- Ulalek, Fused Atrocity

#[test]
fn ulalek_is_paid_with_colorless_or_colored_mana() {
    let mut g = game2();
    let ulalek = hand(&mut g, 0, "Ulalek, Fused Atrocity");
    assert_eq!(g.def_of(ulalek).colors, [false; 5], "devoid");
    assert_eq!(g.def_of(ulalek).color_identity, [true; 5]);
    assert_eq!(g.def_of(ulalek).cost.mana_value(), 5);
    leave_each(&mut g, 0, 1);
    assert!(can(&g, Action::Cast(ulalek)), "one of each color");
    for land in ["Swamp", "Forest"] {
        for x in named(&g, 0, land) {
            tap(&mut g, x);
        }
    }
    put(&mut g, 0, "Wastes");
    assert!(!can(&g, Action::Cast(ulalek)), "four mana");
    let plains = named(&g, 0, "Plains")[1];
    g.objects[plains.0 as usize].tapped = false;
    assert!(
        !can(&g, Action::Cast(ulalek)),
        "{{W}}{{W}} doesn't pay {{C/B}} or {{C/G}}"
    );
    tap(&mut g, plains);
    put(&mut g, 0, "Wastes");
    act(&mut g, Action::Cast(ulalek));
    settle(&mut g);
    assert_eq!(zone(&g, ulalek), Zone::Battlefield);
}

/// Ulalek, Prossh's ability and a Bolt at player 1 on the stack, then Elder Deep-Fiend cast.
fn ulalek_stack(n: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    put(&mut g, 0, "Ulalek, Fused Atrocity");
    for _ in 0..12 {
        put(&mut g, 0, "Wastes");
    }
    let prossh = put(&mut g, 0, "Prossh, Skyraider of Kher");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let fiend = hand(&mut g, 0, "Elder Deep-Fiend");
    act(&mut g, Action::ActivateWith(prossh, 0, bear));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(can(&g, Action::Cast(fiend)), "flash");
    act(&mut g, Action::Cast(fiend));
    (g, prossh)
}

/// `ulalek_stack`, played on: `pay` for Ulalek's trigger or not; what's asked about the order is
/// answered with the last choice.
fn ulalek_copies(n: usize, pay: bool) -> (Game, ObjId, Vec<usize>) {
    let (mut g, prossh) = ulalek_stack(n);
    let mut orders = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if asked(g) == Some(W4cCmdr4Ask::CopyNext) {
            assert_eq!(l.len(), g.w4cm_to_copy().len());
            orders.push(l.len());
            return l[l.len() - 1];
        }
        let face = Action::Target(Target::Player(1));
        if l.contains(&face) {
            face
        } else if pay {
            yes_or_first(g)
        } else {
            no_or_first(g)
        }
    });
    (g, prossh, orders)
}

#[test]
fn ulalek_copies_the_spells_then_the_abilities() {
    for n in [2, 4] {
        let (g, prossh, orders) = ulalek_copies(n, true);
        assert_eq!(orders.first(), Some(&2), "two spells, in the order you choose");
        assert_eq!(life(&g)[1], 40 - 6, "the Bolt and its copy");
        assert_eq!(tokens(&g, 0, "Elder Deep-Fiend").len(), 1);
        assert_eq!(named(&g, 0, "Elder Deep-Fiend").len(), 2);
        assert_eq!(g.power(prossh), 7, "+1/+0 twice");
    }
}

/// The copy chosen first goes under the others, and the abilities' copies are on top of the spells'.
#[test]
fn ulaleks_copies_are_stacked_in_the_order_chosen() {
    let name = |g: &Game, i: &StackItem| g.def_of(i.source).name.clone();
    for n in [2, 4] {
        for k in [0, 1] {
            let (mut g, _) = ulalek_stack(n);
            let mut spells: Vec<String> = Vec::new();
            let mut guard = 0;
            loop {
                guard += 1;
                assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
                let a = if asked(&g) == Some(W4cCmdr4Ask::CopyNext) {
                    let options = g.w4cm_to_copy();
                    if spells.is_empty() {
                        assert_eq!(options.len(), 2);
                        spells = vec![name(&g, &options[k]), name(&g, &options[1 - k])];
                        Action::Mode(k as u8)
                    } else {
                        Action::Mode(0)
                    }
                } else if matches!(g.pending, Pending::Priority(_)) {
                    if !spells.is_empty() {
                        break; // every copy is on the stack
                    }
                    Action::PassPriority
                } else {
                    let face = Action::Target(Target::Player(1));
                    if can(&g, face) {
                        face
                    } else {
                        yes_or_first(&g)
                    }
                };
                act(&mut g, a);
            }
            let is_copy = |i: &&StackItem| i.kind == StackKind::SpellCopy;
            let copies: Vec<String> = g.items.iter().filter(is_copy).map(|i| name(&g, i)).collect();
            assert_eq!(copies, spells, "{n} seats, choice {k}");
            let last = g.items.iter().rposition(|i| is_copy(&i)).expect("a copy");
            let above = &g.items[last + 1..];
            assert!(above.iter().any(|i| name(&g, i) == "Prossh, Skyraider of Kher"));
            assert!(above.iter().all(|i| i.kind != StackKind::Spell));
        }
    }
}

#[test]
fn ulalek_may_decline() {
    let (g, prossh, orders) = ulalek_copies(2, false);
    assert!(orders.is_empty());
    assert_eq!(life(&g)[1], 40 - 3);
    assert_eq!(named(&g, 0, "Elder Deep-Fiend").len(), 1);
    assert_eq!(g.power(prossh), 6);
}

#[test]
fn ulalek_ignores_other_spells_and_needs_colorless_mana() {
    for eldrazi in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Ulalek, Fused Atrocity");
        let name = if eldrazi {
            "Elder Deep-Fiend"
        } else {
            "Grizzly Bears"
        };
        let card = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(card));
        run(&mut g, |g| {
            assert_eq!(asked(g), None);
            no_or_first(g)
        });
        assert_eq!(named(&g, 0, name).len(), 1, "no colorless mana, no copy");
    }
}

#[test]
fn ulalek_from_the_command_zone() {
    for n in [2, 4] {
        cast_twice(n, "Ulalek, Fused Atrocity", Action::Cast, 5);
    }
}

// ---------------------------------------------------------------- other modal double-faced commanders

/// (The commander, its back face, what the back costs.)
const MODAL_COMMANDERS: [(&str, &str, usize); 4] = [
    (
        "Birgi, God of Storytelling // Harnfel, Horn of Bounty",
        "Harnfel, Horn of Bounty",
        5,
    ),
    ("Egon, God of Death // Throne of Death", "Throne of Death", 1),
    (
        "Halvar, God of Battle // Sword of the Realms",
        "Sword of the Realms",
        2,
    ),
    (
        "Tergrid, God of Fright // Tergrid's Lantern",
        "Tergrid's Lantern",
        4,
    ),
];

#[test]
fn modal_commanders_are_cast_from_the_command_zone_as_either_face() {
    for n in [2, 4] {
        for (name, back, mana) in MODAL_COMMANDERS {
            let (mut g, c) = cast_twice(n, name, |c| Action::CastModal(c, 1), mana);
            assert_eq!(g.def_of(c).name, back);
            g.move_card(c, Zone::Graveyard);
            assert_eq!((zone(&g, c), &g.def_of(c).name[..]), (Zone::Command, name));
            leave_each(&mut g, 0, 5);
            assert!(can(&g, Action::Cast(c)), "the front face too");
        }
    }
}

#[test]
fn a_modal_commanders_back_keeps_its_timing_and_owner() {
    for (name, _, _) in MODAL_COMMANDERS {
        let mut g = game_led_by(4, 5, name);
        let (mine, other) = (g.commanders[0].unwrap(), g.commanders[2].unwrap());
        assert!(can(&g, Action::CastModal(mine, 1)));
        assert!(!can(&g, Action::CastModal(other, 1)), "player 2's");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(!can(&g, Action::CastModal(mine, 1)), "sorcery timing");
    }
}

// ---------------------------------------------------------------- existing cards unchanged

/// Plays the same random game twice, one with this lane's hooks on, and checks that every offer,
/// in content and order, and every outcome is the same.
fn same_with_hooks_on(n: usize, seed: u64, cards: &[&str]) {
    let mut a = multi(n);
    for p in 0..n {
        for (i, name) in cards.iter().enumerate() {
            let zones = [
                Zone::Hand,
                Zone::Library,
                Zone::Hand,
                Zone::Graveyard,
                Zone::Battlefield,
            ];
            a.add_card(p, cid(name), zones[(i + p + seed as usize) % 5]);
        }
    }
    let mut b = a.clone();
    assert!(!a.w4cm.on);
    b.w4cm.on = true;
    let mut r = seed | 1;
    for step in 0..600 {
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "seed {seed} step {step}: {:?}", a.pending);
        if l.is_empty() {
            break;
        }
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        let x = l[(r >> 8) as usize % l.len()];
        let (ea, eb) = (act(&mut a, x), act(&mut b, x));
        assert_eq!(
            format!("{ea:?}"),
            format!("{eb:?}"),
            "seed {seed} step {step}: {x:?}"
        );
        assert_eq!(life(&a), life(&b));
        assert_eq!((a.turn, a.step, a.pending), (b.turn, b.step, b.pending));
        assert_eq!(a.objects.len(), b.objects.len());
        for (x, y) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (x.zone, x.controller, x.tapped, x.counters, x.zcc, x.x, x.kicked),
                (y.zone, y.controller, y.tapped, y.counters, y.zcc, y.x, y.kicked)
            );
        }
    }
}

#[test]
fn games_without_this_lanes_cards_are_unchanged() {
    // Existing cards at and around each hook: attackers with Equipment, creatures with mana
    // abilities, legendary creatures, commanders cast from the command zone, and others.
    let cards = [
        "Cyclonic Rift",
        "Comet Storm",
        "Woe Strider",
        "Treasure Cruise",
        "Burst Lightning",
        "Force of Will",
        "Disenchant",
        "Captain Sisay",
        "Bonesplitter",
        "Snapcaster Mage",
        "Fierce Guardianship",
        "Starstorm",
        "Skirk Prospector",
        "Viscera Seer",
        "Dread Return",
        "Think Twice",
        "Llanowar Elves",
        "Grizzly Bears",
        "Rhystic Study",
        "Loxodon Warhammer",
        "Dig Through Time",
        "Birthing Pod",
        "Reverberate",
        "Wrath of God",
        "Goblin Instigator",
        "Dalek Drone",
        "Tear Asunder",
        "Cut Down",
    ];
    let known: Vec<&str> = cards
        .into_iter()
        .filter(|n| {
            set("CMD")
                .unwrap()
                .index_of(n)
                .is_some_and(|i| set("CMD").unwrap().supported[i])
        })
        .collect();
    assert!(known.len() >= 20, "{known:?}");
    for seed in 1..=8 {
        same_with_hooks_on(2, seed * 7919, &known);
    }
    for seed in 1..=4 {
        same_with_hooks_on(4, seed * 104_729, &known);
    }
}

/// Random games with this lane's own cards: nothing offered is ever unpayable, and nothing panics.
#[test]
fn random_games_with_this_lanes_cards() {
    for seed in 1..=12u64 {
        let n = if seed % 3 == 0 { 4 } else { 2 };
        let mut g = multi(n);
        let names = bolt_cards::scripts::W4_C_CMDR4_SCRIPTED;
        for p in 0..n {
            for (i, name) in names.iter().enumerate() {
                let zones = [
                    Zone::Hand,
                    Zone::Library,
                    Zone::Graveyard,
                    Zone::Library,
                    Zone::Battlefield,
                ];
                let z = zones[(i + p + seed as usize) % 5];
                let spell = !set("CMD").unwrap().defs[cid(name)].types.is_permanent();
                g.add_card(
                    p,
                    cid(name),
                    if spell && z == Zone::Battlefield {
                        Zone::Hand
                    } else {
                        z
                    },
                );
            }
        }
        g.cast_guard = false; // an offered cast that can't be paid panics instead of rolling back
        let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for _ in 0..500 {
            let l = g.legal_actions();
            if l.is_empty() {
                break;
            }
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            act(&mut g, l[(r >> 8) as usize % l.len()]);
        }
    }
}
