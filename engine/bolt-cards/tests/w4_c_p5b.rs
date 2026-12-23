//! Cards push 4, engine lane p5b. Scripts in src/scripts/w4_c_p5b.rs. Helpers copied from tests/w4_c_p5.rs.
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
    let names = ["Yargle, Glutton of Urborg", "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Casts seat 0's commander, Yargle (a black 9/3), from the command zone.
fn yargle(g: &mut Game) -> ObjId {
    let y = g.commanders[0].expect("a commander");
    act(g, Action::Cast(y));
    settle(g);
    assert_eq!(zone(g, y), Zone::Battlefield);
    y
}

/// Seat `q`'s commander, a Tuktuk (a red legendary 1/1), on the battlefield.
fn tuktuk(g: &mut Game, q: usize) -> ObjId {
    let t = put(g, q, "Tuktuk the Explorer");
    g.commanders[q] = Some(t);
    t
}

/// Passes to seat `q`'s priority in this phase; then `q` casts `name` at `at`, answering ward with
/// `pay`. Returns how many ward triggers asked.
fn respond(g: &mut Game, q: usize, name: &str, at: ObjId, pay: Action) -> usize {
    let card = hand(g, q, name);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(card));
    let mut wards = 0;
    run(g, |g| match g.decision {
        Some(Decision::PayWard { .. }) => {
            wards += 1;
            pay
        }
        _ => pick(vec![obj(at)])(g),
    });
    wards
}

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Seat 0 casts `name` at `at`.
fn cast_at(g: &mut Game, name: &str, at: ObjId) -> ObjId {
    let card = hand(g, 0, name);
    cast_with(g, card, pick(vec![obj(at)]));
    card
}

/// `what` is attached to `to`.
fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

#[test]
fn every_lane_w4_c_p5b_card_is_supported() {
    // Crossway Troublemakers, Elderfang Venom, Brenard, Ginger Sculptor, Zombie Master, Cathedral
    // Acolyte, On Wings of Gold: ready once merged, with their scripts in src/scripts/w4_c_p5b.rs.
    for &name in bolt_cards::scripts::W4_C_P5B_SCRIPTED {
        supported(name);
    }
}

#[test]
fn thelonite_hermit_grows_everyones_saprolings_and_makes_four() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Universal Automaton"); // a changeling, so a Saproling
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Thelonite Hermit");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert!(g.obj(c).face_down);
    assert_eq!(
        (pt(&g, c), pt(&g, theirs)),
        ((2, 2), (1, 1)),
        "face down, no ability"
    );
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(!g.obj(c).face_down);
    let made = tokens(&g, 0, "Saproling");
    assert_eq!(made.len(), 4);
    assert!(made.iter().all(|&s| pt(&g, s) == (2, 2)));
    assert_eq!([c, theirs, bears].map(|x| pt(&g, x)), [(1, 1), (2, 2), (2, 2)]);
}

#[test]
fn preston_garvey_settles_a_land_and_untaps_what_is_enchanted() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Preston Garvey, Minuteman");
    let [mine, theirs, plain] =
        [(0, "Mountain"), (2, "Mountain"), (0, "Sol Ring")].map(|(q, n)| put(&mut g, q, n));
    // Rancor on a creature of theirs: enchanted, but not yours.
    let bears = put(&mut g, 2, "Grizzly Bears");
    let rancor = put(&mut g, 0, "Rancor");
    attach(&mut g, rancor, bears);
    for x in [mine, theirs, plain, bears] {
        g.objects[x.0 as usize].tapped = true;
    }
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    let offered = object_targets(&g);
    assert!(offered.contains(&mine) && !offered.contains(&theirs) && !offered.contains(&plain));
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    let mut none = g.clone();
    act(&mut none, Action::No);
    settle(&mut none);
    assert!(tokens(&none, 0, "Settlement").is_empty(), "no land, no Aura");
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    let aura = tokens(&g, 0, "Settlement");
    assert_eq!(aura.len(), 1);
    assert_eq!(g.obj(aura[0]).attached_to, Some((mine, g.obj(mine).zcc)));
    attack(&mut g, &[p], 2);
    assert_eq!(
        [mine, theirs, plain, bears].map(|x| g.obj(x).tapped),
        [false, true, true, true]
    );
    // Any color: blue from a Mountain (the only untapped source).
    to_main2(&mut g);
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = x != mine;
    }
    let opt = hand(&mut g, 0, "Opt");
    assert!(g.legal_actions().contains(&Action::Cast(opt)));
}

#[test]
fn hancock_counts_every_counter_on_him() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hancock, Ghoulish Mayor");
    let [zombie, automaton, bears] =
        ["Diregraf Ghoul", "Universal Automaton", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Diregraf Ghoul");
    let all = [h, zombie, automaton, bears, theirs];
    assert_eq!(all.map(|x| pt(&g, x)), [(2, 1), (2, 2), (1, 1), (2, 2), (2, 2)]);
    // A +1/+1 counter and two stun counters: three, once for the Zombie Mutant changeling.
    let o = &mut g.objects[h.0 as usize];
    (o.counters, o.stun) = (1, 2);
    assert_eq!(all.map(|x| pt(&g, x)), [(3, 2), (5, 5), (4, 4), (2, 2), (2, 2)]);
    // Undying: he comes back with one counter.
    let o = &mut g.objects[h.0 as usize];
    (o.counters, o.stun) = (0, 0);
    cast_at(&mut g, "Murder", h);
    assert_eq!((zone(&g, h), g.obj(h).counters), (Zone::Battlefield, 1));
    assert_eq!(all.map(|x| pt(&g, x)), [(3, 2), (3, 3), (2, 2), (2, 2), (2, 2)]);
}

