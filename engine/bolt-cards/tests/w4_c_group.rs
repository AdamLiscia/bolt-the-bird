//! Cards push 4 core, lane group: each player, or each opponent, makes their own choice. Scripts in
//! src/scripts/w4_c_group.rs. Helpers copied from tests/w3_c_h.rs.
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

// ---- this lane ----

/// The seat that has to answer now.
fn who(g: &Game) -> usize {
    g.pending.player().expect("someone to answer")
}

/// The top card of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

/// Plays on until `done`: passes, declares no attacks unless one is forced, else the first answer.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) if l.contains(&Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => l[0],
        };
        act(g, a);
    }
}

fn asked(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(_))
}

/// Seat 0 casts `name`; stops at the first question.
fn cast_until_asked(g: &mut Game, name: &str) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    until(g, asked);
    c
}

#[test]
fn every_lane_w4_c_group_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GROUP_SCRIPTED {
        supported(name);
        let d = &set("CMD").unwrap().defs[cid(name)];
        assert!(d.lp_pb.w4c_group, "{name} doesn't turn the lane's hooks on");
    }
}

#[test]
fn the_hooks_do_nothing_without_a_lane_card() {
    let mut g = multi(4);
    assert!(!g.w4cgroup.on);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let mut h = g.clone();
    h.w4cgroup.on = true;
    // The same spell, attack, turn and concession, with the lane's hooks off and on.
    let play = |g: &mut Game| {
        let mut seen = vec![];
        let elves = put(g, 0, "Llanowar Elves");
        let murder = hand(g, 0, "Murder");
        act(g, Action::Cast(murder));
        seen.push(format!("{:?} {:?}", g.pending, g.legal_actions()));
        act(g, Action::Target(obj(bears)));
        run(g, first);
        combat(g, &[(elves, 3)], first);
        seen.push(format!(
            "{:?} {:?} {:?}",
            life(g),
            zone(g, bears),
            g.legal_actions()
        ));
        let murder = hand(g, 0, "Murder");
        untap_basics(g);
        act(g, Action::Cast(murder));
        g.concede(2);
        seen.push(format!("{:?} {:?}", g.pending, g.legal_actions()));
        act(g, Action::Target(obj(elves)));
        run(g, first);
        turn_of(g, 4, 1);
        seen.push(format!("{:?} {:?}", life(g), g.legal_actions()));
        seen
    };
    assert_eq!(play(&mut g), play(&mut h));
    assert!(!g.w4cgroup.on);
    put(&mut g, 0, "Grave Sifter");
    assert!(g.w4cgroup.on);
}

// ---- Summon: Valefor ----

#[test]
fn valefor_each_opponent_picks_among_their_greatest_mana_values() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Darksteel Colossus");
    let (a1, b1) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Serra Angel"));
    let small = put(&mut g, 1, "Grizzly Bears");
    let only = put(&mut g, 2, "Llanowar Elves");
    let (a3, b3) = (put(&mut g, 3, "Grizzly Bears"), put(&mut g, 3, "Grizzly Bears"));
    cast_until_asked(&mut g, "Summon: Valefor");
    // Seat 1 first, among the two five-drops only; nothing has moved yet.
    assert_eq!(who(&g), 1);
    assert_eq!(g.legal_actions(), vec![Action::Pick(a1), Action::Pick(b1)]);
    act(&mut g, Action::Pick(b1));
    // Seat 2 has one creature: no question. Seat 3 knows what was chosen before.
    assert_eq!(who(&g), 3);
    assert_eq!(g.w4cgroup.choices(), vec![(1, b1), (2, only)]);
    assert_eq!(zone(&g, b1), Zone::Battlefield);
    act(&mut g, Action::Pick(a3));
    run(&mut g, first);
    for x in [b1, only, a3] {
        assert_eq!(zone(&g, x), Zone::Hand);
    }
    for x in [mine, a1, small, b3] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

#[test]
fn valefor_a_stolen_creature_goes_back_to_its_owners_hand() {
    let mut g = multi(4);
    let stolen = put(&mut g, 3, "Serra Angel");
    g.objects[stolen.0 as usize].controller = 2;
    cast(&mut g, "Summon: Valefor", first);
    assert_eq!(zone(&g, stolen), Zone::Hand);
    assert!(g.players[3].hand.contains(&stolen));
}

#[test]
fn valefor_goes_on_without_a_player_who_leaves_while_choosing() {
    let mut g = multi(4);
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Grizzly Bears");
    }
    cast_until_asked(&mut g, "Summon: Valefor");
    let a = first(&g);
    act(&mut g, a);
    assert_eq!(who(&g), 2);
    g.concede(2);
    assert_eq!(who(&g), 3, "the next opponent is asked");
    let a = first(&g);
    act(&mut g, a);
    run(&mut g, first);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 3, "Grizzly Bears").len(), 1);
}

#[test]
fn valefor_finishes_after_its_controller_has_left() {
    let mut g = multi(4);
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Grizzly Bears");
    }
    cast_until_asked(&mut g, "Summon: Valefor");
    let a = first(&g);
    act(&mut g, a);
    assert_eq!(who(&g), 2);
    g.concede(0);
    // The others still choose, and what seat 1 chose counts.
    for q in [2, 3] {
        assert_eq!((who(&g), g.w4cgroup.choices().len()), (q, q - 1));
        let a = first(&g);
        act(&mut g, a);
    }
    assert!(!asked(&g), "{:?}", g.decision);
    for q in 1..4 {
        assert_eq!((named(&g, q, "Grizzly Bears").len(), hands(&g)[q]), (1, 1));
    }
    until(&mut g, |g| g.turn == 4);
}

#[test]
fn valefors_later_chapters_tap_and_stun() {
    let mut g = multi(4);
    let v = cast(&mut g, "Summon: Valefor", first);
    let bears = put(&mut g, 2, "Grizzly Bears");
    turn_with(&mut g, 7, 0, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert!(o(&g, bears).tapped);
    assert_eq!(o(&g, bears).stun, 1);
}

// ---- Grave Sifter ----

#[test]
fn grave_sifter_each_player_returns_cards_of_their_own_type() {
    let mut g = multi(4);
    let elf0 = graveyard(&mut g, 0, "Llanowar Elves");
    let bear0 = graveyard(&mut g, 0, "Grizzly Bears");
    let shifter0 = graveyard(&mut g, 0, "Changeling Outcast");
    let (elf2, elf2b) = (
        graveyard(&mut g, 2, "Llanowar Elves"),
        graveyard(&mut g, 2, "Elvish Mystic"),
    );
    let murder1 = graveyard(&mut g, 1, "Murder");
    let bear3 = graveyard(&mut g, 3, "Grizzly Bears");
    cast_until_asked(&mut g, "Grave Sifter");
    assert_eq!(who(&g), 0);
    let Some(Decision::W4cGroupType { options }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(options, ["Bear", "Druid", "Elf", "Shapeshifter"]);
    act(&mut g, Action::Mode(0)); // Bear: the changeling is one too, the Elf isn't
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(bear0)) && l.contains(&Action::Pick(shifter0)));
    assert!(l.contains(&Action::No) && !l.contains(&Action::Pick(elf0)));
    act(&mut g, Action::Pick(bear0));
    act(&mut g, Action::Pick(shifter0));
    // Seat 1's graveyard has no creature type: seat 2 next, and nothing has moved.
    assert_eq!(who(&g), 2);
    assert_eq!(zone(&g, bear0), Zone::Graveyard);
    let Some(Decision::W4cGroupType { options }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    let elf = options.iter().position(|t| t == "Elf").unwrap() as u8;
    act(&mut g, Action::Mode(elf));
    act(&mut g, Action::Pick(elf2));
    act(&mut g, Action::No); // any number: one of the two
    assert_eq!(who(&g), 3);
    act(&mut g, Action::No); // a type it has no card of
    run(&mut g, first);
    for x in [bear0, shifter0, elf2] {
        assert_eq!(zone(&g, x), Zone::Hand);
    }
    for x in [elf0, elf2b, murder1, bear3] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
}

#[test]
fn grave_sifter_a_player_leaves_between_type_and_cards() {
    let mut g = multi(4);
    for q in 1..4 {
        graveyard(&mut g, q, "Llanowar Elves");
    }
    cast_until_asked(&mut g, "Grave Sifter");
    assert_eq!(who(&g), 1);
    act(&mut g, Action::Mode(0));
    g.concede(1);
    assert_eq!(who(&g), 2);
    assert!(matches!(g.decision, Some(Decision::W4cGroupType { .. })));
    act(&mut g, Action::Mode(0));
    let a = first(&g);
    act(&mut g, a);
    run(&mut g, first);
    assert_eq!(hands(&g)[2], 1);
}

// ---- Borderland Explorer, Noble Benefactor ----

#[test]
fn borderland_explorer_discards_together_then_only_discarders_search() {
    let mut g = multi(4);
    let c0 = hand(&mut g, 0, "Murder");
    let c1 = hand(&mut g, 1, "Unsummon");
    let c2 = hand(&mut g, 2, "Grizzly Bears");
    let (l0, l2) = (top(&mut g, 0, "Island"), top(&mut g, 2, "Island"));
    untap_basics(&mut g);
    let explorer = hand(&mut g, 0, "Borderland Explorer");
    act(&mut g, Action::Cast(explorer));
    until(&mut g, asked);
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Discard(c0));
    // The next seat knows that seat 0 discards, not what: it isn't in the question or in public.
    assert_eq!((who(&g), g.w4cgroup.discarding()), (1, vec![0]));
    assert_eq!(g.decision, Some(Decision::W4cGroupDiscard { may: true }));
    assert!(g.w4cgroup.choices().is_empty());
    assert_eq!(zone(&g, c0), Zone::Hand);
    act(&mut g, Action::No);
    act(&mut g, Action::Discard(c2)); // seat 3 has no card: no question
    assert_eq!((zone(&g, c0), zone(&g, c2)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(zone(&g, c1), Zone::Hand);
    // Seat 0 searches first; what it finds isn't shown until seat 2 has searched too.
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Yes);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Murder")));
    act(&mut g, Action::Pick(l0));
    assert_eq!((who(&g), zone(&g, l0)), (2, Zone::Library));
    act(&mut g, Action::Yes);
    act(&mut g, Action::Pick(l2));
    run(&mut g, first);
    assert_eq!((zone(&g, l0), zone(&g, l2)), (Zone::Hand, Zone::Hand));
    assert_eq!(hands(&g), vec![1, 1, 1, 0]);
}

#[test]
fn borderland_explorer_a_searcher_leaves() {
    let mut g = multi(4);
    for q in 0..3 {
        hand(&mut g, q, "Murder");
    }
    let l2 = top(&mut g, 2, "Island");
    let mine = hand(&mut g, 0, "Borderland Explorer");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(mine));
    until(&mut g, asked);
    for _ in 0..3 {
        let a = first(&g);
        act(&mut g, a); // each discards
    }
    act(&mut g, Action::No); // seat 0 doesn't search
    assert_eq!(who(&g), 1);
    act(&mut g, Action::Yes);
    g.concede(1); // in the middle of the search
    assert_eq!(who(&g), 2);
    act(&mut g, Action::Yes);
    act(&mut g, Action::Pick(l2));
    run(&mut g, first);
    assert_eq!(zone(&g, l2), Zone::Hand);
}

