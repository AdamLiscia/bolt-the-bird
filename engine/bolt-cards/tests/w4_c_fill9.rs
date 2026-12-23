//! Cards push 4, core lane fill9. Scripts in src/scripts/w4_c_fill9.rs. Helpers copied from
//! tests/w4_c_counters3.rs.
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
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use bolt_core::{W3cHKinds, W4cFill9Ask as Ask, W4C_COUNTERS2_BRIBERY, W4C_FILL9_DEFENSE};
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

fn kinds(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

fn set_kinds(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].kind_counters = n;
}

/// (seats, the opponent the test is about).
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 2)];

const PLUS: u8 = 0;
const OWN: u8 = 9;
const SHIELD: u8 = 12;
/// What defense counters and the first kind another card names are offered as: numbers from 100 up are
/// the engine's own.
const OFFERED_DEFENSE: u8 = 95;
const OFFERED_NAMED: u8 = 96;

fn code(k: Keywords) -> u8 {
    W3cHKinds::Keyword(k).code().unwrap()
}

/// How many counters of kind `k` are on `id`.
fn count(g: &Game, id: ObjId, k: u8) -> i32 {
    let all = g.w3ch_counters(id);
    all.iter().filter(|e| e.0 == k).map(|e| e.1).sum()
}

fn shield(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].shield_counters = 1;
}

/// The question of this lane asked now, with the permanent it's about.
fn asked(g: &Game) -> Option<(Ask, ObjId)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            source,
            why: LpPbWhy::W4cFill9(ask),
            ..
        }) => Some((ask, source)),
        _ => None,
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| if let Action::Pick(x) = a { Some(x) } else { None })
        .collect()
}

/// The active player's declare attackers step.
fn to_attackers(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
}

fn may_attack(g: &Game, c: ObjId) -> bool {
    let l = g.legal_actions();
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) => x == c,
        _ => false,
    })
}

#[test]
fn every_lane_w4_c_fill9_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FILL9_SCRIPTED {
        supported(name);
    }
}

/// A game without this lane's cards never turns its hooks on, and plays the same cards as before.
#[test]
fn other_cards_play_as_before() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let memnite = cast(&mut g, "Memnite", first);
        zap(&mut g, "Shock", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(g.obj(memnite).counters, 0);
        assert!(!g.w4cf9.on && !g.w4cc2.on);
    }
}

// ---- Gwafa Hazid, Profiteer ----

/// Seat 0 with Gwafa has bribed a bear of `q`'s; another bear of `q`'s is free.
fn bribed(n: usize, q: usize) -> (Game, ObjId, ObjId, ObjId) {
    let mut g = multi(n);
    let gwafa = put(&mut g, 0, "Gwafa Hazid, Profiteer");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bear = put(&mut g, q, "Grizzly Bears");
    let free = put(&mut g, q, "Grizzly Bears");
    act(&mut g, Action::Activate(gwafa, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && offered.contains(&free));
    assert!(!offered.contains(&mine) && !offered.contains(&gwafa));
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    (g, gwafa, bear, free)
}

#[test]
fn gwafa_bribes_and_the_creatures_controller_draws() {
    for (n, q) in TABLES {
        let (g, gwafa, bear, free) = bribed(n, q);
        assert_eq!(count(&g, bear, W4C_COUNTERS2_BRIBERY), 1);
        assert_eq!(count(&g, free, W4C_COUNTERS2_BRIBERY), 0);
        let mut want = vec![0; n];
        want[q] = 1;
        assert_eq!(hands(&g), want);
        assert!(g.obj(gwafa).tapped);
    }
}

/// "Its controller draws a card": not its owner.
#[test]
fn the_controller_of_a_borrowed_creature_draws() {
    // (seats, owner, controller)
    for (n, owner, q) in [(2, 0, 1), (4, 3, 2), (4, 0, 2)] {
        let mut g = multi(n);
        let gwafa = put(&mut g, 0, "Gwafa Hazid, Profiteer");
        let bear = put(&mut g, owner, "Grizzly Bears");
        g.objects[bear.0 as usize].controller = q;
        act(&mut g, Action::Activate(gwafa, 0));
        act(&mut g, Action::Target(obj(bear)));
        settle(&mut g);
        assert_eq!(count(&g, bear, W4C_COUNTERS2_BRIBERY), 1);
        let mut want = vec![0; n];
        want[q] = 1;
        assert_eq!(hands(&g), want);
    }
}

#[test]
fn a_bribed_creature_cant_attack_while_gwafa_is_there() {
    for (n, q) in TABLES {
        for gone in [false, true] {
            let (mut g, gwafa, bear, free) = bribed(n, q);
            if gone {
                zap(&mut g, "Murder", gwafa, first);
            }
            turn_of(&mut g, 3 + q as u32, q);
            to_attackers(&mut g);
            assert!(may_attack(&g, free));
            assert_eq!(may_attack(&g, bear), gone);
            assert_eq!(count(&g, bear, W4C_COUNTERS2_BRIBERY), 1);
        }
    }
}

#[test]
fn a_bribed_creature_cant_block() {
    for (n, q) in TABLES {
        let (mut g, _, bear, free) = bribed(n, q);
        let mine = put(&mut g, 0, "Runeclaw Bear");
        attack(&mut g, &[(mine, q)], first);
        let mut guard = 0;
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.step);
            act(&mut g, Action::PassPriority);
        }
        assert!(can(
            &g,
            Action::Block {
                blocker: free,
                attacker: mine
            }
        ));
        assert!(!can(
            &g,
            Action::Block {
                blocker: bear,
                attacker: mine
            }
        ));
    }
}