#[test]
fn radagast_wards_beasts_and_birds_and_makes_one() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Radagast, Wizard of Wilds");
    let [beast, bird, bears] =
        ["Garruk's Packleader", "Birds of Paradise", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 1, "Garruk's Packleader");
    let asked = [r, beast, bird, bears, theirs].map(|x| respond(&mut g.clone(), 2, "Shock", x, Action::No));
    assert_eq!(asked, [1, 1, 1, 0, 0]);
    // Mana value 6, 6, 5 and 4.
    for (name, mode, want) in [
        ("Wurmcoil Engine", 0, [1, 0]),
        ("Wurmcoil Engine", 1, [0, 1]),
        ("Garruk's Packleader", 0, [1, 0]),
        ("Solemn Simulacrum", 0, [0, 0]),
    ] {
        let mut g = g.clone();
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            let m = Action::Mode(mode);
            if l.contains(&m) {
                m
            } else {
                *l.last().unwrap()
            }
        });
        assert_eq!(["Beast", "Bird"].map(|t| tokens(&g, 0, t).len()), want, "{name}");
    }
}

#[test]
fn wondrous_crucible_wards_every_permanent_and_copies_a_random_card() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Wondrous Crucible");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let asked = [c, ring, theirs].map(|x| respond(&mut g.clone(), 2, "Assassin's Trophy", x, Action::No));
    assert_eq!(asked, [1, 1, 0]);
    // The library is all Plains, so the Bolt is the only nonland card.
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let other = graveyard(&mut g, 1, "Lightning Bolt");
    let (library, before) = (g.players[0].library.len(), life(&g));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert_eq!(library - g.players[0].library.len(), 2, "milled");
    assert_eq!([bolt, other].map(|x| zone(&g, x)), [Zone::Exile, Zone::Graveyard]);
    let copy = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Cast(_)));
    let copy = copy.expect("the copy may be cast");
    assert_ne!(copy, Action::Cast(bolt), "the copy, not the card");
    act(&mut g, copy);
    act(&mut g, Action::Target(Target::Player(3)));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(life(&g), [before[0], before[1], before[2], before[3] - 3]);
}

#[test]
fn saruman_amasses_the_spells_mana_value_and_wards_goblins_and_orcs() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Saruman, the White Hand");
    let goblin = put(&mut g, 0, "Mogg Fanatic");
    let theirs = put(&mut g, 1, "Mogg Fanatic");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    let army = g.permanents(0).filter(|&x| g.is_token(x)).collect::<Vec<_>>();
    assert_eq!(army.len(), 1);
    assert_eq!(pt(&g, army[0]), (3, 3));
    assert!(g.has_subtype(army[0], "Orc") && g.has_subtype(army[0], "Army"));
    // X counts: Exsanguinate for 2 has mana value 4. A creature spell does nothing.
    let x = hand(&mut g, 0, "Exsanguinate");
    act(&mut g, Action::CastX(x, 2));
    settle(&mut g);
    assert_eq!(pt(&g, army[0]), (7, 7));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(pt(&g, army[0]), (7, 7));
    let asked =
        [army[0], goblin, s, bears, theirs].map(|x| respond(&mut g.clone(), 2, "Shock", x, Action::No));
    assert_eq!(asked, [1, 1, 0, 0, 0]);
}

#[test]
fn vizier_of_the_scorpion_gives_zombie_tokens_deathtouch() {
    let mut g = multi(4);
    let v = hand(&mut g, 0, "Vizier of the Scorpion");
    cast_with(&mut g, v, first);
    let army = g.permanents(0).filter(|&x| g.is_token(x)).collect::<Vec<_>>();
    assert_eq!(army.len(), 1);
    assert_eq!(pt(&g, army[0]), (1, 1));
    let card = put(&mut g, 0, "Diregraf Ghoul");
    let deadly = |g: &Game| [army[0], v, card].map(|x| has(g, x, Keywords::DEATHTOUCH));
    assert_eq!(deadly(&g), [true, false, false], "tokens only");
    g.objects[army[0].0 as usize].controller = 2;
    assert_eq!(deadly(&g), [false; 3], "yours only");
}

#[test]
fn tomb_blade_asks_the_player_it_hits() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tomb Blade");
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Grizzly Bears")).collect();
    put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[t], 2);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(2), "that player");
    assert_eq!(life(&g), [40, 40, 35, 40]);
    let mut no = g.clone();
    run(&mut no, no_or_first);
    assert_eq!(life(&no), [40, 40, 32, 40], "three creatures");
    assert_eq!(named(&no, 2, "Grizzly Bears").len(), 3);
    run(&mut g, |g| {
        let l = g.legal_actions();
        let own = Action::Pick(bears[1]);
        [Action::Yes, own]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), [40, 40, 35, 40]);
    assert_eq!(named(&g, 2, "Grizzly Bears").len(), 2);
}

#[test]
fn tomb_blade_unearths() {
    let mut g = game2();
    let t = graveyard(&mut g, 0, "Tomb Blade");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(zone(&g, t), Zone::Battlefield);
    assert!(has(&g, t, Keywords::HASTE) && has(&g, t, Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, t), Zone::Exile);
}