#[test]
fn noble_benefactor_each_player_may_search_when_it_dies() {
    let mut g = multi(4);
    let noble = put(&mut g, 0, "Noble Benefactor");
    let (c1, c3) = (top(&mut g, 1, "Murder"), top(&mut g, 3, "Serra Angel"));
    zap(&mut g, "Murder", noble, |g| {
        let l = g.legal_actions();
        match who(g) {
            1 | 3 if l.contains(&Action::Yes) => Action::Yes,
            1 => Action::Pick(c1),
            3 => Action::Pick(c3),
            _ => Action::No,
        }
    });
    assert_eq!((zone(&g, c1), zone(&g, c3)), (Zone::Hand, Zone::Hand));
    assert_eq!(hands(&g), vec![0, 1, 0, 1]);
}

// ---- Conundrum Sphinx ----

#[test]
fn conundrum_sphinx_each_player_names_then_reveals() {
    let mut g = multi(4);
    let sphinx = put(&mut g, 0, "Conundrum Sphinx");
    let c0 = top(&mut g, 0, "Murder");
    let c1 = top(&mut g, 1, "Murder");
    let c2 = top(&mut g, 2, "Serra Angel");
    let c3 = top(&mut g, 3, "Murder");
    let mut order = vec![];
    attack(&mut g, &[(sphinx, 2)], |g| {
        assert!(matches!(
            g.decision,
            Some(Decision::W4cGroupName { creature: false, .. })
        ));
        order.push(who(g));
        // The names on offer are in alphabetical order, whatever the library's order is.
        let names: Vec<&str> = g
            .legal_actions()
            .iter()
            .filter_map(|a| match a {
                Action::Pick(x) => Some(g.def_of(*x).name.as_str()),
                _ => None,
            })
            .collect();
        assert!(names.windows(2).all(|w| w[0] < w[1]), "{names:?}");
        let mine = |n: &str| {
            let l = g.legal_actions();
            let x = l
                .iter()
                .find(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == n));
            *x.unwrap_or_else(|| panic!("{n} not offered"))
        };
        match who(g) {
            0 => mine("Murder"),
            1 => mine("Plains"), // wrong
            2 => mine("Serra Angel"),
            _ => Action::No, // another name
        }
    });
    assert_eq!(order, vec![0, 1, 2, 3]);
    assert_eq!((zone(&g, c0), zone(&g, c2)), (Zone::Hand, Zone::Hand));
    assert_eq!(g.players[1].library.first(), Some(&c1), "on the bottom");
    assert_eq!(g.players[3].library.first(), Some(&c3));
}

// ---- Zndrsplt's Judgment ----

#[test]
fn zndrsplts_judgment_friends_copy_and_foes_return() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Serra Angel");
    let (a1, b1) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    let (a2, b2) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Llanowar Elves"));
    let c = hand(&mut g, 0, "Zndrsplt's Judgment");
    cast_with(&mut g, c, |g| match g.decision.as_ref().expect("a question") {
        Decision::W4cGroupFriendOrFoe { player } => {
            assert_eq!(who(g), 0, "the controller chooses for everyone");
            Action::Mode(u8::from(*player == 1 || *player == 3))
        }
        Decision::W4cGroupPick { from, may, .. } => {
            assert!(!may);
            match who(g) {
                2 => {
                    assert_eq!(from, &[a2, b2]);
                    Action::Pick(b2)
                }
                1 => {
                    // Foes choose after the friends' tokens are there.
                    assert_eq!(tokens(g, 2, "Llanowar Elves").len(), 1);
                    Action::Pick(a1)
                }
                q => panic!("seat {q} has one creature or none"),
            }
        }
        d => panic!("{d:?}"),
    });
    assert_eq!(tokens(&g, 0, "Serra Angel").len(), 1);
    assert_eq!(tokens(&g, 2, "Llanowar Elves").len(), 1);
    assert_eq!(tokens(&g, 2, "Grizzly Bears").len(), 0);
    assert_eq!(zone(&g, a1), Zone::Hand);
    for x in [mine, b1, a2, b2] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

// ---- The Horus Heresy ----

#[test]
fn horus_heresy_takes_draws_and_destroys() {
    let mut g = multi(4);
    let (a1, b1) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    let a2 = put(&mut g, 2, "Llanowar Elves");
    let a3 = put(&mut g, 3, "Grizzly Bears");
    let saga = hand(&mut g, 0, "The Horus Heresy");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(saga));
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(a1)));
    assert!(!can(&g, Action::Target(obj(b1))), "one for each opponent");
    act(&mut g, Action::Target(obj(a2)));
    act(&mut g, Action::No); // up to one: none of seat 3's
    run(&mut g, first);
    let own = |g: &Game| [a1, b1, a2, a3].map(|x| controller(g, x));
    assert_eq!(own(&g), [0, 1, 0, 3]);
    turn_of(&mut g, 7, 0);
    assert_eq!(hands(&g)[0], 3, "the turn's card, and one for each of the two");
    // III: starting with seat 0, any creature; then the Saga goes, and what's left goes home.
    let mut order = vec![];
    turn_with(&mut g, 11, 0, |g| {
        if !matches!(g.decision, Some(Decision::W4cGroupPick { .. })) {
            return first(g);
        }
        order.push(who(g));
        Action::Pick(if who(g) == 3 { a1 } else { b1 })
    });
    assert_eq!(order, vec![0, 1, 2, 3]);
    assert_eq!((zone(&g, a1), zone(&g, b1)), (Zone::Graveyard, Zone::Graveyard));
    assert!(g.players[1].graveyard.contains(&a1));
    assert_eq!(zone(&g, saga), Zone::Graveyard);
    assert_eq!((controller(&g, a2), controller(&g, a3)), (2, 3));
}

#[test]
fn horus_heresy_takes_nothing_if_it_left_first() {
    for back in [false, true] {
        let mut g = multi(4);
        let a2 = put(&mut g, 2, "Grizzly Bears");
        let saga = hand(&mut g, 0, "The Horus Heresy");
        untap_basics(&mut g);
        act(&mut g, Action::Cast(saga));
        until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        act(&mut g, Action::Target(obj(a2)));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::No);
        }
        assert_eq!(g.items.len(), 1, "chapter I waits on the stack");
        // It leaves, and with `back` is there again: a new object (CR 400.7).
        g.battlefield.retain(|&x| x != saga);
        let o = &mut g.objects[saga.0 as usize];
        o.zcc += if back { 2 } else { 1 };
        if back {
            g.battlefield.push(saga);
        } else {
            o.zone = Zone::Graveyard;
            g.players[0].graveyard.push(saga);
        }
        run(&mut g, first);
        assert_eq!(controller(&g, a2), 2);
    }
}

// ---- Oath of Druids, Oath of Lieges ----