// ---- Aven Courier ----

/// Seat 0's Courier attacks `q`, targeting `target`; the counter comes from `from` (its kind `k`, if
/// it has several). How many questions were asked.
fn courier(g: &mut Game, q: usize, target: ObjId, from: Option<ObjId>, k: u8) -> usize {
    let bird = named(g, 0, "Aven Courier")[0];
    let mut asks = 0;
    attack(g, &[(bird, q)], |g| match asked(g) {
        Some((Ask::CounterOn, src)) => {
            asks += 1;
            assert_eq!(src, bird);
            Action::Pick(from.expect("no choice expected"))
        }
        Some((Ask::KindOf, src)) => {
            asks += 1;
            assert_eq!(Some(src), from);
            Action::Mode(k)
        }
        Some(a) => panic!("{a:?}"),
        None => Action::Target(obj(target)),
    });
    asks
}

/// A Courier, a bear with two +1/+1 counters, a Bridge with a charge counter and a bare Memnite of seat
/// 0's, and a creature of `q`'s with a stun counter.
fn courier_table(n: usize, q: usize) -> (Game, ObjId, ObjId, ObjId, ObjId) {
    let mut g = multi(n);
    put(&mut g, 0, "Aven Courier");
    let bear = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, bear, 2);
    let bridge = put(&mut g, 0, "Tendo Ice Bridge");
    set_kinds(&mut g, bridge, 1);
    let memnite = put(&mut g, 0, "Memnite");
    let theirs = put(&mut g, q, "Grizzly Bears");
    g.objects[theirs.0 as usize].stun = 1;
    (g, bear, bridge, memnite, theirs)
}

#[test]
fn courier_copies_one_counter_of_the_kind_chosen() {
    for (n, q) in TABLES {
        let (mut g, bear, bridge, memnite, _) = courier_table(n, q);
        assert_eq!(courier(&mut g, q, memnite, Some(bear), PLUS), 1);
        assert_eq!(g.w3ch_counters(memnite), vec![(PLUS, 1)]);
        assert_eq!((g.obj(bear).counters, kinds(&g, bridge)), (2, 1));

        let (mut g, _, bridge, memnite, _) = courier_table(n, q);
        assert_eq!(courier(&mut g, q, memnite, Some(bridge), OWN), 1);
        assert_eq!(g.w3ch_counters(memnite), vec![(OWN, 1)]);
        assert_eq!(kinds(&g, bridge), 1);
    }
}

