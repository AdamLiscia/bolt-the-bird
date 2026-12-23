//! Push 4 core, lane set3: cards that waited for a token. Scripts in src/scripts/w4_c_set3.rs.
//! Helpers copied from tests/w4_c_later2.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![Target::Object(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

fn to_step(g: &mut Game, turn: u32, step: Step) {
    let mut guard = 0;
    while (g.turn, g.step) != (turn, step)
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 3000 && g.turn <= turn, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

fn aim(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn choose(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

const RED: [bool; 5] = [false, false, false, true, false];

fn size(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn on(x: ObjId) -> Target {
    Target::Object(x)
}

fn lands(g: &Game, p: usize) -> (usize, usize) {
    let all: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    (all.len(), all.iter().filter(|&&x| g.obj(x).tapped).count())
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// `p` casts `name` with an empty stack, in someone's turn.
fn cast(g: &mut Game, p: usize, name: &str, targets: Vec<Target>) -> ObjId {
    pass_to(g, p);
    let card = hand(g, p, name);
    cast_with(g, card, choose(targets));
    card
}

/// The ability the Aura `aura` on `host` gives it: a host without an activated ability of its own.
fn granted(g: &Game, aura: ObjId, host: ObjId) -> Option<Action> {
    let mine = |a: &Action| matches!(a, Action::Activate(x, _) if *x == aura || *x == host);
    g.legal_actions().into_iter().find(mine)
}

#[test]
fn every_lane_set3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SET3_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_SET3_SCRIPTED.len(), 11);
}

// ---- Manaform Hellkite ----

#[test]
fn manaform_hellkite_makes_dragons_of_the_mana_spent_until_the_next_end_step() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        put(&mut g, 0, "Manaform Hellkite");
        cast(&mut g, 0, "Divination", vec![]);
        let t = tokens(&g, 0, "Dragon Illusion");
        assert_eq!(t.len(), 1);
        assert_eq!(size(&g, t[0]), (3, 3));
        assert_eq!(g.colors_of(t[0]), RED);
        assert!(g.keywords(t[0]).has(Keywords::FLYING) && g.keywords(t[0]).has(Keywords::HASTE));
        // {X}{R}{R} with X = 3: five mana.
        let comet = hand(&mut g, 0, "Choco-Comet");
        act(&mut g, Action::CastX(comet, 3));
        run(&mut g, choose(vec![Target::Player(q)]));
        let sizes: Vec<_> = tokens(&g, 0, "Dragon Illusion")
            .iter()
            .map(|&x| size(&g, x))
            .collect();
        assert_eq!(sizes, [(3, 3), (5, 5)]);
        // A creature spell, and another player's spell, make none.
        cast(&mut g, 0, "Grizzly Bears", vec![]);
        cast(&mut g, q, "Lightning Bolt", vec![Target::Player(0)]);
        assert_eq!(tokens(&g, 0, "Dragon Illusion").len(), 2);
        assert!(tokens(&g, q, "Dragon Illusion").is_empty());
        // Both are exiled at the beginning of the end step; one made after that lasts to the next one.
        to_step(&mut g, 3, Step::End);
        assert!(tokens(&g, 0, "Dragon Illusion").is_empty());
        cast(&mut g, 0, "Opt", vec![]);
        let late = tokens(&g, 0, "Dragon Illusion");
        assert_eq!(late.len(), 1);
        assert_eq!(size(&g, late[0]), (1, 1));
        to_step(&mut g, 4, Step::Main2);
        assert!(alive(&g, late[0]));
        to_step(&mut g, 4, Step::End);
        assert!(tokens(&g, 0, "Dragon Illusion").is_empty());
    }
}

#[test]
fn manaform_hellkite_doesnt_count_convoked_mana() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Manaform Hellkite");
    for land in ["Mountain", "Mountain", "Mountain"] {
        put(&mut g, 0, land);
    }
    // Four mana in all: three lands, one convoked by the Hellkite itself.
    cast(&mut g, 0, "Stoke the Flames", vec![Target::Player(1)]);
    assert_eq!(life(&g)[1], 36);
    let t = tokens(&g, 0, "Dragon Illusion");
    assert_eq!(t.len(), 1);
    assert_eq!(size(&g, t[0]), (3, 3));
}