#[test]
fn oath_of_druids_the_active_player_chooses_the_target_and_may_reveal() {
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Druids");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Llanowar Elves");
    put(&mut g, 1, "Llanowar Elves");
    for _ in 0..3 {
        put(&mut g, 3, "Llanowar Elves");
    }
    let angel = top(&mut g, 1, "Serra Angel");
    let murder = top(&mut g, 1, "Murder");
    until(&mut g, |g| {
        g.turn == 4 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    // Seat 1, not the enchantment's controller; seat 2 has as many creatures, not more.
    assert_eq!(who(&g), 1);
    let l = g.legal_actions();
    let player = |q: usize| Action::Target(Target::Player(q));
    assert!(l.contains(&player(0)) && l.contains(&player(3)));
    assert!(!l.contains(&player(1)) && !l.contains(&player(2)));
    act(&mut g, player(3));
    until(&mut g, asked);
    assert_eq!(who(&g), 1);
    act(&mut g, Action::Yes);
    run(&mut g, first);
    assert_eq!((zone(&g, angel), controller(&g, angel)), (Zone::Battlefield, 1));
    assert_eq!(zone(&g, murder), Zone::Graveyard);
}

#[test]
fn oath_of_druids_is_optional_and_needs_the_target_to_have_more_still() {
    // Declined.
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Druids");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let angel = top(&mut g, 1, "Serra Angel");
    let mut h = g.clone();
    until(&mut g, |g| g.turn == 4 && asked(g));
    act(&mut g, Action::No);
    run(&mut g, first);
    assert_eq!(zone(&g, angel), Zone::Library);
    // Seat 2's creature dies in response: the target is illegal.
    until(&mut h, |g| {
        g.turn == 4 && !g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    act(&mut h, Action::PassPriority);
    act(&mut h, Action::PassPriority);
    act(&mut h, Action::PassPriority);
    assert_eq!(h.pending, Pending::Priority(0));
    let murder = hand(&mut h, 0, "Murder");
    untap_basics(&mut h);
    act(&mut h, Action::Cast(murder));
    act(&mut h, Action::Target(obj(bears)));
    run(&mut h, |g| panic!("nobody is asked: {:?}", g.decision));
    assert_eq!(zone(&h, angel), Zone::Library);
}

#[test]
fn oath_of_druids_the_active_player_leaves_while_choosing() {
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Druids");
    put(&mut g, 2, "Grizzly Bears");
    until(&mut g, |g| {
        g.turn == 4 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    g.concede(1);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    assert!(g.items.is_empty());
    until(&mut g, |g| g.turn == 5);
    assert_eq!(g.active, 2);
}

#[test]
fn oath_of_lieges_fetches_a_basic_for_the_active_player() {
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Lieges");
    put(&mut g, 3, "Island");
    let land = top(&mut g, 2, "Island");
    until(&mut g, |g| {
        g.turn == 5 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    assert_eq!(who(&g), 2);
    // Seat 1 may have fetched a land on its own turn; seat 0 has as many lands as seat 2, not more.
    assert!(can(&g, Action::Target(Target::Player(3))));
    assert!(!can(&g, Action::Target(Target::Player(0))) && !can(&g, Action::Target(Target::Player(2))));
    act(&mut g, Action::Target(Target::Player(3)));
    until(&mut g, asked);
    act(&mut g, Action::Yes);
    assert_eq!(who(&g), 2);
    act(&mut g, Action::Pick(land));
    run(&mut g, first);
    assert_eq!((zone(&g, land), controller(&g, land)), (Zone::Battlefield, 2));
    assert!(!o(&g, land).tapped);
}

// ---- The Beamtown Bullies ----

#[test]
fn beamtown_bullies_give_a_goaded_creature_to_the_player_whose_turn_it_is() {
    let mut g = multi(4);
    let bullies = put(&mut g, 0, "The Beamtown Bullies");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Conundrum Sphinx");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let legend = graveyard(&mut g, 0, "Nihiloor");
    assert!(!can(&g, Action::Activate(bullies, 0)), "not on your own turn");
    turn_of(&mut g, 5, 2);
    until(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(bullies, 0));
    assert_eq!(g.legal_actions(), vec![Action::Target(Target::Player(2))]);
    act(&mut g, Action::Target(Target::Player(2)));
    assert!(!can(&g, Action::Target(obj(theirs))) && !can(&g, Action::Target(obj(legend))));
    act(&mut g, Action::Target(obj(angel)));
    run(&mut g, first);
    assert_eq!((zone(&g, angel), controller(&g, angel)), (Zone::Battlefield, 2));
    assert!(g.keywords(angel).has(Keywords::HASTE));
    // Goaded by seat 0: it has to attack, and somebody else.
    until(&mut g, |g| g.pending == Pending::DeclareAttackers(2));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::FinishAttacks) && !l.contains(&Action::AttackPlayer(angel, 0)));
    act(&mut g, Action::AttackPlayer(angel, 3));
    until(&mut g, |g| g.turn == 6);
    assert_eq!(zone(&g, angel), Zone::Exile);
    assert_eq!(o(&g, angel).owner, 0);
}

// ---- S.S. Botany Bay ----

#[test]
fn botany_bay_exiles_and_brings_back_your_own_creatures() {
    let mut g = multi(4);
    let bay = put(&mut g, 0, "S.S. Botany Bay");
    let (mine, other) = (
        graveyard(&mut g, 0, "Serra Angel"),
        graveyard(&mut g, 0, "Murder"),
    );
    let (a1, b1) = (
        graveyard(&mut g, 1, "Grizzly Bears"),
        graveyard(&mut g, 1, "Murder"),
    );
    let only = graveyard(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(bay, 0));
    until(&mut g, asked);
    assert_eq!((who(&g), can(&g, Action::No)), (1, false), "an opponent has to");
    act(&mut g, Action::Pick(a1));
    // Seat 2 had one card, seat 3 none; then you may.
    assert_eq!((who(&g), can(&g, Action::No)), (0, true));
    assert_eq!((zone(&g, a1), zone(&g, only)), (Zone::Exile, Zone::Exile));
    act(&mut g, Action::Pick(mine));
    run(&mut g, first);
    assert_eq!((zone(&g, mine), zone(&g, other)), (Zone::Exile, Zone::Graveyard));
    assert_eq!(zone(&g, b1), Zone::Graveyard);
    let o = &mut g.objects[bay.0 as usize];
    o.kind_counters = 8;
    o.tapped = false;
    assert!(g.types_of(bay).creature && g.keywords(bay).has(Keywords::FLYING));
    combat(&mut g, &[(bay, 2)], first);
    assert_eq!((zone(&g, mine), controller(&g, mine)), (Zone::Battlefield, 0));
    assert_eq!((zone(&g, a1), zone(&g, only)), (Zone::Exile, Zone::Exile));
}

// ---- Nihiloor ----

#[test]
fn nihiloor_taps_for_each_opponent_and_takes_a_creature_no_stronger() {
    let mut g = multi(4);
    let angel = put(&mut g, 0, "Serra Angel");
    let thopter = put(&mut g, 0, "Ornithopter");
    let (bears, colossus) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Darksteel Colossus"),
    );
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let nihiloor = hand(&mut g, 0, "Nihiloor");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(nihiloor));
    until(&mut g, asked);
    act(&mut g, Action::Pick(angel)); // for seat 1
    assert!(!o(&g, angel).tapped, "all at the same time");
    assert!(!can(&g, Action::Pick(angel)), "only once");
    act(&mut g, Action::Pick(thopter)); // for seat 2, whose creature is stronger
    act(&mut g, Action::No); // for seat 3
    assert!(o(&g, angel).tapped && o(&g, thopter).tapped);
    // One trigger has a target: seat 1's Bears, not their Colossus and not seat 2's.
    assert_eq!(object_targets(&g), vec![bears]);
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, first);
    assert_eq!((controller(&g, bears), controller(&g, theirs)), (0, 2));
    assert_eq!(controller(&g, colossus), 1);
    // Attacking with it: its owner loses the life, whoever is attacked.
    g.objects[bears.0 as usize].since_turn = 0;
    let before = life(&g);
    attack(&mut g, &[(bears, 3)], first);
    assert_eq!(life(&g), vec![before[0] + 2, before[1] - 2, before[2], before[3]]);
    drive(&mut g, Step::Main2, first);
    zap(&mut g, "Murder", nihiloor, first);
    assert_eq!(controller(&g, bears), 1, "as long as you control Nihiloor");
}

// ---- Volcanic Offering ----

#[test]
fn volcanic_offering_opponents_you_name_choose_half_the_targets() {
    let mut g = multi(4);
    let lands: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Wasteland")).collect();
    let bodies: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Serra Angel")).collect();
    put(&mut g, 0, "Wasteland");
    let c = hand(&mut g, 0, "Volcanic Offering");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), lands, "not yours");
    act(&mut g, Action::Target(obj(lands[0])));
    assert_eq!(
        (g.decision.clone(), who(&g)),
        (Some(Decision::W4cGroupOpponent), 0)
    );
    assert_eq!(
        g.legal_actions(),
        (1..4).map(Action::ChoosePlayer).collect::<Vec<_>>()
    );
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    assert_eq!(
        object_targets(&g),
        lands,
        "any you don't control, yours too, and the same one"
    );
    act(&mut g, Action::Target(obj(lands[2])));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    act(&mut g, Action::Target(obj(bodies[1])));
    act(&mut g, Action::ChoosePlayer(3)); // another opponent for the creature
    assert_eq!(g.pending, Pending::ChooseTarget(3));
    act(&mut g, Action::Target(obj(bodies[0])));
    run(&mut g, first);
    let gone = |v: &[ObjId]| {
        v.iter()
            .map(|&x| zone(&g, x) == Zone::Graveyard)
            .collect::<Vec<_>>()
    };
    assert_eq!(gone(&lands), [true, false, true]);
    assert_eq!(gone(&bodies), [true, true, false]);
}

#[test]
fn volcanic_offering_with_one_opponent_asks_them_at_once() {
    let mut g = game2();
    let land = put(&mut g, 1, "Wasteland");
    let body = put(&mut g, 1, "Darksteel Colossus");
    let c = hand(&mut g, 0, "Volcanic Offering");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(land)));
    assert_eq!(g.pending, Pending::ChooseTarget(1));
    act(&mut g, Action::Target(obj(land)));
    act(&mut g, Action::Target(obj(body)));
    act(&mut g, Action::Target(obj(body)));
    run(&mut g, first);
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(o(&g, body).damage, 14, "7 and 7");
}