#[test]
fn courier_offers_only_your_permanents() {
    for (n, q) in TABLES {
        let (mut g, bear, bridge, memnite, theirs) = courier_table(n, q);
        let bird = named(&g, 0, "Aven Courier")[0];
        let mut seen = false;
        attack(&mut g, &[(bird, q)], |g| {
            if asked(g).is_some() {
                seen = true;
                assert_eq!(picks(g), vec![bear, bridge]);
                return Action::Pick(bear);
            }
            assert!(!object_targets(g).contains(&theirs));
            assert!(object_targets(g).contains(&bridge));
            Action::Target(obj(memnite))
        });
        assert!(seen);
    }
}

#[test]
fn courier_puts_nothing_where_the_kind_already_is() {
    for (n, q) in TABLES {
        let (mut g, bear, _, _, _) = courier_table(n, q);
        courier(&mut g, q, bear, Some(bear), PLUS);
        assert_eq!(g.w3ch_counters(bear), vec![(PLUS, 2)]);
    }
}

#[test]
fn courier_names_the_kind_when_a_permanent_has_several() {
    for (n, q) in TABLES {
        let (mut g, bear, _, memnite, _) = courier_table(n, q);
        shield(&mut g, bear);
        assert_eq!(courier(&mut g, q, memnite, Some(bear), SHIELD), 2);
        assert_eq!(g.w3ch_counters(memnite), vec![(SHIELD, 1)]);
    }
}

#[test]
fn courier_asks_nothing_with_one_kind_and_does_nothing_with_none() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Aven Courier");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let memnite = put(&mut g, 0, "Memnite");
        assert_eq!(courier(&mut g, q, memnite, None, 0), 0);
        assert!(g.w3ch_counters(memnite).is_empty());

        let mut g2 = multi(n);
        put(&mut g2, 0, "Aven Courier");
        let bear2 = put(&mut g2, 0, "Grizzly Bears");
        let memnite2 = put(&mut g2, 0, "Memnite");
        plus(&mut g2, bear2, 1);
        assert_eq!(courier(&mut g2, q, memnite2, None, 0), 0);
        assert_eq!(g2.w3ch_counters(memnite2), vec![(PLUS, 1)]);
        assert!(g.w3ch_counters(bear).is_empty());
    }
}

/// A charge counter isn't a storage counter, though both are the kind their card's own text names.
#[test]
fn courier_keeps_two_named_kinds_apart() {
    for (n, q) in TABLES {
        let (mut g, _, bridge, _, _) = courier_table(n, q);
        let ring = put(&mut g, 0, "Mage-Ring Network");
        set_kinds(&mut g, ring, 1);
        courier(&mut g, q, ring, Some(bridge), OWN);
        assert_eq!(kinds(&g, ring), 1, "still one storage counter");
        let all = g.w3ch_counters(ring);
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[1].1, 1);

        // The one it got is a charge counter: a card that has one already gets no second.
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(all[1].0 >= 100, "the engine's own number");
        assert_eq!(courier(&mut g, q, bridge, Some(ring), OFFERED_NAMED), 2);
        assert_eq!((kinds(&g, bridge), g.w3ch_counters(bridge).len()), (1, 1));
    }
}

#[test]
fn courier_can_choose_a_battles_defense_counter() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Aven Courier");
        let memnite = put(&mut g, 0, "Memnite");
        let siege = put(&mut g, 0, "Invasion of Theros // Ephara, Ever-Sheltering");
        g.objects[siege.0 as usize].defense = 4;
        assert_eq!(courier(&mut g, q, memnite, None, 0), 0);
        assert_eq!(g.w3ch_counters(memnite), vec![(W4C_FILL9_DEFENSE, 1)]);
        assert_eq!(g.obj(siege).defense, 4);
    }
}

