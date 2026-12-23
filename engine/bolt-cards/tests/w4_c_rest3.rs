//! Push 4 core, lane REST3. Scripts in src/scripts/w4_c_rest3.rs, engine in bolt-core
//! src/game/w4c_rest3.rs and the lanes merged for them. Helpers copied from tests/w4_c_singles2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::Outcome;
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

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

/// Casts `name` from seat 0's hand at `at` and resolves everything.
fn zap(g: &mut Game, name: &str, at: Target) {
    let c = hand(g, 0, name);
    cast_with(g, c, pick(vec![at]));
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

fn castable(g: &Game, name: &str) -> bool {
    let mut h = g.clone();
    let c = hand(&mut h, 0, name);
    h.legal_actions().contains(&Action::Cast(c))
}

/// The activated abilities of `id` that are legal now.
fn usable(g: &Game, id: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == id => Some(n),
            _ => None,
        })
        .collect()
}

#[test]
fn every_lane_w4_c_rest3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_REST3_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Blight Mound

#[test]
fn blight_mounds_pests_are_black_and_green_and_gain_life() {
    let mut g = multi(4);
    put(&mut g, 0, "Blight Mound");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    zap(&mut g, "Lightning Bolt", obj(theirs));
    assert!(tokens(&g, 0, "Pest").is_empty(), "not yours");
    zap(&mut g, "Lightning Bolt", obj(mine));
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1);
    let pest = pests[0];
    assert_eq!(
        g.colors_of(pest),
        [false, false, true, false, true],
        "black and green"
    );
    assert_eq!(pt(&g, pest), (1, 1));
    assert!(
        g.has_subtype(pest, "Pest") && !has(&g, pest, Keywords::MENACE),
        "not attacking"
    );
    let before = life(&g);
    zap(&mut g, "Lightning Bolt", obj(pest));
    assert_eq!(life(&g), [before[0] + 1, before[1], before[2], before[3]]);
    assert!(tokens(&g, 0, "Pest").is_empty(), "a token makes no Pest");
    ok(&g);
}

#[test]
fn blight_mound_grows_attacking_pests_and_sees_a_sweep() {
    let mut g = multi(4);
    put(&mut g, 0, "Blight Mound");
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Runeclaw Bear");
    put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Damnation");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    declare(&mut g, &[(pests[0], 1), (bears, 2)]);
    assert_eq!(
        [pests[0], pests[1], bears].map(|x| pt(&g, x)),
        [(2, 1), (1, 1), (2, 2)]
    );
    assert_eq!(
        [pests[0], pests[1], bears].map(|x| has(&g, x, Keywords::MENACE)),
        [true, false, false]
    );
}

// ---------------------------------------------------------------- Age of Ultron

#[test]
fn age_of_ultron_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let kept = put(&mut g, 1, "Runeclaw Bear");
    let b = put(&mut g, 2, "Grizzly Bears");
    let robot = put(&mut g, 3, "Memnite");
    let saga = hand(&mut g, 0, "Age of Ultron");
    cast_with(&mut g, saga, |g| {
        let offered = object_targets(g);
        assert!(!offered.contains(&mine) && !offered.contains(&robot));
        pick(vec![obj(a), obj(b)])(g)
    });
    assert_eq!(
        [mine, a, kept, b, robot].map(|x| g.obj(x).zone == Zone::Battlefield),
        [true, false, true, false, true]
    );
    turn_of(&mut g, 7, 0);
    let robots = tokens(&g, 0, "Robot Villain");
    assert_eq!(robots.len(), 3, "one for each opponent");
    for &r in &robots {
        assert!(g.types_of(r).artifact && g.types_of(r).creature);
        assert_eq!((pt(&g, r), g.colors_of(r)), ((2, 2), [false; 5]));
    }
    turn_of(&mut g, 11, 0);
    for &r in &robots {
        assert_eq!((pt(&g, r), counters(&g, r)), ((3, 3), 1));
        assert!(has(&g, r, Keywords::DEATHTOUCH));
    }
    assert_eq!((pt(&g, mine), counters(&g, robot)), ((2, 2), 0));
    assert!(!has(&g, mine, Keywords::DEATHTOUCH));
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
    turn_of(&mut g, 12, 1);
    assert!(!has(&g, robots[0], Keywords::DEATHTOUCH), "until end of turn");
    ok(&g);
}

// ---------------------------------------------------------------- Zombie Master