// ---- Elemental Mastery ----

#[test]
fn elemental_mastery_makes_the_creatures_power_in_elementals() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, 0, "Serra Angel");
        let aura = hand(&mut g, 0, "Elemental Mastery");
        cast_with(&mut g, aura, pick(vec![on(angel)]));
        let a = granted(&g, aura, angel).expect("the granted ability");
        act(&mut g, a);
        settle(&mut g);
        assert!(g.obj(angel).tapped);
        let t = tokens(&g, 0, "Elemental");
        assert_eq!(t.len(), 4);
        for &x in &t {
            assert_eq!((size(&g, x), g.colors_of(x)), ((1, 1), RED));
            assert!(g.keywords(x).has(Keywords::HASTE));
        }
        assert_eq!(granted(&g, aura, angel), None, "it's tapped");
        to_step(&mut g, 3, Step::Main2);
        assert_eq!(tokens(&g, 0, "Elemental").len(), 4);
        to_step(&mut g, 3, Step::End);
        assert!(tokens(&g, 0, "Elemental").is_empty());
        assert!(alive(&g, angel) && alive(&g, aura));
    }
}

#[test]
fn elemental_mastery_belongs_to_the_enchanted_creatures_controller() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let aura = put_on(&mut g, 0, "Elemental Mastery", bears);
        assert_eq!(granted(&g, aura, bears), None, "not the Aura's controller");
        pass_to(&mut g, q);
        let a = granted(&g, aura, bears).expect("the creature's controller");
        act(&mut g, a);
        settle(&mut g);
        for p in 0..n {
            let k = if p == q { 2 } else { 0 };
            assert_eq!(tokens(&g, p, "Elemental").len(), k, "seat {p} of {n}");
        }
        to_step(&mut g, 3, Step::End);
        assert!(tokens(&g, q, "Elemental").is_empty());
    }
}

#[test]
fn elemental_mastery_uses_the_last_power_and_haste_matters() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let aura = put_on(&mut g, 0, "Elemental Mastery", angel);
    // Summoning sick: {T} can't be paid.
    g.objects[angel.0 as usize].since_turn = g.turn;
    assert_eq!(granted(&g, aura, angel), None);
    g.objects[angel.0 as usize].since_turn = 0;
    let a = granted(&g, aura, angel).expect("the granted ability");
    act(&mut g, a);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![on(angel)]));
    assert!(!alive(&g, angel) && !alive(&g, aura));
    assert_eq!(tokens(&g, 0, "Elemental").len(), 4, "as it last existed");
    to_step(&mut g, 3, Step::End);
    assert!(
        tokens(&g, 0, "Elemental").is_empty(),
        "the Aura is gone, they're still exiled"
    );
}

// ---- Rampart Architect ----

#[test]
fn rampart_architect_builds_walls_and_replaces_them_with_lands() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        for _ in 0..3 {
            g.add_card(0, cid("Forest"), Zone::Library);
        }
        let card = hand(&mut g, 0, "Rampart Architect");
        cast_with(&mut g, card, first);
        let walls = tokens(&g, 0, "Wall");
        assert_eq!(walls.len(), 1);
        assert_eq!(size(&g, walls[0]), (1, 3));
        assert_eq!(g.colors_of(walls[0]), [true, false, false, false, false]);
        assert!(g.keywords(walls[0]).has(Keywords::DEFENDER));
        untap(&mut g, 0);
        let find = |g: &Game| {
            let l = g.legal_actions();
            let land = l.iter().find(|a| matches!(a, Action::Pick(_)));
            *land.unwrap_or(&yes_or_first(g))
        };
        // Yes: a basic land, tapped.
        let before = lands(&g, 0).0;
        let c = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(on(walls[0])));
        run(&mut g, find);
        assert!(tokens(&g, 0, "Wall").is_empty());
        assert_eq!(
            lands(&g, 0),
            (before + 1, 2),
            "the new land and the Mountain that paid"
        );
        // No: nothing.
        let wall = put(&mut g, 0, "Wall of Omens");
        cast(&mut g, 0, "Murder", vec![on(wall)]);
        assert!(!alive(&g, wall));
        assert_eq!(lands(&g, 0).0, before + 1);
        // Not a creature without defender, and not another player's.
        untap(&mut g, 0);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Wall of Omens");
        for x in [bears, theirs] {
            let c = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(c));
            act(&mut g, Action::Target(on(x)));
            run(&mut g, |g| panic!("asked {:?}", g.decision));
            assert!(!alive(&g, x));
            untap(&mut g, 0);
        }
        assert_eq!(lands(&g, 0).0, before + 1);
        // Attacking makes another.
        g.objects[card.0 as usize].since_turn = 0;
        fight(&mut g, q, &[card], &[], first);
        assert_eq!(tokens(&g, 0, "Wall").len(), 1);
    }
}