/// Every number offered stays below 100, and each means its own kind.
#[test]
fn courier_offers_kinds_by_numbers_below_a_hundred() {
    for (n, q) in TABLES {
        for (pick, want) in [(SHIELD, SHIELD), (OFFERED_DEFENSE, W4C_FILL9_DEFENSE)] {
            let mut g = multi(n);
            let bird = put(&mut g, 0, "Aven Courier");
            let memnite = put(&mut g, 0, "Memnite");
            let siege = put(&mut g, 0, "Invasion of Theros // Ephara, Ever-Sheltering");
            g.objects[siege.0 as usize].defense = 4;
            shield(&mut g, siege);
            let mut kinds = Vec::new();
            attack(&mut g, &[(bird, q)], |g| match asked(g) {
                Some((ask, src)) => {
                    assert_eq!((ask, src), (Ask::KindOf, siege));
                    kinds = g.legal_actions();
                    Action::Mode(pick)
                }
                None => Action::Target(obj(memnite)),
            });
            assert_eq!(kinds, [SHIELD, OFFERED_DEFENSE].map(Action::Mode));
            assert_eq!(g.w3ch_counters(memnite), vec![(want, 1)]);
        }
    }
}

/// Seat 0 is asked about a creature it borrowed, and the owner concedes: it's gone (CR 800.4a), and the
/// game goes on.
#[test]
fn the_owner_of_the_creature_asked_about_concedes() {
    for wait_for in [Ask::CounterOn, Ask::KindOf] {
        let mut g = multi(4);
        let bird = put(&mut g, 0, "Aven Courier");
        let memnite = put(&mut g, 0, "Memnite");
        let bear = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, bear, 1);
        let lent = put(&mut g, 2, "Runeclaw Bear");
        g.objects[lent.0 as usize].controller = 0;
        plus(&mut g, lent, 1);
        shield(&mut g, lent);
        to_attackers(&mut g);
        act(&mut g, Action::AttackPlayer(bird, 1));
        act(&mut g, Action::FinishAttacks);
        let mut guard = 0;
        while asked(&g).map(|a| a.0) != Some(wait_for) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::ChooseTarget(_) => Action::Target(obj(memnite)),
                Pending::Decide(_) => {
                    assert_eq!(picks(&g), vec![bear, lent]);
                    Action::Pick(lent)
                }
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        g.concede(2);
        assert_ne!(g.obj(lent).zone, Zone::Battlefield);
        let (want, got) = if wait_for == Ask::CounterOn {
            (Action::Pick(bear), vec![(PLUS, 1)])
        } else {
            (Action::No, vec![])
        };
        assert_eq!(g.legal_actions(), vec![want]);
        run(&mut g, first);
        assert_eq!(g.w3ch_counters(memnite), got);
        turn_of(&mut g, 4, 1); // the game goes on
    }
}

// ---- Bribe Taker ----

#[test]
fn bribe_taker_answers_once_for_each_kind_among_your_permanents() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, bear, 2);
        let ox = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, ox, 1);
        shield(&mut g, ox);
        let bridge = put(&mut g, 0, "Tendo Ice Bridge");
        set_kinds(&mut g, bridge, 3);
        let theirs = put(&mut g, q, "Grizzly Bears");
        g.objects[theirs.0 as usize].stun = 1;
        let mut asks = Vec::new();
        let taker = cast(&mut g, "Bribe Taker", |g| {
            let (ask, src) = asked(g).expect("this lane's question");
            assert_eq!(ask, Ask::PlusOrThatKind);
            let l = g.legal_actions();
            asks.push((src, l.clone()));
            if l.contains(&Action::Mode(SHIELD)) {
                Action::Mode(SHIELD)
            } else {
                Action::Mode(PLUS)
            }
        });
        let want = |k| vec![Action::Mode(PLUS), Action::Mode(k), Action::No];
        assert_eq!(
            asks,
            vec![
                (bear, vec![Action::Mode(PLUS), Action::No]),
                (ox, want(SHIELD)),
                (bridge, want(OWN)),
            ]
        );
        assert_eq!(g.w3ch_counters(taker), vec![(PLUS, 2), (SHIELD, 1)]);
        assert_eq!((g.power(taker), g.toughness(taker)), (8, 8));
        assert_eq!((g.obj(bear).counters, kinds(&g, bridge)), (2, 3));
    }
}