#[test]
fn zombie_master_gives_swampwalk_and_regeneration() {
    let mut g = multi(4);
    let master = put(&mut g, 0, "Zombie Master");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    g.objects[ghoul.0 as usize].tapped = false;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 1, "Serra Angel");
    let mut h = g.clone();
    assert!(usable(&g, master).is_empty() && usable(&g, bears).is_empty());
    let n = usable(&g, ghoul);
    assert_eq!(n.len(), 1);
    act(&mut g, Action::Activate(ghoul, n[0]));
    settle(&mut g);
    zap(&mut g, "Murder", obj(ghoul));
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield, "regenerated");
    zap(&mut g, "Swords to Plowshares", obj(master));
    assert!(usable(&g, ghoul).is_empty());
    // Seat 1 has Swamps: only the Bears can be blocked.
    declare(&mut h, &[(ghoul, 1), (bears, 1)]);
    blockers_step(&mut h);
    assert!(!can(&h, block(wall, ghoul)) && can(&h, block(wall, bears)));
}

#[test]
fn zombie_master_helps_everyones_other_zombies() {
    let mut g = multi(4);
    put(&mut g, 0, "Zombie Master");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(usable(&g, theirs).len(), 1, "its controller may use it");
    let mine = put(&mut g, 0, "Zombie Master");
    assert_eq!(g.def_of(mine).name, "Zombie Master");
    assert!(usable(&g, mine).is_empty(), "not seat 1's");
}

/// A copy with exceptions (game/w3c_c.rs) that's given an ability is still what its exceptions made it.
#[test]
fn zombie_master_leaves_a_copys_exceptions() {
    let mut g = multi(4);
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    let synth = hand(&mut g, 0, "Synth Infiltrator");
    act(&mut g, Action::Cast(synth));
    run(&mut g, |g| {
        let a = Action::Pick(ghoul);
        if can(g, a) {
            a
        } else {
            first(g)
        }
    });
    let is_synth = |g: &Game| {
        let of = &g.def_of(synth).subtypes;
        g.types_of(synth).artifact && ["Synth", "Zombie"].iter().all(|s| of.iter().any(|x| x == s))
    };
    assert!(g.def_of(synth).name == "Diregraf Ghoul" && is_synth(&g));
    assert!(usable(&g, synth).is_empty());
    let master = put(&mut g, 0, "Zombie Master");
    settle(&mut g);
    assert_eq!(usable(&g, synth).len(), 1, "it's a Zombie too");
    assert!(is_synth(&g), "and still a Synth and an artifact");
    zap(&mut g, "Swords to Plowshares", obj(master));
    assert!(usable(&g, synth).is_empty() && is_synth(&g));
}

// ---------------------------------------------------------------- Cathedral Acolyte

#[test]
fn cathedral_acolyte_wards_creatures_with_counters() {
    let mut g = multi(4);
    let acolyte = put(&mut g, 0, "Cathedral Acolyte");
    let old = put(&mut g, 0, "Runeclaw Bear");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(
        respond(&mut g.clone(), 2, "Shock", c, Action::No),
        0,
        "no counter yet"
    );
    let elf = hand(&mut g, 0, "Elvish Mystic");
    cast_with(&mut g, elf, first);
    let n = usable(&g, acolyte);
    act(&mut g, Action::Activate(acolyte, n[0]));
    assert_eq!(
        sorted(object_targets(&g)),
        sorted(vec![c, elf]),
        "only what entered this turn"
    );
    assert!(!object_targets(&g).contains(&old));
    run(&mut g, pick(vec![obj(c)]));
    assert_eq!((counters(&g, c), pt(&g, c)), (1, (3, 3)));
    assert_eq!(respond(&mut g, 2, "Doom Blade", c, Action::No), 1, "ward");
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "countered");
}

// ---------------------------------------------------------------- Crossway Troublemakers