// ---- Oni-Cult Anvil ----

#[test]
fn oni_cult_anvil_pings_everyone_and_forges_once_each_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let anvil = put(&mut g, 0, "Oni-Cult Anvil");
        let stone = put(&mut g, 0, "Mind Stone");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, aim(n), "Mind Stone");
        let l = g.legal_actions();
        assert!(l.contains(&Action::ActivateWith(anvil, 0, stone)), "{l:?}");
        assert!(l.contains(&Action::ActivateWith(anvil, 0, anvil)), "itself");
        for x in [bears, theirs] {
            assert!(!l.contains(&Action::ActivateWith(anvil, 0, x)));
        }
        let d = change(&mut g, |g| {
            act(g, Action::ActivateWith(anvil, 0, stone));
            settle(g);
        });
        let want: Vec<i32> = (0..n).map(|p| if p == 0 { 1 } else { -1 }).collect();
        assert_eq!(d, want);
        let made = tokens(&g, 0, "Construct");
        assert_eq!(made.len(), 1);
        assert_eq!((size(&g, made[0]), g.colors_of(made[0])), ((1, 1), [false; 5]));
        assert!(g.types_of(made[0]).artifact && g.types_of(made[0]).creature);
        // Once each turn: the Construct's own sacrifice makes no other.
        untap(&mut g, 0);
        act(&mut g, Action::ActivateWith(anvil, 0, made[0]));
        settle(&mut g);
        assert!(tokens(&g, 0, "Construct").is_empty());
        // Another player's turn: the ability works, the trigger doesn't.
        turn_of(&mut g, 4, 1);
        pass_to(&mut g, 0);
        let ring = put(&mut g, 0, "Sol Ring");
        untap(&mut g, 0);
        act(&mut g, Action::ActivateWith(anvil, 0, ring));
        settle(&mut g);
        assert!(!alive(&g, ring) && tokens(&g, 0, "Construct").is_empty());
    }
}

#[test]
fn oni_cult_anvil_sees_itself_leave_and_only_your_artifacts() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let anvil = put(&mut g, 0, "Oni-Cult Anvil");
        let theirs = put(&mut g, q, "Mind Stone");
        let bears = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, 0, "Disenchant", vec![on(theirs)]);
        cast(&mut g, 0, "Murder", vec![on(bears)]);
        assert!(!alive(&g, theirs) && !alive(&g, bears));
        assert!(tokens(&g, 0, "Construct").is_empty() && tokens(&g, q, "Construct").is_empty());
        cast(&mut g, 0, "Disenchant", vec![on(anvil)]);
        assert!(!alive(&g, anvil));
        assert_eq!(tokens(&g, 0, "Construct").len(), 1);
    }
}

// ---- Sorin, Lord of Innistrad ----

#[test]
fn sorin_makes_a_vampire_and_an_emblem_for_you_alone() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let sorin = walker(&mut g, 0, "Sorin, Lord of Innistrad", 3);
        act(&mut g, Action::Loyalty(sorin, 0));
        settle(&mut g);
        assert_eq!(g.obj(sorin).loyalty, 4);
        let t = tokens(&g, 0, "Vampire");
        assert_eq!(t.len(), 1);
        assert_eq!(
            (size(&g, t[0]), g.colors_of(t[0])),
            ((1, 1), [false, false, true, false, false])
        );
        assert!(g.keywords(t[0]).has(Keywords::LIFELINK));
        let theirs = put(&mut g, q, "Grizzly Bears");
        turn_of(&mut g, if n == 2 { 5 } else { 7 }, 0);
        act(&mut g, Action::Loyalty(sorin, 1));
        settle(&mut g);
        assert_eq!(g.obj(sorin).loyalty, 2);
        assert_eq!((size(&g, t[0]), size(&g, theirs)), ((2, 1), (2, 2)));
        // A creature that comes later, and with Sorin gone.
        g.move_card(sorin, Zone::Graveyard);
        let late = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(size(&g, late), (3, 2));
    }
}