#[test]
fn volcanic_offering_the_named_opponent_leaves() {
    let mut g = multi(4);
    for q in 1..4 {
        put(&mut g, q, "Wasteland");
        put(&mut g, q, "Serra Angel");
    }
    let l1 = named(&g, 1, "Wasteland")[0];
    let c = hand(&mut g, 0, "Volcanic Offering");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(l1)));
    act(&mut g, Action::ChoosePlayer(2));
    g.concede(2);
    assert_eq!(
        (g.decision.clone(), who(&g)),
        (Some(Decision::W4cGroupOpponent), 0)
    );
    assert_eq!(
        g.legal_actions(),
        vec![Action::ChoosePlayer(1), Action::ChoosePlayer(3)]
    );
    run(&mut g, first);
    assert_eq!(zone(&g, l1), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn volcanic_offering_isnt_cast_if_the_last_target_leaves_with_its_player() {
    let mut g = multi(4);
    let l1 = put(&mut g, 1, "Wasteland");
    put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Volcanic Offering");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(l1)));
    act(&mut g, Action::ChoosePlayer(3));
    act(&mut g, Action::Target(obj(l1)));
    g.concede(2);
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(zone(&g, c), Zone::Hand);
    assert!(g.has_left(2) && g.items.is_empty());
    assert!(!can(&g, Action::Cast(c)));
}

#[test]
fn volcanic_offering_goes_with_its_caster_while_an_opponent_chooses() {
    let mut g = multi(4);
    let l1 = put(&mut g, 1, "Wasteland");
    put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Volcanic Offering");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(l1)));
    act(&mut g, Action::ChoosePlayer(3));
    g.concede(0);
    assert!(matches!(g.pending, Pending::Priority(1..=3)), "{:?}", g.pending);
    assert_eq!((zone(&g, l1), zone(&g, c)), (Zone::Battlefield, Zone::Left));
}

// ---- players and sources that leave ----

#[test]
fn nihiloor_gains_nothing_if_it_left_before_a_trigger_resolves() {
    for reflexive in [false, true] {
        let mut g = multi(4);
        let angel = put(&mut g, 0, "Serra Angel");
        let bears = put(&mut g, 1, "Grizzly Bears");
        untap_basics(&mut g);
        let nihiloor = hand(&mut g, 0, "Nihiloor");
        act(&mut g, Action::Cast(nihiloor));
        if reflexive {
            // "When you do" waits on the stack with its target.
            until(&mut g, asked);
            act(&mut g, Action::Pick(angel));
            until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            act(&mut g, Action::Target(obj(bears)));
        } else {
            until(&mut g, |g| {
                zone(g, nihiloor) == Zone::Battlefield && !g.items.is_empty()
            });
        }
        assert_eq!(g.pending, Pending::Priority(0));
        zap(&mut g, "Murder", nihiloor, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(angel)) {
                Action::Pick(angel)
            } else {
                l[0]
            }
        });
        assert_eq!(zone(&g, nihiloor), Zone::Graveyard);
        assert!(o(&g, angel).tapped, "tapped all the same");
        assert_eq!(controller(&g, bears), 1);
    }
}

#[test]
fn conundrum_sphinx_goes_on_without_a_player_who_leaves_while_naming() {
    let mut g = multi(4);
    let sphinx = put(&mut g, 0, "Conundrum Sphinx");
    let c0 = top(&mut g, 0, "Murder");
    let c2 = top(&mut g, 2, "Serra Angel");
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(sphinx, 2));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, asked);
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Pick(c0));
    assert_eq!(who(&g), 1);
    g.concede(1);
    assert_eq!(
        (who(&g), g.w4cgroup.names()),
        (2, vec![(0, Some("Murder".to_string()))])
    );
    act(&mut g, Action::Pick(c2));
    act(&mut g, Action::No);
    assert_eq!((zone(&g, c0), zone(&g, c2)), (Zone::Hand, Zone::Hand));
}

#[test]
fn zndrsplts_judgment_goes_on_without_players_who_leave() {
    let mut g = multi(4);
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Elves");
    }
    let mine = put(&mut g, 0, "Serra Angel");
    cast_until_asked(&mut g, "Zndrsplt's Judgment");
    let about = |g: &Game| match g.decision {
        Some(Decision::W4cGroupFriendOrFoe { player }) => player,
        _ => panic!("{:?}", g.decision),
    };
    act(&mut g, Action::Mode(0));
    assert_eq!(about(&g), 1);
    g.concede(1); // the one the caster was asked about
    assert_eq!((who(&g), about(&g)), (0, 2));
    act(&mut g, Action::Mode(1));
    act(&mut g, Action::Mode(1));
    assert_eq!(who(&g), 2);
    assert_eq!(tokens(&g, 0, "Serra Angel").len(), 1);
    g.concede(2); // a foe choosing
    assert_eq!(who(&g), 3);
    let elves = named(&g, 3, "Llanowar Elves")[0];
    act(&mut g, Action::Pick(elves));
    run(&mut g, first);
    assert_eq!((zone(&g, elves), zone(&g, mine)), (Zone::Hand, Zone::Battlefield));
}

#[test]
fn horus_heresy_iii_goes_on_without_a_player_who_leaves() {
    let mut g = multi(4);
    let x = put(&mut g, 1, "Grizzly Bears");
    let (y1, y2) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel"));
    let z = put(&mut g, 3, "Grizzly Bears");
    cast(&mut g, "The Horus Heresy", first);
    until(&mut g, |g| g.turn == 11 && asked(g));
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Pick(x));
    assert_eq!(who(&g), 1);
    g.concede(1); // and the creature seat 0 chose goes with its owner
    assert_eq!(who(&g), 2);
    assert!(g.w4cgroup.choices().is_empty() && !can(&g, Action::Pick(x)));
    act(&mut g, Action::Pick(z));
    act(&mut g, Action::Pick(y2));
    run(&mut g, first);
    assert_eq!((zone(&g, x), zone(&g, y1)), (Zone::Left, Zone::Battlefield));
    assert_eq!((zone(&g, y2), zone(&g, z)), (Zone::Graveyard, Zone::Graveyard));
}

// ---- Volcanic Offering, copied ----

/// What the engine does with a copy: every target is chosen anew, "an opponent's choice" by an
/// opponent the copy's controller names. No ruling says who chooses: Scryfall's three for Volcanic
/// Offering (2014-11-07) don't mention copies. "You choose the opponents for Volcanic Offering as you
/// cast the spell"; "the chosen opponent for each effect may choose the same target ... that you did";
/// "you may choose the same opponent for each of the effects, or ... different opponents".
#[test]
fn volcanic_offering_copied_by_another_player() {
    let mut g = multi(4);
    let lands: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Wasteland")).collect();
    let bodies: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Serra Angel")).collect();
    let c = hand(&mut g, 0, "Volcanic Offering");
    let twincast = hand(&mut g, 1, "Twincast");
    act(&mut g, Action::Cast(c));
    for v in [&lands, &bodies] {
        act(&mut g, Action::Target(obj(v[1])));
        act(&mut g, Action::ChoosePlayer(2));
        act(&mut g, Action::Target(obj(v[2])));
    }
    until(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Cast(twincast));
    if g.pending == Pending::ChooseTarget(1) {
        act(&mut g, Action::Target(obj(c)));
    }
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    for v in [&lands, &bodies] {
        assert_eq!(g.pending, Pending::ChooseTarget(1));
        assert_eq!(
            object_targets(&g),
            vec![v[0], v[2], v[3]],
            "none of the copy's controller's"
        );
        act(&mut g, Action::Target(obj(v[0])));
        assert_eq!(
            (g.decision.clone(), who(&g)),
            (Some(Decision::W4cGroupOpponent), 1)
        );
        act(&mut g, Action::ChoosePlayer(0));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        act(&mut g, Action::Target(obj(v[3])));
    }
    run(&mut g, first);
    for x in lands.into_iter().chain(bodies) {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
}

// ---- precon cards ----

#[test]
fn compulsive_research_one_land_or_two_cards() {
    for land_first in [true, false] {
        let mut g = multi(4);
        let island = hand(&mut g, 2, "Island");
        for _ in 0..3 {
            top(&mut g, 2, "Murder");
        }
        let c = hand(&mut g, 0, "Compulsive Research");
        cast_with(&mut g, c, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                return Action::Target(Target::Player(2));
            }
            assert_eq!(who(g), 2);
            assert_eq!(g.decision, Some(Decision::W4cGroupDiscard { may: false }));
            assert!(!can(g, Action::No));
            let l = g.legal_actions();
            let is_land = |a: &Action| *a == Action::Discard(island);
            *l.iter().find(|a| is_land(a) == land_first).unwrap()
        });
        assert_eq!(hands(&g)[2], if land_first { 3 } else { 2 });
        assert_eq!(zone(&g, island) == Zone::Graveyard, land_first);
    }
}