#[test]
fn crossway_troublemakers_die_with_their_vampires() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Crossway Troublemakers");
    let v = put(&mut g, 0, "Vampire Spawn");
    put(&mut g, 1, "Vampire Spawn");
    put(&mut g, 0, "Grizzly Bears");
    let mut h = g.clone();
    let wrath = hand(&mut g, 0, "Damnation");
    let (cards, before) = (hand_len(&g, 0), life(&g));
    cast_with(&mut g, wrath, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    // Itself and the Spawn; not seat 1's, not the Bears.
    assert_eq!(life(&g), [before[0] - 4, before[1], before[2], before[3]]);
    assert_eq!(hand_len(&g, 0), cards - 1 + 2);
    // It may be declined, and only attackers have the keywords.
    declare(&mut h, &[(v, 1)]);
    assert!(has(&h, v, Keywords::DEATHTOUCH) && has(&h, v, Keywords::LIFELINK));
    assert!(!has(&h, c, Keywords::DEATHTOUCH));
    let (cards, before) = (hand_len(&h, 0), life(&h));
    let bolt = hand(&mut h, 0, "Lightning Bolt");
    act(&mut h, Action::Cast(bolt));
    run(&mut h, |g| match g.pending {
        Pending::ChooseTarget(_) => pick(vec![obj(v)])(g),
        _ => no_or_first(g),
    });
    assert_eq!(h.obj(v).zone, Zone::Graveyard);
    assert_eq!((hand_len(&h, 0), life(&h)), (cards, before));
}

// ---------------------------------------------------------------- On Wings of Gold

#[test]
fn on_wings_of_gold_makes_one_zombie_for_a_batch() {
    let mut g = multi(4);
    put(&mut g, 0, "On Wings of Gold");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        [ghoul, theirs, bears].map(|x| pt(&g, x)),
        [(3, 3), (2, 2), (2, 2)]
    );
    assert!(has(&g, ghoul, Keywords::FLYING) && !has(&g, bears, Keywords::FLYING));
    for _ in 0..2 {
        graveyard(&mut g, 0, "Shock");
        graveyard(&mut g, 2, "Shock");
    }
    let crypts = [0, 0].map(|p| put(&mut g, p, "Tormod's Crypt"));
    use_it(&mut g, crypts[0], pick(vec![Target::Player(2)]));
    assert!(tokens(&g, 0, "Zombie").is_empty(), "not your graveyard");
    // The Crypts are there too: four cards at once.
    use_it(&mut g, crypts[1], pick(vec![Target::Player(0)]));
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(
        (pt(&g, z[0]), g.colors_of(z[0])),
        ((2, 2), [true, false, false, false, false])
    );
    assert!(has(&g, z[0], Keywords::FLYING));
}

// ---------------------------------------------------------------- Discreet Retreat

#[test]
fn discreet_retreat_pays_for_outlaws() {
    let mut g = game_with(2, 0);
    let land = put(&mut g, 0, "Forest");
    let aura = put(&mut g, 0, "Discreet Retreat");
    g.objects[aura.0 as usize].attached_to = Some((land, g.obj(land).zcc));
    let l = usable(&g, aura);
    assert_eq!(l.len(), 5, "one for each color");
    let mut h = g.clone();
    act(&mut g, Action::Activate(aura, l[2])); // {B}{B}
    assert!(g.obj(land).tapped);
    assert_eq!((g.players[0].pool.len(), g.w4cmana.pool.len()), (0, 2));
    assert!(castable(&g, "Zulaport Cutthroat") && !castable(&g, "Vampire of the Dire Moon"));
    let before = life(&g);
    let c = hand(&mut g, 0, "Zulaport Cutthroat");
    let cards = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(
        (hand_len(&g, 0), life(&g)),
        (cards, vec![before[0] - 1, before[1]])
    );
    // Only the first outlaw spell each turn.
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Fanatical Firebrand");
    let cards = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (cards - 1, before[0] - 1));
    // An outlaw's ability: Guul Draz Assassin's "Level up {1}{B}".
    let a = put(&mut h, 0, "Guul Draz Assassin");
    assert!(usable(&h, a).is_empty(), "the Forest alone");
    let l = usable(&h, aura);
    act(&mut h, Action::Activate(aura, l[2]));
    assert!(!usable(&h, a).is_empty());
}

// ---------------------------------------------------------------- Interplanar Beacon

#[test]
fn interplanar_beacon_makes_two_colors_for_planeswalkers() {
    let mut g = game_with(2, 0);
    let beacon = put(&mut g, 0, "Interplanar Beacon");
    put(&mut g, 0, "Island");
    let two = usable(&g, beacon);
    assert_eq!(two.len(), 10, "each pair of colors");
    act(&mut g, Action::Activate(beacon, two[0])); // {W}{U}
    assert_eq!((g.players[0].pool.len(), g.w4cmana.pool.len()), (0, 2));
    assert_ne!(g.w4cmana.pool[0].mana, g.w4cmana.pool[1].mana);
    assert!(!castable(&g, "Savannah Lions"), "{{W}}, but not a planeswalker");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Plains");
    assert!(castable(&g, "Jace Beleren") && castable(&g, "Ajani, Caller of the Pride"));
    let before = life(&g);
    let c = hand(&mut g, 0, "Jace Beleren");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(life(&g), [before[0] + 1, before[1]]);
    put(&mut g, 0, "Mountain");
    zap(&mut g, "Lightning Bolt", Target::Player(1));
    assert_eq!(
        life(&g),
        [before[0] + 1, before[1] - 3],
        "not a planeswalker spell"
    );
}