#[test]
fn bribe_taker_may_decline_and_takes_the_kind_itself() {
    for (n, _) in TABLES {
        for take in [false, true] {
            let mut g = multi(n);
            let bridge = put(&mut g, 0, "Tendo Ice Bridge");
            set_kinds(&mut g, bridge, 3);
            let taker = cast(&mut g, "Bribe Taker", |g| {
                assert!(asked(g).is_some());
                if take {
                    Action::Mode(OWN)
                } else {
                    Action::No
                }
            });
            let want = if take { vec![(OWN, 1)] } else { vec![] };
            assert_eq!(g.w3ch_counters(taker), want);
        }
    }
}

#[test]
fn bribe_taker_asks_nothing_without_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let theirs = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, theirs, 1);
        let taker = cast(&mut g, "Bribe Taker", |g| panic!("asked {:?}", g.decision));
        assert!(g.w3ch_counters(taker).is_empty());
    }
}

// ---- Contractual Safeguard ----

/// Three creatures of seat 0's, the first with a +1/+1 counter, and one of `q`'s.
fn guarded(n: usize, q: usize) -> (Game, [ObjId; 3], ObjId) {
    let mut g = multi(n);
    let a = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, a, 1);
    let b = put(&mut g, 0, "Memnite");
    let c = put(&mut g, 0, "Runeclaw Bear");
    let theirs = put(&mut g, q, "Grizzly Bears");
    (g, [a, b, c], theirs)
}

#[test]
fn safeguard_in_your_main_phase_shields_then_spreads_the_kind_chosen() {
    for (n, q) in TABLES {
        // The creature the kind is chosen on gets nothing: "each other creature".
        for from_shielded in [true, false] {
            let (mut g, [a, b, c], theirs) = guarded(n, q);
            let from = if from_shielded { b } else { a };
            let mut asks = 0;
            cast(&mut g, "Contractual Safeguard", |g| {
                asks += 1;
                match asked(g) {
                    None => {
                        assert_eq!(picks(g), vec![a, b, c]);
                        Action::Pick(b)
                    }
                    Some((ask, _)) => {
                        assert_eq!(ask, Ask::CounterOn);
                        assert_eq!(picks(g), vec![a, b]);
                        Action::Pick(from)
                    }
                }
            });
            assert_eq!(asks, 2);
            let got = [a, b, c].map(|x| (count(&g, x, PLUS), count(&g, x, SHIELD)));
            let want = if from_shielded {
                [(1, 1), (0, 1), (0, 1)]
            } else {
                [(1, 0), (1, 1), (1, 0)]
            };
            assert_eq!(got, want);
            assert!(g.w3ch_counters(theirs).is_empty());
        }
    }
}

#[test]
fn safeguard_outside_your_main_phase_has_no_addendum() {
    for (n, q) in TABLES {
        let (mut g, [a, b, c], _) = guarded(n, q);
        turn_of(&mut g, 3 + q as u32, q);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.step, Step::Main1);
        cast(&mut g, "Contractual Safeguard", |g| {
            panic!("asked {:?}", g.decision)
        });
        let got = [a, b, c].map(|x| (count(&g, x, PLUS), count(&g, x, SHIELD)));
        assert_eq!(got, [(1, 0), (1, 0), (1, 0)]);
    }
}

/// Your turn, but not a main phase.
#[test]
fn safeguard_in_your_own_combat_has_no_addendum() {
    for (n, q) in TABLES {
        let (mut g, [a, b, c], _) = guarded(n, q);
        drive(&mut g, Step::BeginCombat, first);
        assert_eq!((g.active, g.pending), (0, Pending::Priority(0)));
        cast(&mut g, "Contractual Safeguard", |g| {
            panic!("asked {:?}", g.decision)
        });
        let got = [a, b, c].map(|x| (count(&g, x, PLUS), count(&g, x, SHIELD)));
        assert_eq!(got, [(1, 0), (1, 0), (1, 0)]);
    }
}