#[test]
fn cait_both_discard_together_and_the_greatest_mana_value_counts() {
    for wins in [true, false] {
        let mut g = multi(4);
        let cait = put(&mut g, 0, "Cait, Cage Brawler");
        let (mine, theirs) = if wins {
            ("Serra Angel", "Murder")
        } else {
            ("Murder", "Serra Angel")
        };
        let (a, b) = (hand(&mut g, 0, mine), hand(&mut g, 2, theirs));
        attack(&mut g, &[(cait, 2)], |g| match who(g) {
            0 => Action::Discard(a),
            2 => {
                assert_eq!(zone(g, a), Zone::Hand, "not discarded yet");
                assert!(g.w4cgroup.choices().is_empty());
                assert_eq!(g.w4cgroup.discarding(), vec![0]);
                Action::Discard(b)
            }
            q => panic!("seat {q} isn't attacked"),
        });
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
        assert_eq!(hands(&g), vec![1, 0, 1, 0]);
        assert_eq!(o(&g, cait).counters, if wins { 2 } else { 0 });
        assert!(g.keywords(cait).has(Keywords::INDESTRUCTIBLE));
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(cait).has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn day_of_the_moon_goads_every_creature_with_a_name_chosen_so_far() {
    let mut g = multi(4);
    let (b1, b2) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    let angel = put(&mut g, 3, "Serra Angel");
    hand(&mut g, 3, "Ornithopter");
    let name = |g: &Game, n: &str| {
        let l = g.legal_actions();
        l.into_iter()
            .find(|a| matches!(a, Action::Pick(x) if g.name_of(*x) == n))
    };
    cast_until_asked(&mut g, "Day of the Moon");
    assert!(matches!(
        g.decision,
        Some(Decision::W4cGroupName { creature: true, .. })
    ));
    assert!(
        name(&g, "Ornithopter").is_none(),
        "in seat 3's hand: not for seat 0 to know"
    );
    assert!(name(&g, "Plains").is_none() && can(&g, Action::No));
    let bears = name(&g, "Grizzly Bears").unwrap();
    act(&mut g, bears);
    run(&mut g, first);
    assert_eq!([b1, b2, angel].map(|x| g.is_goaded(x)), [true, true, false]);
    until(&mut g, |g| g.turn == 7 && asked(g));
    assert!(!g.is_goaded(b1), "until your next turn");
    let a = name(&g, "Serra Angel").unwrap();
    act(&mut g, a);
    run(&mut g, first);
    assert!([b1, b2, angel].iter().all(|&x| g.is_goaded(x)));
}

#[test]
fn gallifrey_stands_returns_doctors_and_wins_with_thirteen() {
    let mut g = multi(4);
    let doctor = graveyard(&mut g, 0, "The Sixth Doctor");
    let murder = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "The Fifth Doctor");
    cast(&mut g, "Gallifrey Stands", first);
    assert_eq!(
        (zone(&g, doctor), zone(&g, murder)),
        (Zone::Hand, Zone::Graveyard)
    );
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    for _ in 0..12 {
        put(&mut g, 0, "Changeling Outcast"); // every creature type
    }
    let mut h = g.clone();
    until(&mut g, |g| g.turn == 7 && asked(g));
    assert_eq!(g.legal_actions(), vec![Action::Pick(doctor), Action::No]);
    act(&mut g, Action::No);
    run(&mut g, first);
    assert!(!g.is_over(), "twelve");
    until(&mut h, |g| g.turn == 7 && asked(g));
    act(&mut h, Action::Pick(doctor));
    assert!(h.is_over());
    assert_eq!(h.result, Some(bolt_core::Outcome::Winner(0)));
}

#[test]
fn the_master_an_opponent_with_the_most_life_faces_the_choice() {
    for half in [0, 1] {
        let mut g = multi(4);
        put(&mut g, 0, "The Master, Gallifrey's End");
        let memnite = put(&mut g, 0, "Memnite");
        g.players[2].life = 50;
        g.players[3].life = 50;
        zap(&mut g, "Murder", memnite, |g| {
            match g.decision.as_ref().unwrap() {
                Decision::W4cGroupPlayer { from, .. } => {
                    assert_eq!((who(g), from), (0, &vec![2, 3]));
                    Action::ChoosePlayer(3)
                }
                Decision::W4cGroupVillain { life, .. } => {
                    assert_eq!((who(g), *life), (3, 4));
                    Action::Mode(half)
                }
                _ => yes_or_first(g),
            }
        });
        assert_eq!(zone(&g, memnite), Zone::Exile);
        assert_eq!(life(&g), vec![40, 40, 50, if half == 0 { 46 } else { 50 }]);
        assert_eq!(tokens(&g, 0, "Memnite").len(), half as usize);
    }
}

#[test]
fn this_is_how_it_ends_the_owner_faces_the_choice() {
    for half in [0, 1] {
        let mut g = multi(4);
        let stolen = put(&mut g, 2, "Serra Angel");
        g.objects[stolen.0 as usize].controller = 1;
        put(&mut g, 1, "Grizzly Bears");
        let here = put(&mut g, 2, "Grizzly Bears");
        let away = put(&mut g, 2, "Llanowar Elves");
        g.objects[away.0 as usize].controller = 3;
        zap(&mut g, "This Is How It Ends", stolen, |g| {
            assert_eq!(who(g), 2);
            assert_eq!(zone(g, stolen), Zone::Library);
            if matches!(g.decision, Some(Decision::W4cGroupVillain { .. })) {
                return Action::Mode(half);
            }
            assert_eq!(g.legal_actions(), vec![Action::Pick(here), Action::Pick(away)]);
            Action::Pick(away)
        });
        assert_eq!(life(&g)[2], if half == 0 { 35 } else { 40 });
        assert_eq!(zone(&g, away) == Zone::Library, half == 1);
        assert_eq!(zone(&g, here), Zone::Battlefield);
    }
}

/// The lands are counted among the targets that are still legal as the spell resolves (CR 608.2b: "If
/// part of the effect requires information about an illegal target, it fails to determine any such
/// information") and still there after the exiles. Scryfall's one
/// ruling (2024-09-20) gives the order: "the next opponent in turn order that controls a permanent
/// chosen with Disorienting Choice decides whether or not to exile that permanent. Then each other
/// opponent in turn order does the same. Then all appropriate permanents are exiled simultaneously."
#[test]
fn disorienting_choice_a_land_for_each_one_that_stays() {
    let mut g = multi(4);
    let (r1, r2) = (put(&mut g, 1, "Sol Ring"), put(&mut g, 2, "Sol Ring"));
    let land = top(&mut g, 0, "Wasteland");
    let c = hand(&mut g, 0, "Disorienting Choice");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = first(&g);
        act(&mut g, a);
    }
    until(&mut g, asked);
    assert_eq!(
        (who(&g), g.legal_actions()),
        (1, vec![Action::Pick(r1), Action::No])
    );
    act(&mut g, Action::Pick(r1));
    assert_eq!((who(&g), zone(&g, r1)), (2, Zone::Battlefield), "together");
    act(&mut g, Action::No);
    assert_eq!((zone(&g, r1), zone(&g, r2)), (Zone::Exile, Zone::Battlefield));
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Pick(land));
    run(&mut g, |g| panic!("one land for one permanent: {:?}", g.decision));
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert!(o(&g, land).tapped);
}

/// A permanent that changed hands is still there, but no legal target any more: no land for it.
#[test]
fn disorienting_choice_doesnt_count_a_target_that_isnt_legal_any_more() {
    let mut g = multi(4);
    let (r1, r2) = (put(&mut g, 1, "Sol Ring"), put(&mut g, 2, "Sol Ring"));
    let lands = [top(&mut g, 0, "Wasteland"), top(&mut g, 0, "Wasteland")];
    let c = hand(&mut g, 0, "Disorienting Choice");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = first(&g);
        act(&mut g, a);
    }
    g.objects[r1.0 as usize].controller = 0;
    until(&mut g, asked);
    // Seat 1 isn't asked, nor is seat 0.
    assert_eq!(
        (who(&g), g.legal_actions()),
        (2, vec![Action::Pick(r2), Action::No])
    );
    act(&mut g, Action::No);
    assert_eq!(who(&g), 0);
    act(&mut g, Action::Pick(lands[0]));
    run(&mut g, |g| panic!("one land, for seat 2's: {:?}", g.decision));
    assert_eq!(lands.map(|x| zone(&g, x)), [Zone::Battlefield, Zone::Library]);
    assert_eq!([r1, r2].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
}