// ---------------------------------------------------------------- Dan Lewis

#[test]
fn dan_lewis_makes_artifacts_equipment() {
    let mut g = multi(4);
    let dan = put(&mut g, 0, "Dan Lewis");
    let ring = put(&mut g, 0, "Sol Ring");
    let memnite = put(&mut g, 0, "Memnite");
    let splitter = put(&mut g, 0, "Bonesplitter");
    let theirs = put(&mut g, 1, "Sol Ring");
    assert!(g.has_subtype(ring, "Equipment"));
    assert!(!g.has_subtype(memnite, "Equipment") && !g.has_subtype(theirs, "Equipment"));
    assert_eq!(usable(&g, splitter).len(), 1, "only its own equip");
    let equip = usable(&g, ring);
    assert_eq!(equip.len(), 1);
    act(&mut g, Action::Activate(ring, equip[0]));
    run(&mut g, pick(vec![obj(memnite)]));
    assert_eq!(g.obj(ring).attached_to.map(|a| a.0), Some(memnite));
    assert_eq!(pt(&g, memnite), (2, 1));
    let n = usable(&g, splitter);
    act(&mut g, Action::Activate(splitter, n[0]));
    run(&mut g, pick(vec![obj(memnite)]));
    assert_eq!(pt(&g, memnite), (4, 1), "+1/+0 and Bonesplitter's own +2/+0");
    // Without Dan the Ring is no Equipment and comes off (CR 704.5n).
    zap(&mut g, "Murder", obj(dan));
    assert!(!g.has_subtype(ring, "Equipment"));
    assert_eq!((g.obj(ring).attached_to, pt(&g, memnite)), (None, (3, 1)));
    ok(&g);
}

#[test]
fn dan_lewis_leaves_what_an_earlier_effect_made_equipment() {
    // Gemcutter Buccaneer's Treasures are Equipment: Dan's later effect isn't about them (CR 613.7).
    for (order, equips, power) in [
        (["Gemcutter Buccaneer", "Dan Lewis"], 1, 4),
        (["Dan Lewis", "Gemcutter Buccaneer"], 2, 5),
    ] {
        let mut g = game2();
        for name in order {
            put(&mut g, 0, name);
        }
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Fanatical Firebrand"); // a Pirate
        cast_with(&mut g, c, first);
        let t = tokens(&g, 0, "Treasure")[0];
        assert!(g.has_subtype(t, "Equipment"));
        // {1} (Dan's) and {3} for the Bears, {1} for Pirates.
        let l: Vec<usize> = usable(&g, t)
            .into_iter()
            .filter(|&n| g.activated_of(t, n).sorcery)
            .collect();
        assert_eq!(l.len(), equips + 1, "{order:?}");
        let three = l.into_iter().find(|&n| g.activated_of(t, n).mana.generic == 3);
        act(&mut g, Action::Activate(t, three.unwrap()));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(pt(&g, bears), (power, 2), "{order:?}");
    }
}

// ---------------------------------------------------------------- Lost to Legend

#[test]
fn lost_to_legend_puts_it_fourth_from_the_top() {
    let mut g = multi(4);
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let tower = put(&mut g, 1, "Urza's Saga"); // a land
    let god = put(&mut g, 2, "Purphoros, God of the Forge");
    let mound = put(&mut g, 2, "Blight Mound");
    let c = hand(&mut g, 0, "Lost to Legend");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && offered.contains(&god));
    assert!(![bears, tower, mound].iter().any(|x| offered.contains(x)));
    run(&mut g, pick(vec![obj(ring)]));
    let l = &g.players[1].library;
    assert_eq!(l[l.len() - 4], ring);
    ok(&g);
}

// ---------------------------------------------------------------- Armored Skyhunter