#[test]
fn sorin_takes_the_creatures_and_planeswalkers_he_destroys() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let sorin = walker(&mut g, 0, "Sorin, Lord of Innistrad", 6);
        let angel = put(&mut g, q, "Serra Angel");
        let jace = walker(&mut g, 1, "Jace Beleren", 1);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let spared = put(&mut g, q, "Shivan Dragon");
        let ring = put(&mut g, q, "Sol Ring");
        act(&mut g, Action::Loyalty(sorin, 2));
        let offered = object_targets(&g);
        for x in [angel, jace, mine, spared] {
            assert!(offered.contains(&x));
        }
        assert!(
            !offered.contains(&sorin) && !offered.contains(&ring),
            "other planeswalkers"
        );
        run(&mut g, choose(vec![on(angel), on(jace), on(mine)]));
        for x in [angel, jace, mine] {
            assert!(alive(&g, x), "returned");
            assert_eq!(g.obj(x).controller, 0);
        }
        assert_eq!(g.obj(jace).loyalty, 3, "a new object, with its printed loyalty");
        assert_eq!(g.obj(spared).controller, q);
        assert_eq!(g.obj(sorin).zone, Zone::Graveyard, "no loyalty left");
    }
}

#[test]
fn sorin_returns_only_cards_put_into_a_graveyard_this_way() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let sorin = walker(&mut g, 0, "Sorin, Lord of Innistrad", 6);
        let old = graveyard(&mut g, q, "Serra Angel");
        let bears = put(&mut g, q, "Grizzly Bears");
        let dragon = put(&mut g, q, "Shivan Dragon");
        act(&mut g, Action::Loyalty(sorin, 2));
        // "Up to": two targets only. In response one of them leaves.
        act(&mut g, Action::Target(on(bears)));
        act(&mut g, Action::Target(on(dragon)));
        while !matches!(g.pending, Pending::Priority(_)) {
            let a = no_or_first(&g);
            act(&mut g, a);
        }
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        run(&mut g, pick(vec![on(bears)]));
        assert!(alive(&g, dragon), "destroyed by Sorin");
        assert_eq!(g.obj(dragon).controller, 0);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "Murder put it there");
        assert_eq!(g.obj(old).zone, Zone::Graveyard, "{n} seats");
    }
}

#[test]
fn sorin_can_target_himself_as_a_creature() {
    let mut g = game2();
    put(&mut g, 0, "Mycosynth Lattice");
    let karn = walker(&mut g, 0, "Karn, the Great Creator", 5);
    let sorin = walker(&mut g, 0, "Sorin, Lord of Innistrad", 7);
    act(&mut g, Action::Loyalty(karn, 0));
    run(&mut g, pick(vec![on(sorin)]));
    assert!(g.types_of(sorin).creature && g.types_of(sorin).planeswalker);
    g.objects[sorin.0 as usize].since_turn = 0;
    act(&mut g, Action::Loyalty(sorin, 2));
    assert!(
        object_targets(&g).contains(&sorin),
        "\"creatures and/or other planeswalkers\""
    );
    run(&mut g, choose(vec![on(sorin)]));
    assert!(alive(&g, sorin));
    assert_eq!(g.obj(sorin).loyalty, 3);
}

// ---- Frontline Heroism ----