#[test]
fn neyam_shai_murad_that_player_chooses_from_your_graveyard() {
    let mut g = multi(4);
    let neyam = put(&mut g, 0, "Neyam Shai Murad");
    let (angel, land) = (
        graveyard(&mut g, 0, "Serra Angel"),
        graveyard(&mut g, 0, "Wasteland"),
    );
    graveyard(&mut g, 0, "Murder");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    graveyard(&mut g, 2, "Murder");
    graveyard(&mut g, 3, "Grizzly Bears");
    let mut chose = 0;
    combat(&mut g, &[(neyam, 2)], |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(
                (who(g), object_targets(g)),
                (0, vec![bears]),
                "a permanent card of seat 2's"
            );
            return Action::Target(obj(bears));
        }
        if matches!(g.decision, Some(Decision::W4cGroupPick { .. })) {
            chose += 1;
            assert_eq!((who(g), zone(g, bears)), (2, Zone::Hand));
            assert_eq!(g.legal_actions(), vec![Action::Pick(angel), Action::Pick(land)]);
            return Action::Pick(land);
        }
        assert_eq!(who(g), 0);
        Action::Yes
    });
    assert_eq!(chose, 1);
    assert_eq!((zone(&g, land), controller(&g, land)), (Zone::Battlefield, 0));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn magus_of_the_balance_evens_out_lands_then_hands_then_creatures() {
    let mut g = game_with(4, 1);
    let magus = put(&mut g, 0, "Magus of the Balance");
    let b0 = put(&mut g, 0, "Grizzly Bears");
    let extra = put(&mut g, 1, "Wasteland");
    let (b1, e1) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    put(&mut g, 2, "Grizzly Bears");
    // Seat 3 controls one creature, owned by seat 2.
    let stolen = put(&mut g, 2, "Llanowar Elves");
    g.objects[stolen.0 as usize].controller = 3;
    let h0 = hand(&mut g, 0, "Murder");
    let h1 = [hand(&mut g, 1, "Murder"), hand(&mut g, 1, "Unsummon")];
    let h2 = [
        hand(&mut g, 2, "Murder"),
        hand(&mut g, 2, "Unsummon"),
        hand(&mut g, 2, "Twincast"),
    ];
    let h3 = hand(&mut g, 3, "Murder");
    act(&mut g, Action::Activate(magus, 0));
    until(&mut g, asked);
    // Lands: five is the fewest, so only seat 1 chooses, which five of six it keeps.
    for _ in 0..5 {
        assert_eq!(who(&g), 1);
        assert_eq!(zone(&g, extra), Zone::Battlefield);
        let l = g.legal_actions();
        assert!(!l.contains(&Action::No));
        act(&mut g, l[0]);
    }
    assert_eq!(zone(&g, extra), Zone::Graveyard);
    // Hands: down to one card. Seat 2 knows that seat 1 discards, not what.
    assert_eq!(
        (who(&g), g.decision.clone()),
        (1, Some(Decision::W4cGroupDiscard { may: false }))
    );
    act(&mut g, Action::Discard(h1[1]));
    assert_eq!((who(&g), zone(&g, h1[1])), (2, Zone::Hand));
    assert!(g.w4cgroup.choices().is_empty());
    assert_eq!(g.w4cgroup.discarding(), vec![1]);
    act(&mut g, Action::Discard(h2[0]));
    assert!(!can(&g, Action::Discard(h2[0])) && who(&g) == 2);
    act(&mut g, Action::Discard(h2[2]));
    let gone = [h1[1], h2[0], h2[2]];
    assert!(gone.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert!([h0, h1[0], h2[1], h3].iter().all(|&x| zone(&g, x) == Zone::Hand));
    // Creatures: the Magus was the cost, so one each.
    assert_eq!(
        (who(&g), g.legal_actions()),
        (1, vec![Action::Pick(b1), Action::Pick(e1)])
    );
    act(&mut g, Action::Pick(e1));
    run(&mut g, first);
    assert_eq!((zone(&g, b1), zone(&g, e1)), (Zone::Graveyard, Zone::Battlefield));
    assert_eq!(
        (zone(&g, b0), zone(&g, stolen)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn benevolent_offering_may_choose_a_different_opponent_the_second_time() {
    let mut g = multi(4);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    cast_until_asked(&mut g, "Benevolent Offering");
    assert_eq!(who(&g), 0);
    assert_eq!(
        g.legal_actions(),
        (1..4).map(Action::ChoosePlayer).collect::<Vec<_>>()
    );
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(
        (0..4).map(|q| tokens(&g, q, "Spirit").len()).collect::<Vec<_>>(),
        vec![3, 0, 3, 0]
    );
    assert_eq!((who(&g), life(&g)), (0, vec![40; 4]));
    act(&mut g, Action::ChoosePlayer(3));
    run(&mut g, first);
    assert_eq!(life(&g), vec![48, 40, 40, 44]);
}

#[test]
fn imposing_grandeur_each_player_may_draw_by_their_commander() {
    let mut g = multi(4);
    for q in 0..3 {
        hand(&mut g, q, "Murder");
        hand(&mut g, q, "Unsummon");
    }
    // Commanders in the command zone: mana value 3, 4, 3 and 4.
    cast_until_asked(&mut g, "Imposing Grandeur");
    for q in 0..4 {
        assert_eq!(who(&g), q);
        assert_eq!(
            hands(&g),
            vec![2, 2, 2, 0],
            "nothing happens until everyone has answered"
        );
        act(&mut g, if q == 2 { Action::No } else { Action::Yes });
    }
    run(&mut g, first);
    assert_eq!(hands(&g), vec![3, 4, 2, 4]);
    assert_eq!(g.players[1].graveyard.len(), 2);
}

#[test]
fn garna_returns_only_creature_cards_put_there_this_turn() {
    let mut g = multi(4);
    let old = graveyard(&mut g, 0, "Serra Angel");
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let elves = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, "Murder", mine, first);
    zap(&mut g, "Murder", theirs, first);
    let garna = cast(&mut g, "Garna, the Bloodflame", first);
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(
        (zone(&g, old), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(hands(&g)[0], 1, "not the Murders");
    assert!(g.keywords(elves).has(Keywords::HASTE) && !g.keywords(garna).has(Keywords::HASTE));
}

#[test]
fn neyam_shai_murad_that_player_stays_the_one_hit_after_it_left_combat() {
    let mut g = multi(4);
    let neyam = put(&mut g, 0, "Neyam Shai Murad");
    graveyard(&mut g, 0, "Serra Angel");
    let bears: Vec<ObjId> = (1..4).map(|q| graveyard(&mut g, q, "Grizzly Bears")).collect();
    attack(&mut g, &[(neyam, 2)], first);
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), vec![bears[1]]);
    act(&mut g, Action::Target(obj(bears[1])));
    assert_eq!(g.pending, Pending::Priority(0));
    let mut chose = false;
    zap(&mut g, "Murder", neyam, |g| {
        if !matches!(g.decision, Some(Decision::W4cGroupPick { .. })) {
            return yes_or_first(g);
        }
        chose = true;
        assert_eq!(who(g), 2);
        Action::Pick(neyam) // a permanent card in seat 0's graveyard by now
    });
    assert!(chose);
    assert_eq!(zone(&g, bears[1]), Zone::Hand);
    assert_eq!((zone(&g, neyam), controller(&g, neyam)), (Zone::Battlefield, 0));
}

#[test]
fn cait_defending_player_stays_the_one_attacked_after_she_left_combat() {
    let mut g = multi(4);
    let cait = put(&mut g, 0, "Cait, Cage Brawler");
    let (a, b) = (hand(&mut g, 0, "Serra Angel"), hand(&mut g, 2, "Murder"));
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(cait, 2));
    act(&mut g, Action::FinishAttacks);
    assert_eq!((g.pending, g.items.len()), (Pending::Priority(0), 1));
    // Indestructible on her controller's turn: back to hand in response.
    zap(&mut g, "Unsummon", cait, |g| match who(g) {
        0 => Action::Discard(a),
        2 => Action::Discard(b),
        q => panic!("seat {q} isn't attacked"),
    });
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(
        hands(&g),
        vec![2, 0, 1, 0],
        "Cait and the card drawn; the card drawn"
    );
    assert_eq!((zone(&g, cait), o(&g, cait).counters), (Zone::Hand, 0));
}

#[test]
fn ominous_cemetery_shuffles_a_creature_into_its_owners_library() {
    let mut g = multi(4);
    let cemetery = put(&mut g, 0, "Ominous Cemetery");
    let stolen = put(&mut g, 2, "Serra Angel");
    g.objects[stolen.0 as usize].controller = 1;
    let sizes = |g: &Game| (0..4).map(|q| g.players[q].library.len()).collect::<Vec<_>>();
    let before = sizes(&g);
    act(&mut g, Action::Activate(cemetery, 0));
    assert_eq!(object_targets(&g), vec![stolen]);
    act(&mut g, Action::Target(obj(stolen)));
    assert_eq!(zone(&g, cemetery), Zone::Exile, "a cost");
    assert_eq!(zone(&g, stolen), Zone::Battlefield);
    run(&mut g, |g| panic!("nobody chooses: {:?}", g.decision));
    assert_eq!(zone(&g, stolen), Zone::Library);
    assert!(g.players[2].library.contains(&stolen), "its owner's");
    assert_eq!(sizes(&g), vec![before[0], before[1], before[2] + 1, before[3]]);
}

#[test]
fn ominous_cemetery_does_nothing_to_a_creature_that_died_first() {
    let mut g = multi(4);
    let cemetery = put(&mut g, 0, "Ominous Cemetery");
    let bears = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(cemetery, 0));
    act(&mut g, Action::Target(obj(bears)));
    zap(&mut g, "Murder", bears, first);
    assert_eq!(
        (zone(&g, bears), zone(&g, cemetery)),
        (Zone::Graveyard, Zone::Exile)
    );
}

// ---- the search's guesses (`Game::determinize`) ----

/// Seat 0's library is just these cards, the last one on top.
fn library(g: &mut Game, names: &[&str]) -> Vec<ObjId> {
    for c in std::mem::take(&mut g.players[0].library) {
        g.objects[c.0 as usize].zone = Zone::Gone;
    }
    names.iter().map(|n| top(g, 0, n)).collect()
}

/// The name of seat 0's top card in 30 guesses, each checked by `check`.
fn guesses(g: &Game, check: impl Fn(Game)) -> std::collections::BTreeSet<String> {
    let mut tops = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let mut h = g.clone();
        h.determinize(0, seed);
        let c = *h.players[0].library.last().unwrap();
        tops.insert(h.def_of(c).name.clone());
        assert_eq!(h.legal_actions(), g.legal_actions());
        check(h);
    }
    tops
}

#[test]
fn conundrum_sphinx_the_search_doesnt_know_the_namers_top_card() {
    let mut g = multi(4);
    let sphinx = put(&mut g, 0, "Conundrum Sphinx");
    let names = ["Plains", "Unsummon", "Serra Angel", "Grizzly Bears", "Murder"];
    let murder = library(&mut g, &names)[4];
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(sphinx, 2));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, asked);
    assert_eq!(who(&g), 0);
    let tops = guesses(&g, |mut h| {
        let c = *h.players[0].library.last().unwrap();
        let right = h.def_of(c).name == "Murder";
        // The answer still means the name it was offered as, whatever that card is guessed to be.
        act(&mut h, Action::Pick(murder));
        assert_eq!(h.w4cgroup.names(), vec![(0, Some("Murder".to_string()))]);
        run(&mut h, no_or_first);
        assert_eq!(zone(&h, c), if right { Zone::Hand } else { Zone::Library });
    });
    assert!(tops.len() > 1, "always {tops:?}");
}

#[test]
fn day_of_the_moon_the_search_doesnt_know_the_namers_library() {
    let mut g = multi(4);
    let names = [
        "Murder",
        "Unsummon",
        "Serra Angel",
        "Grizzly Bears",
        "Llanowar Elves",
    ];
    let elves = library(&mut g, &names)[4];
    let (theirs, bears) = (put(&mut g, 1, "Llanowar Elves"), put(&mut g, 2, "Grizzly Bears"));
    cast_until_asked(&mut g, "Day of the Moon");
    assert!(can(&g, Action::Pick(elves)));
    let tops = guesses(&g, |mut h| {
        act(&mut h, Action::Pick(elves));
        run(&mut h, first);
        assert!(h.is_goaded(theirs) && !h.is_goaded(bears));
    });
    assert!(tops.len() > 1, "always {tops:?}");
}