#[test]
fn armored_skyhunter_puts_an_equipment_and_attaches_it() {
    let mut g = multi(4);
    let sky = put(&mut g, 0, "Armored Skyhunter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let deep = top(&mut g, 0, "Bonesplitter"); // seventh
    let rancor = top(&mut g, 0, "Rancor");
    top(&mut g, 0, "Sol Ring");
    let splitter = top(&mut g, 0, "Bonesplitter");
    for _ in 0..3 {
        top(&mut g, 0, "Plains");
    }
    let mut h = g.clone();
    let size = g.players[0].library.len();
    declare(&mut g, &[(sky, 1)]);
    let mut asked = 0;
    run(&mut g, |g| match &g.decision {
        Some(Decision::LookPick { .. }) => {
            assert_eq!(
                sorted(picks(g)),
                sorted(vec![rancor, splitter]),
                "not the seventh card"
            );
            Action::Pick(splitter)
        }
        Some(Decision::LpFAttachEach { what, .. }) => {
            asked += 1;
            assert_eq!(*what, splitter);
            assert!(can(g, Action::No));
            Action::Pick(bears)
        }
        _ => first(g),
    });
    assert_eq!(asked, 1);
    assert_eq!(g.obj(splitter).attached_to.map(|a| a.0), Some(bears));
    assert_eq!(pt(&g, bears), (4, 2));
    assert_eq!(g.players[0].library.len(), size - 1);
    assert_eq!(
        (g.obj(rancor).zone, g.obj(deep).zone),
        (Zone::Library, Zone::Library)
    );
    assert_eq!(
        g.players[0].library.last(),
        Some(&deep),
        "the rest went to the bottom"
    );
    ok(&g);
    // An Aura: its host is chosen as it enters, and nothing more is asked.
    declare(&mut h, &[(sky, 1)]);
    run(&mut h, |g| match &g.decision {
        Some(Decision::LookPick { .. }) => Action::Pick(rancor),
        Some(Decision::LpFAttachEach { .. }) => panic!("not an Equipment"),
        _ if picks(g).contains(&sky) => Action::Pick(sky),
        _ => first(g),
    });
    assert_eq!(h.obj(rancor).attached_to.map(|a| a.0), Some(sky));
    ok(&h);
}

// ---------------------------------------------------------------- Eiganjo Dynastorian

#[test]
fn eiganjo_dynastorian_returns_auras_attached_to_what_you_choose() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Eiganjo Dynastorian");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Serra Angel");
    let anthem = graveyard(&mut g, 0, "Impact Tremors");
    let rancor = graveyard(&mut g, 0, "Rancor");
    let curse = graveyard(&mut g, 0, "Curse of Opulence");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let other = graveyard(&mut g, 1, "Rancor");
    attack(&mut g, &[(e, 1)], first);
    assert!(!g.is_prepared(e), "one attacker");
    let turn = g.turn;
    turn_of(&mut g, turn + 4, 0);
    attack(&mut g, &[(e, 1), (bears, 2)], first);
    assert!(g.is_prepared(e));
    act(&mut g, Action::CastOmen(e));
    let mut asked = Vec::new();
    run(&mut g, |g: &Game| match &g.decision {
        Some(Decision::AuraEntersAttachedTo { aura, .. }) => {
            assert_eq!(g.pending, Pending::Decide(0));
            asked.push(*aura);
            if *aura == rancor {
                assert_eq!(sorted(picks(g)), sorted(vec![e, bears, theirs]));
                Action::Pick(theirs)
            } else {
                assert!((0..4).all(|q| can(g, Action::ChoosePlayer(q))));
                Action::ChoosePlayer(3)
            }
        }
        d => panic!("{d:?}"),
    });
    assert_eq!(sorted(asked), sorted(vec![rancor, curse]));
    assert_eq!(g.obj(anthem).zone, Zone::Battlefield);
    assert_eq!(g.obj(rancor).attached_to, Some((theirs, g.obj(theirs).zcc)));
    assert_eq!(
        (g.obj(rancor).controller, g.obj(curse).enchanted_player),
        (0, Some(3))
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "not an enchantment");
    assert_eq!(g.obj(other).zone, Zone::Graveyard, "not yours");
    ok(&g);
}

// ---------------------------------------------------------------- Old One Eye