#[test]
fn frontline_heroism_copies_the_spell_onto_a_new_soldier() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Frontline Heroism");
        cast_with(&mut g, card, first);
        let t = tokens(&g, 0, "Soldier");
        assert_eq!(t.len(), 1);
        assert_eq!((size(&g, t[0]), g.colors_of(t[0])), ((1, 1), RED));
        assert!(g.keywords(t[0]).has(Keywords::HASTE));
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        cast(&mut g, 0, "Giant Growth", vec![on(bears)]);
        let t = tokens(&g, 0, "Soldier");
        assert_eq!(t.len(), 2);
        assert_eq!((size(&g, t[0]), size(&g, t[1])), ((1, 1), (4, 4)));
        assert_eq!(size(&g, bears), (5, 5));
        // Not another player's creature, nor another player's spell on yours.
        cast(&mut g, 0, "Giant Growth", vec![on(theirs)]);
        cast(&mut g, q, "Giant Growth", vec![on(bears)]);
        assert_eq!(tokens(&g, 0, "Soldier").len(), 2);
        assert!(tokens(&g, q, "Soldier").is_empty());
        assert_eq!((size(&g, theirs), size(&g, bears)), ((5, 5), (8, 8)));
    }
}

// ---- Wort, the Raidmother ----

#[test]
fn wort_brings_two_goblins_and_gives_conspire() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let wort = hand(&mut g, 0, "Wort, the Raidmother");
        cast_with(&mut g, wort, first);
        let t = tokens(&g, 0, "Goblin Warrior");
        assert_eq!(t.len(), 2);
        for &x in &t {
            assert_eq!(
                (size(&g, x), g.colors_of(x)),
                ((1, 1), [false, false, false, true, true])
            );
            assert!(g.has_subtype(x, "Goblin") && g.has_subtype(x, "Warrior"));
        }
        untap(&mut g, 0);
        // Conspire: the two Goblins (summoning sick, but it isn't {T}) for a copy at another player.
        let c = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Pick(t[0]));
        act(&mut g, Action::Pick(t[1]));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(t.iter().all(|&x| g.obj(x).tapped));
        run(&mut g, pick(vec![Target::Player(q)]));
        let mut want = vec![40; n];
        want[1] -= 3;
        want[q] -= 3;
        assert_eq!(life(&g), want);
        // A blue spell has no conspire, whatever is untapped.
        untap(&mut g, 0);
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(opt));
        assert_eq!(g.pending, Pending::Priority(0));
        settle(&mut g);
        // Another player's red spell neither.
        put(&mut g, q, "Fire Elemental");
        put(&mut g, q, "Fire Elemental");
        cast(&mut g, q, "Lightning Bolt", vec![Target::Player(0)]);
        assert_eq!(life(&g)[0], 37);
        assert!(named(&g, q, "Fire Elemental").iter().all(|&x| !g.obj(x).tapped));
    }
}

// ---- Formless Genesis ----

#[test]
fn formless_genesis_counts_your_land_cards_and_has_retrace() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Formless Genesis");
        for _ in 0..3 {
            graveyard(&mut g, 0, "Forest");
        }
        graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, aim(n), "Forest");
        assert!(g.has_subtype(card, "Goblin"), "changeling");
        act(&mut g, Action::Cast(card));
        settle(&mut g);
        let made = tokens(&g, 0, "Shapeshifter");
        assert_eq!(made.len(), 1);
        assert_eq!((size(&g, made[0]), g.colors_of(made[0])), ((3, 3), [false; 5]));
        assert!(g.keywords(made[0]).has(Keywords::DEATHTOUCH) && g.has_subtype(made[0], "Goblin"));
        // From the graveyard for a land card, which counts too.
        let land = hand(&mut g, 0, "Plains");
        act(&mut g, Action::CastWith(card, land));
        settle(&mut g);
        assert_eq!(g.obj(card).zone, Zone::Graveyard);
        let sizes: Vec<_> = tokens(&g, 0, "Shapeshifter")
            .iter()
            .map(|&x| size(&g, x))
            .collect();
        assert_eq!(sizes, [(3, 3), (4, 4)]);
    }
}

// ---- Adipose Offspring ----