/// A copy wasn't cast, so it has no addendum (CR 707.10).
#[test]
fn a_copy_of_safeguard_only_spreads() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, a, 1);
        let b = put(&mut g, 0, "Memnite");
        put(&mut g, q, "Grizzly Bears");
        let spell = hand(&mut g, 0, "Contractual Safeguard");
        act(&mut g, Action::Cast(spell));
        let twin = hand(&mut g, 0, "Reverberate");
        act(&mut g, Action::Cast(twin));
        act(&mut g, Action::Target(obj(spell)));
        let mut shields = 0;
        run(&mut g, |g| match asked(g) {
            None => {
                shields += 1;
                Action::Pick(a)
            }
            Some((Ask::CounterOn, _)) => Action::Pick(a),
            Some((Ask::KindOf, src)) => {
                assert_eq!(src, a);
                Action::Mode(SHIELD)
            }
            Some(x) => panic!("{x:?}"),
        });
        assert_eq!(shields, 1);
        let got = [a, b].map(|x| (count(&g, x, PLUS), count(&g, x, SHIELD)));
        assert_eq!(got, [(1, 1), (1, 1)]);
    }
}

// ---- Agent's Toolkit ----

fn toolkit_counters() -> Vec<(u8, i32)> {
    let mut v = vec![
        (PLUS, 1),
        (SHIELD, 1),
        (code(Keywords::FLYING), 1),
        (code(Keywords::DEATHTOUCH), 1),
    ];
    v.sort();
    v
}

fn sorted(g: &Game, id: ObjId) -> Vec<(u8, i32)> {
    let mut v = g.w3ch_counters(id);
    v.sort();
    v
}

#[test]
fn toolkit_enters_with_four_counters_and_moves_one_onto_each_creature() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let kit = cast(&mut g, "Agent's Toolkit", |g| panic!("asked {:?}", g.decision));
        assert_eq!(sorted(&g, kit), toolkit_counters());
        let fly = code(Keywords::FLYING);
        let bear = cast(&mut g, "Grizzly Bears", |g| {
            assert_eq!(asked(g), Some((Ask::MoveCounter, kit)));
            assert_eq!(g.legal_actions().len(), 5);
            assert!(can(g, Action::No));
            Action::Mode(fly)
        });
        assert_eq!(g.w3ch_counters(bear), vec![(fly, 1)]);
        assert!(g.keywords(bear).has(Keywords::FLYING));
        assert_eq!(count(&g, kit, fly), 0);
        assert_eq!(g.w3ch_counters(kit).len(), 3);

        let memnite = cast(&mut g, "Memnite", |g| {
            assert!(!can(g, Action::Mode(fly)));
            Action::No
        });
        assert!(g.w3ch_counters(memnite).is_empty());
        assert_eq!(g.w3ch_counters(kit).len(), 3);

        let giant = cast(&mut g, "Runeclaw Bear", |_| Action::Mode(PLUS));
        assert_eq!((g.power(giant), g.toughness(giant)), (3, 3));
        assert_eq!(count(&g, kit, PLUS), 0);
    }
}

#[test]
fn toolkit_ignores_an_opponents_creature() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let kit = cast(&mut g, "Agent's Toolkit", first);
        turn_of(&mut g, 3 + q as u32, q);
        let theirs = hand(&mut g, q, "Memnite");
        cast_with(&mut g, theirs, |g| panic!("asked {:?}", g.decision));
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        assert_eq!(sorted(&g, kit), toolkit_counters());
    }
}

#[test]
fn toolkit_sacrificed_in_response_moves_nothing_and_draws() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let kit = cast(&mut g, "Agent's Toolkit", first);
        let bear = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bear));
        let mut guard = 0;
        while g.obj(bear).zone != Zone::Battlefield || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "the Toolkit's trigger");
        let had = hands(&g)[0];
        activate(&mut g, kit, 0, |g| panic!("asked {:?}", g.decision));
        assert_eq!(g.obj(kit).zone, Zone::Graveyard);
        assert_eq!(hands(&g)[0], had + 1);
        assert!(g.w3ch_counters(bear).is_empty());
    }
}

/// Two flying and two deathtouch counters too. Keyword counters aren't counted before lane kwcounters
/// (core-w4-kwcounters), so that half is tested on core-w4-kwcounters2, which has both.
#[test]
fn toolkit_with_doubling_season_enters_with_twice_as_many() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        let kit = cast(&mut g, "Agent's Toolkit", first);
        assert_eq!((count(&g, kit, PLUS), count(&g, kit, SHIELD)), (2, 2));
    }
}