// ---- the opponent who was to choose leaves (CR 800.4g) ----

/// Plays on, with yes to every "may", until the open question is one `want` accepts.
fn until_question(g: &mut Game, want: impl Fn(&Decision) -> bool) {
    let mut guard = 0;
    while !g.decision.as_ref().is_some_and(&want) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// Neyam has hit seat 2, whose Grizzly Bears went back to their hand: they choose from seat 0's
/// graveyard now.
fn neyam_hits_seat_2(g: &mut Game) -> ObjId {
    let neyam = put(g, 0, "Neyam Shai Murad");
    graveyard(g, 2, "Grizzly Bears");
    attack(g, &[(neyam, 2)], first);
    until_question(g, |d| matches!(d, Decision::W4cGroupPick { .. }));
    assert_eq!(who(g), 2);
    neyam
}

#[test]
fn neyam_shai_murad_another_opponent_chooses_for_one_who_left() {
    let mut g = multi(4);
    let (angel, land) = (
        graveyard(&mut g, 0, "Serra Angel"),
        graveyard(&mut g, 0, "Wasteland"),
    );
    neyam_hits_seat_2(&mut g);
    g.concede(2);
    let why = bolt_core::game::w4c_group::W4cGroupPlayerWhy::ChoosesInstead;
    assert_eq!(
        (who(&g), g.decision.clone()),
        (
            0,
            Some(Decision::W4cGroupPlayer {
                from: vec![1, 3],
                why
            })
        )
    );
    act(&mut g, Action::ChoosePlayer(3));
    assert_eq!(who(&g), 3);
    g.concede(3); // and that one too: only seat 1 is left to choose
    assert_eq!(
        (who(&g), g.legal_actions()),
        (1, vec![Action::Pick(angel), Action::Pick(land)])
    );
    act(&mut g, Action::Pick(land));
    assert_eq!((zone(&g, land), controller(&g, land)), (Zone::Battlefield, 0));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert!(!asked(&g));
}

#[test]
fn the_master_another_opponent_chooses_for_one_who_left() {
    for half in [0, 1] {
        let mut g = multi(4);
        put(&mut g, 0, "The Master, Gallifrey's End");
        let memnite = put(&mut g, 0, "Memnite");
        g.players[2].life = 50;
        untap_basics(&mut g);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(memnite)));
        until_question(&mut g, |d| matches!(d, Decision::W4cGroupVillain { .. }));
        assert_eq!(who(&g), 2);
        g.concede(2);
        assert_eq!(who(&g), 0);
        act(&mut g, Action::ChoosePlayer(1));
        assert_eq!((who(&g), g.legal_actions().len()), (1, 2));
        act(&mut g, Action::Mode(half));
        run(&mut g, first);
        // "They lose 4 life" is about the player who left, not the one who chose.
        assert_eq!([0, 1, 3].map(|q| g.players[q].life), [40; 3]);
        assert_eq!(tokens(&g, 0, "Memnite").len(), half as usize);
    }
}