#[test]
fn adipose_offspring_makes_one_alien_or_the_sacrificed_toughness() {
    for n in [2, 4] {
        for emerged in [false, true] {
            let mut g = multi(n);
            let card = hand(&mut g, 0, "Adipose Offspring");
            let angel = put(&mut g, 0, "Serra Angel");
            act(
                &mut g,
                if emerged {
                    Action::CastWith(card, angel)
                } else {
                    Action::Cast(card)
                },
            );
            settle(&mut g);
            assert_eq!(alive(&g, angel), !emerged);
            let t = tokens(&g, 0, "Alien");
            assert_eq!(t.len(), if emerged { 4 } else { 1 });
            for &x in &t {
                assert_eq!(size(&g, x), (2, 2));
                assert_eq!(g.colors_of(x), [true, false, false, false, false]);
            }
            assert_eq!(
                lands(&g, 0).1,
                if emerged { 1 } else { 4 },
                "{{5}}{{W}} less five"
            );
        }
    }
}

// ---- Angelic Sell-Sword ----

#[test]
fn angelic_sell_sword_hires_for_each_nontoken_creature() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Angelic Sell-Sword");
        cast_with(&mut g, card, first);
        let t = tokens(&g, 0, "Mercenary");
        assert_eq!(t.len(), 1, "itself, and not the token");
        assert_eq!((size(&g, t[0]), g.colors_of(t[0])), ((1, 1), RED));
        cast(&mut g, 0, "Grizzly Bears", vec![]);
        assert_eq!(tokens(&g, 0, "Mercenary").len(), 2);
        // The Mercenary's ability: a creature you control, only as a sorcery.
        g.objects[t[0].0 as usize].since_turn = 0;
        let theirs = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Activate(t[0], 0));
        assert!(!object_targets(&g).contains(&theirs));
        run(&mut g, pick(vec![on(card)]));
        assert_eq!(size(&g, card), (5, 4));
        // Another player's creature hires nobody.
        turn_of(&mut g, 4, 1);
        assert_eq!(size(&g, card), (4, 4), "until end of turn");
        cast(&mut g, 1, "Grizzly Bears", vec![]);
        assert_eq!(tokens(&g, 0, "Mercenary").len(), 2);
        assert!(tokens(&g, 1, "Mercenary").is_empty());
        pass_to(&mut g, 0);
        untap(&mut g, 0);
        assert!(!g.legal_actions().contains(&Action::Activate(t[0], 0)), "sorcery");
    }
}

#[test]
fn angelic_sell_sword_draws_only_with_six_power() {
    for n in [2, 4] {
        for (counters, drawn) in [(0, 0), (1, 0), (2, 1)] {
            let mut g = multi(n);
            let card = put(&mut g, 0, "Angelic Sell-Sword");
            g.objects[card.0 as usize].counters = counters;
            let before = g.players[0].hand.len();
            fight(&mut g, aim(n), &[card], &[], first);
            assert_eq!(g.players[0].hand.len(), before + drawn, "{} power", 4 + counters);
            assert_eq!(life(&g)[aim(n)], 36 - counters);
        }
    }
}