#[test]
fn old_one_eye_makes_a_tyranid_and_comes_back() {
    let mut g = multi(4);
    let eye = hand(&mut g, 0, "Old One Eye");
    cast_with(&mut g, eye, first);
    let t = tokens(&g, 0, "Tyranid");
    assert_eq!(t.len(), 1);
    assert_eq!(
        (pt(&g, t[0]), g.colors_of(t[0])),
        ((5, 5), [false, false, false, false, true])
    );
    assert!(has(&g, t[0], Keywords::TRAMPLE));
    zap(&mut g, "Murder", obj(eye));
    assert!(!has(&g, t[0], Keywords::TRAMPLE));
    for _ in 0..2 {
        hand(&mut g, 0, "Plains");
    }
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    let cards = hand_len(&g, 0);
    let mut h = g.clone();
    run(&mut g, yes_or_first);
    assert_eq!((g.obj(eye).zone, hand_len(&g, 0)), (Zone::Hand, cards - 1));
    run(&mut h, no_or_first);
    assert_eq!((h.obj(eye).zone, hand_len(&h, 0)), (Zone::Graveyard, cards));
}

// ---------------------------------------------------------------- Fealty to the Realm

#[test]
fn fealty_to_the_realm_follows_the_monarch() {
    let mut g = multi(4);
    let angel = put(&mut g, 1, "Serra Angel");
    let walker = put(&mut g, 0, "Jace Beleren");
    g.objects[walker.0 as usize].loyalty = 4;
    let aura = hand(&mut g, 0, "Fealty to the Realm");
    cast_with(&mut g, aura, pick(vec![obj(angel)]));
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    assert_eq!(g.obj(angel).controller, 0);
    // Seat 2 becomes the monarch: theirs now, still under seat 0's Aura.
    g.monarch = Some((2, aura));
    act(&mut g, Action::PassPriority);
    assert_eq!((g.obj(angel).controller, g.obj(aura).controller), (2, 0));
    advance(&mut g, |g| {
        g.turn == 5 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert_eq!(g.active, 2);
    assert!(!can(&g, Action::FinishAttacks), "it attacks if able");
    let l = g.legal_actions();
    let whom = [0, 1, 3].map(|q| l.contains(&Action::AttackPlayer(angel, q)));
    assert_eq!(whom, [false, true, true], "not seat 0");
    assert!(
        l.contains(&Action::AttackPlaneswalker(angel, walker)),
        "\"you\" is only the player"
    );
    act(&mut g, Action::AttackPlayer(angel, 3));
    assert!(can(&g, Action::FinishAttacks));
    ok(&g);
}

#[test]
fn fealty_to_the_realm_at_two_seats() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Fealty to the Realm");
    cast_with(&mut g, aura, pick(vec![obj(angel)]));
    g.monarch = Some((1, aura));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(angel).controller, 1);
    advance(&mut g, |g| {
        g.turn == 4 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert!(can(&g, Action::Attack(bears)) && !can(&g, Action::Attack(angel)));
    assert!(can(&g, Action::FinishAttacks), "nobody it could attack");
}

// ---------------------------------------------------------------- Bonecrusher Giant

#[test]
fn bonecrusher_giant_burns_who_targets_it() {
    let mut g = multi(4);
    let giant = put(&mut g, 0, "Bonecrusher Giant // Stomp");
    let before = life(&g);
    respond(&mut g, 2, "Shock", giant, Action::No);
    assert_eq!(life(&g), [before[0], before[1], before[2] - 2, before[3]]);
    let mut g = multi(4);
    let giant = put(&mut g, 0, "Bonecrusher Giant // Stomp");
    let bears = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Giant Growth", obj(bears));
    assert_eq!(life(&g), before);
    zap(&mut g, "Giant Growth", obj(giant));
    assert_eq!(
        life(&g),
        [before[0] - 2, before[1], before[2], before[3]],
        "you too"
    );
}

#[test]
fn stomp_then_the_giant_from_exile() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Bonecrusher Giant // Stomp");
    let before = life(&g);
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [before[0], before[1], before[2], before[3] - 2]);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(c).zone, pt(&g, c)), (Zone::Battlefield, (4, 3)));
}

// ---------------------------------------------------------------- lanes type and p2 together

#[test]
fn a_contained_permanent_that_was_given_an_ability_is_a_treasure() {
    // Lane type's form is made on top of lane p2's definition, so `Game::def_of` asks for it first.
    let mut g = game2();
    put(&mut g, 0, "Zombie Master");
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    let given = g.def_of(ghoul).activated.len();
    assert_eq!(given, 1, "{{B}}: Regenerate");
    zap(&mut g, "Minimus Containment", obj(ghoul));
    assert!(g.has_subtype(ghoul, "Treasure") && !g.has_subtype(ghoul, "Zombie"));
    let t = g.types_of(ghoul);
    assert!(t.artifact && !t.creature);
    assert_eq!(g.def_of(ghoul).mana.map(|m| m.colors), Some([true; 5]));
}