#[test]
fn this_is_how_it_ends_asks_nobody_else_once_the_owner_left() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "This Is How It Ends");
    untap_basics(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(angel)));
    until_question(&mut g, |d| matches!(d, Decision::W4cGroupVillain { .. }));
    assert_eq!(who(&g), 2);
    g.concede(2);
    assert!(!asked(&g) && g.items.is_empty());
    assert_eq!([0, 1, 3].map(|q| g.players[q].life), [40; 3]);
    assert_eq!(
        (zone(&g, bears), zone(&g, c)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

// ---- Neyam and an Aura card (CR 303.4f, 303.4g) ----

#[test]
fn neyam_shai_murad_you_choose_what_an_aura_enchants() {
    let mut g = multi(4);
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    graveyard(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let neyam = neyam_hits_seat_2(&mut g);
    act(&mut g, Action::Pick(pacifism));
    assert_eq!((who(&g), zone(&g, pacifism)), (0, Zone::Graveyard));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(neyam)) && l.contains(&Action::Pick(bears)));
    act(&mut g, Action::Pick(bears));
    assert_eq!(
        (zone(&g, pacifism), controller(&g, pacifism)),
        (Zone::Battlefield, 0)
    );
    assert_eq!(o(&g, pacifism).attached_to.map(|e| e.0), Some(bears));
    assert!(!asked(&g));
}

#[test]
fn neyam_shai_murad_an_aura_with_nothing_to_enchant_stays_in_the_graveyard() {
    let mut g = multi(4);
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    graveyard(&mut g, 2, "Grizzly Bears");
    let neyam = put(&mut g, 0, "Neyam Shai Murad");
    attack(&mut g, &[(neyam, 2)], first);
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let a = first(&g);
    act(&mut g, a);
    // Neyam, the only creature, dies in response.
    zap(&mut g, "Murder", neyam, |g| {
        if !matches!(g.decision, Some(Decision::W4cGroupPick { .. })) {
            assert!(!matches!(
                g.decision,
                Some(Decision::GraveyardAuraEntersAttachedTo { .. })
            ));
            return yes_or_first(g);
        }
        Action::Pick(pacifism)
    });
    assert_eq!(
        (zone(&g, pacifism), zone(&g, neyam)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn neyam_shai_murad_the_last_thing_an_aura_could_enchant_leaves() {
    let mut g = multi(4);
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    graveyard(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    let neyam = put(&mut g, 0, "Neyam Shai Murad");
    attack(&mut g, &[(neyam, 2)], first);
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let a = first(&g);
    act(&mut g, a);
    untap_basics(&mut g);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(neyam)));
    until_question(&mut g, |d| matches!(d, Decision::W4cGroupPick { .. }));
    act(&mut g, Action::Pick(pacifism));
    assert!(asked(&g) && who(&g) == 0);
    g.concede(3); // with the only creature
    assert!(!asked(&g) && !g.is_over());
    assert_eq!(zone(&g, pacifism), Zone::Graveyard);
}

// ---- more of the rules ----

#[test]
fn grave_sifter_only_creatures_and_kindreds_have_creature_types() {
    let mut g = multi(4);
    let jace = graveyard(&mut g, 1, "Jace Beleren");
    let reach = graveyard(&mut g, 1, "Kodama's Reach");
    let lesson = graveyard(&mut g, 1, "Environmental Sciences");
    let faerie = graveyard(&mut g, 2, "Bitterblossom");
    cast_until_asked(&mut g, "Grave Sifter");
    // Seat 1 has no creature type to choose: seat 2 is asked first.
    assert_eq!(who(&g), 2);
    let Some(Decision::W4cGroupType { options }) = g.decision.clone() else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(options, ["Faerie"]);
    act(&mut g, Action::Mode(0));
    act(&mut g, Action::Pick(faerie));
    run(&mut g, first);
    assert_eq!(zone(&g, faerie), Zone::Hand);
    assert!([jace, reach, lesson]
        .iter()
        .all(|&x| zone(&g, x) == Zone::Graveyard));
}

#[test]
fn horus_heresy_iii_what_is_indestructible_stays_though_its_reason_is_destroyed() {
    let mut g = multi(4);
    let sephara = put(&mut g, 1, "Sephara, Sky's Blade");
    let angel = put(&mut g, 1, "Serra Angel");
    assert!(g.keywords(angel).has(Keywords::INDESTRUCTIBLE));
    cast(&mut g, "The Horus Heresy", no_or_first);
    until(&mut g, |g| g.turn == 11 && asked(g));
    for x in [sephara, angel, sephara, angel] {
        act(&mut g, Action::Pick(x));
    }
    run(&mut g, first);
    assert_eq!(
        (zone(&g, sephara), zone(&g, angel)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn cait_a_forced_discard_is_known_to_the_next_player() {
    let mut g = multi(4);
    let cait = put(&mut g, 0, "Cait, Cage Brawler");
    let b = hand(&mut g, 2, "Murder");
    let mut seen = false;
    attack(&mut g, &[(cait, 2)], |g| {
        // Seat 0 has only the card it drew: no question.
        assert_eq!((who(g), g.w4cgroup.discarding()), (2, vec![0]));
        assert!(g.w4cgroup.choices().is_empty());
        seen = true;
        Action::Discard(b)
    });
    assert!(seen);
    assert_eq!((hands(&g), zone(&g, b)), (vec![0, 0, 1, 0], Zone::Graveyard));
}

// ---- two seats ----

#[test]
fn two_seats_nihiloor_takes_from_the_one_opponent() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let colossus = put(&mut g, 1, "Darksteel Colossus");
    let nihiloor = cast_until_asked(&mut g, "Nihiloor");
    act(&mut g, Action::Pick(angel));
    assert_eq!((who(&g), object_targets(&g)), (0, vec![bears]));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, first);
    assert_eq!((controller(&g, bears), controller(&g, colossus)), (0, 1));
    g.objects[bears.0 as usize].since_turn = 0;
    attack(&mut g, &[(bears, 1)], first);
    assert_eq!(life(&g), vec![42, 38]);
    drive(&mut g, Step::Main2, first);
    zap(&mut g, "Murder", nihiloor, first);
    assert_eq!(controller(&g, bears), 1);
}

#[test]
fn two_seats_cait_and_the_defending_player_discard() {
    let mut g = game2();
    let cait = put(&mut g, 0, "Cait, Cage Brawler");
    let (a, b) = (hand(&mut g, 0, "Serra Angel"), hand(&mut g, 1, "Murder"));
    let mut order = vec![];
    attack(&mut g, &[(cait, 1)], |g| {
        order.push(who(g));
        Action::Discard(if who(g) == 0 { a } else { b })
    });
    assert_eq!(order, vec![0, 1]);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!((hands(&g), o(&g, cait).counters), (vec![1, 1], 2));
}

#[test]
fn two_seats_neyam_the_player_hit_chooses() {
    let mut g = game2();
    let neyam = put(&mut g, 0, "Neyam Shai Murad");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Wasteland");
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let mut chose = false;
    combat(&mut g, &[(neyam, 1)], |g| {
        if !matches!(g.decision, Some(Decision::W4cGroupPick { .. })) {
            return yes_or_first(g);
        }
        assert_eq!(who(g), 1);
        chose = true;
        Action::Pick(angel)
    });
    assert!(chose);
    assert_eq!(
        (zone(&g, bears), zone(&g, angel)),
        (Zone::Hand, Zone::Battlefield)
    );
    assert_eq!(controller(&g, angel), 0);
}

#[test]
fn two_seats_the_master_the_one_opponent_faces_the_choice() {
    for half in [0, 1] {
        let mut g = game2();
        put(&mut g, 0, "The Master, Gallifrey's End");
        let memnite = put(&mut g, 0, "Memnite");
        zap(&mut g, "Murder", memnite, |g| {
            assert!(!matches!(g.decision, Some(Decision::W4cGroupPlayer { .. })));
            if matches!(g.decision, Some(Decision::W4cGroupVillain { .. })) {
                assert_eq!(who(g), 1);
                return Action::Mode(half);
            }
            yes_or_first(g)
        });
        assert_eq!(life(&g), vec![40, if half == 0 { 36 } else { 40 }]);
        assert_eq!(tokens(&g, 0, "Memnite").len(), half as usize);
    }
}

// ---- players who leave: the count stays, and an effect finishes without its controller ----

#[test]
fn magus_of_the_balance_keeps_the_number_when_the_player_with_the_fewest_leaves() {
    let mut g = game_with(4, 1);
    let magus = put(&mut g, 0, "Magus of the Balance");
    // Five lands for seat 3, six for the others.
    let extra = [0, 1, 2].map(|q| put(&mut g, q, "Wasteland"));
    let lands = |g: &Game, q: usize| g.permanents(q).filter(|&x| g.def_of(x).types.land).count();
    act(&mut g, Action::Activate(magus, 0));
    until(&mut g, asked);
    assert_eq!(who(&g), 0);
    g.concede(3);
    // Still five, though the fewest is six now.
    for _ in 0..5 {
        assert_eq!(who(&g), 0);
        let a = first(&g);
        act(&mut g, a);
    }
    // Seat 1 leaves in the middle of its choice: it sacrifices nothing.
    assert_eq!(who(&g), 1);
    let a = first(&g);
    act(&mut g, a);
    assert_eq!(who(&g), 1);
    g.concede(1);
    for _ in 0..5 {
        assert_eq!(who(&g), 2);
        assert_eq!((lands(&g, 0), lands(&g, 2)), (6, 6), "together");
        let a = first(&g);
        act(&mut g, a);
    }
    run(&mut g, |g| panic!("no more to choose: {:?}", g.decision));
    assert_eq!((lands(&g, 0), lands(&g, 2)), (5, 5));
    assert_eq!(
        extra.map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Left, Zone::Graveyard]
    );
}

#[test]
fn oath_of_lieges_the_search_goes_on_when_its_controller_leaves() {
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Lieges");
    put(&mut g, 3, "Island");
    let land = top(&mut g, 2, "Island");
    until(&mut g, |g| {
        g.turn == 5 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    act(&mut g, Action::Target(Target::Player(3)));
    until(&mut g, asked);
    act(&mut g, Action::Yes);
    assert_eq!((who(&g), can(&g, Action::Pick(land))), (2, true));
    g.concede(0);
    assert_eq!((who(&g), can(&g, Action::Pick(land))), (2, true));
    act(&mut g, Action::Pick(land));
    assert_eq!((zone(&g, land), controller(&g, land)), (Zone::Battlefield, 2));
    assert_eq!(g.pending, Pending::Priority(2));
    until(&mut g, |g| g.turn == 6);
}

#[test]
fn oath_of_lieges_may_still_be_answered_when_its_controller_leaves() {
    let mut g = multi(4);
    put(&mut g, 0, "Oath of Lieges");
    put(&mut g, 3, "Island");
    let land = top(&mut g, 2, "Island");
    until(&mut g, |g| {
        g.turn == 5 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    act(&mut g, Action::Target(Target::Player(3)));
    until(&mut g, asked);
    g.concede(0);
    assert!(matches!(g.decision, Some(Decision::W4cGroupMay { .. })) && who(&g) == 2);
    act(&mut g, Action::Yes);
    act(&mut g, Action::Pick(land));
    assert_eq!((zone(&g, land), controller(&g, land)), (Zone::Battlefield, 2));
}

#[test]
fn cait_the_defending_player_still_draws_and_discards_once_her_controller_left() {
    let mut g = multi(4);
    let cait = put(&mut g, 0, "Cait, Cage Brawler");
    let murder = hand(&mut g, 2, "Murder");
    let loam = graveyard(&mut g, 2, "Life from the Loam");
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(cait, 2));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, asked);
    assert!(matches!(g.decision, Some(Decision::Dredge { .. })));
    g.concede(0);
    // Dredge or draw is still seat 2's choice, and then the discard.
    assert!(matches!(g.decision, Some(Decision::Dredge { .. })) && who(&g) == 2);
    act(&mut g, Action::No);
    assert_eq!((who(&g), hands(&g)[2]), (2, 2));
    act(&mut g, Action::Discard(murder));
    assert_eq!(
        (zone(&g, murder), zone(&g, loam)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(hands(&g)[2], 1);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.pending);
    until(&mut g, |g| g.turn == 4);
}

#[test]
fn cait_the_defending_player_still_discards_if_her_controller_leaves_after_choosing() {
    let mut g = multi(4);
    let cait = put(&mut g, 0, "Cait, Cage Brawler");
    let (a, b) = (hand(&mut g, 0, "Serra Angel"), hand(&mut g, 2, "Murder"));
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(cait, 2));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, asked);
    act(&mut g, Action::Discard(a));
    assert_eq!(who(&g), 2);
    g.concede(0);
    assert_eq!((who(&g), g.w4cgroup.discarding()), (2, vec![]));
    act(&mut g, Action::Discard(b));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Left, Zone::Graveyard));
    assert_eq!(hands(&g)[2], 1);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.pending);
}

#[test]
fn zndrsplts_judgment_whoever_was_chosen_for_still_acts_when_its_caster_leaves() {
    let mut g = multi(4);
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
    }
    cast_until_asked(&mut g, "Zndrsplt's Judgment");
    act(&mut g, Action::Mode(0)); // seat 0 itself
    act(&mut g, Action::Mode(0)); // seat 1: a friend
    act(&mut g, Action::Mode(1)); // seat 2: a foe
    assert_eq!(g.decision, Some(Decision::W4cGroupFriendOrFoe { player: 3 }));
    g.concede(0);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
    let bears = [1, 2, 3].map(|q| named(&g, q, "Grizzly Bears").len());
    assert_eq!((bears, hands(&g)[2]), ([2, 0, 1], 1), "seat 3 is neither");
}

#[test]
fn the_master_the_choice_is_still_faced_once_his_controller_left() {
    // Either half, or whoever faces it leaves as well.
    for half in [Some(0), Some(1), None] {
        let mut g = multi(4);
        put(&mut g, 0, "The Master, Gallifrey's End");
        let memnite = put(&mut g, 0, "Memnite");
        g.players[2].life = 50;
        untap_basics(&mut g);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(memnite)));
        until_question(&mut g, |d| matches!(d, Decision::W4cGroupVillain { .. }));
        g.concede(0);
        assert_eq!(who(&g), 2);
        match half {
            Some(m) => {
                act(&mut g, Action::Mode(m));
                assert_eq!(g.players[2].life, if m == 0 { 46 } else { 50 });
            }
            None => g.concede(2),
        }
        assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
        assert!((0..4).all(|q| tokens(&g, q, "Memnite").is_empty()));
    }
}

#[test]
fn neyam_shai_murad_nothing_is_left_to_choose_once_your_graveyard_is_gone() {
    let mut g = multi(4);
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Wasteland");
    neyam_hits_seat_2(&mut g);
    g.concede(0);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
    assert_eq!(hands(&g)[2], 1, "their own card stays returned");
    until(&mut g, |g| g.turn == 4);
}

#[test]
fn questions_only_for_the_controller_go_with_them() {
    // Benevolent Offering: no opponent was chosen.
    let mut g = multi(4);
    cast_until_asked(&mut g, "Benevolent Offering");
    g.concede(0);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
    assert!((1..4).all(|q| tokens(&g, q, "Spirit").is_empty()));
    assert_eq!(life(&g)[1..], [40; 3]);
    // Day of the Moon: no name.
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_until_asked(&mut g, "Day of the Moon");
    g.concede(0);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
    assert!(!g.is_goaded(bears));
    // Nihiloor: a borrowed creature was chosen, but isn't tapped.
    let mut g = multi(4);
    let stolen = put(&mut g, 3, "Serra Angel");
    g.objects[stolen.0 as usize].controller = 0;
    put(&mut g, 1, "Grizzly Bears");
    cast_until_asked(&mut g, "Nihiloor");
    act(&mut g, Action::Pick(stolen));
    assert!(asked(&g));
    g.concede(0);
    assert!(!asked(&g) && who(&g) != 0, "{:?}", g.decision);
    assert_eq!((controller(&g, stolen), o(&g, stolen).tapped), (3, false));
}