#[test]
fn angelic_sell_sword_checks_its_power_again() {
    // "If its power is 6 or greater" is asked again as the ability resolves (CR 603.4).
    let mut g = game2();
    let card = put(&mut g, 0, "Angelic Sell-Sword");
    g.objects[card.0 as usize].counters = 2;
    let before = g.players[0].hand.len();
    declare(&mut g, 1, &[card]);
    assert_eq!(g.items.len(), 1);
    g.objects[card.0 as usize].counters = 0;
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn angelic_sell_sword_draws_with_its_last_power() {
    // It's gone as the ability resolves: its power as it last existed counts (CR 608.2h).
    for n in [2, 4] {
        let mut g = multi(n);
        let card = put(&mut g, 0, "Angelic Sell-Sword");
        g.objects[card.0 as usize].counters = 2;
        declare(&mut g, aim(n), &[card]);
        assert_eq!(g.items.len(), 1);
        pass_to(&mut g, 0);
        let before = g.players[0].hand.len();
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        run(&mut g, pick(vec![on(card)]));
        assert!(!alive(&g, card));
        assert_eq!(g.players[0].hand.len(), before + 1, "{n} seats");
    }
}

// ---- March of the Canonized ----

#[test]
#[ignore = "needs bugs103"]
fn march_of_the_canonized_that_left_still_brings_x_vampires() {
    // The trigger's X is the spell's, though the card is gone (CR 107.3m).
    for n in [2, 4] {
        let mut g = multi(n);
        let march = hand(&mut g, 0, "March of the Canonized");
        act(&mut g, Action::CastX(march, 3));
        resolve_one(&mut g, first);
        assert_eq!(g.items.len(), 1, "the trigger");
        let card = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, card, pick(vec![on(march)]));
        assert_eq!(g.obj(march).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Vampire").len(), 3, "{n} seats");
        assert!((1..n).all(|p| tokens(&g, p, "Vampire").is_empty()));
    }
}

#[test]
fn march_of_the_canonized_brings_x_vampires_and_a_demon_for_devotion() {
    for n in [2, 4] {
        for angels in [2, 3] {
            let mut g = multi(n);
            let march = hand(&mut g, 0, "March of the Canonized");
            act(&mut g, Action::CastX(march, 3));
            settle(&mut g);
            let t = tokens(&g, 0, "Vampire");
            assert_eq!(t.len(), 3);
            for &x in &t {
                assert_eq!(size(&g, x), (1, 1));
                assert_eq!(g.colors_of(x), [true, false, false, false, false]);
                assert!(g.keywords(x).has(Keywords::LIFELINK));
            }
            // Its own {W}{W} and {W}{W} for each Angel: six, or eight.
            for _ in 0..angels {
                put(&mut g, 0, "Serra Angel");
            }
            // Not in the other players' upkeeps.
            to_step(&mut g, 4, Step::Main1);
            assert!(tokens(&g, 0, "Vampire Demon").is_empty());
            turn_of(&mut g, if n == 2 { 5 } else { 7 }, 0);
            let demons = tokens(&g, 0, "Vampire Demon");
            assert_eq!(demons.len(), usize::from(angels == 3), "{angels} Angels");
            for &x in &demons {
                assert_eq!(size(&g, x), (4, 3));
                assert_eq!(g.colors_of(x), [true, false, true, false, false]);
                assert!(g.keywords(x).has(Keywords::FLYING));
            }
            assert!((1..n).all(|p| tokens(&g, p, "Vampire Demon").is_empty()));
        }
    }
}

// ---- nothing else changes ----

/// Two games in lockstep, the second with this lane's cards in exile (so every hook they use is on) where
/// the first has Plains: existing cards play exactly the same.
fn my_cards_change_nothing(n: usize, seed: u64) {
    let start = |mine: bool| {
        let mut g = game_with(n, 4);
        g.multi_combat = n > 2;
        for p in 0..n {
            for c in [
                "Grizzly Bears",
                "Serra Angel",
                "Wall of Omens",
                "Mind Stone",
                "Llanowar Elves",
            ] {
                put(&mut g, p, c);
            }
            walker(&mut g, p, "Jace Beleren", 3);
            for c in [
                "Murder",
                "Giant Growth",
                "Lightning Bolt",
                "Disenchant",
                "Rancor",
                "Unsummon",
            ] {
                hand(&mut g, p, c);
            }
        }
        for name in bolt_cards::scripts::W4_C_SET3_SCRIPTED {
            let card = if mine { cid(name) } else { cid("Plains") };
            g.add_card(0, card, Zone::Exile);
        }
        g
    };
    let (mut a, mut b) = (start(false), start(true));
    let mut x = seed;
    for step in 0..500 {
        assert_eq!(a.pending, b.pending, "step {step}");
        assert_eq!(a.items, b.items, "step {step}");
        assert_eq!(life(&a), life(&b), "step {step}");
        if a.is_over() {
            break;
        }
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "step {step}");
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let choice = l[(x >> 33) as usize % l.len()];
        assert_eq!(
            act(&mut a, choice),
            act(&mut b, choice),
            "step {step}: {choice:?}"
        );
        for (o, q) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (o.zone, o.zcc, o.counters, o.tapped, o.controller),
                (q.zone, q.zcc, q.counters, q.tapped, q.controller),
                "step {step}"
            );
        }
    }
}

#[test]
fn games_without_my_cards_stay_the_same() {
    for seed in 41..=44 {
        my_cards_change_nothing(2, seed);
    }
    for seed in 51..=52 {
        my_cards_change_nothing(4, seed);
    }
}
