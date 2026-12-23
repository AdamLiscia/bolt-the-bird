//! Cards push 4, core lane small2. Scripts in src/scripts/w4_c_small2.rs. Helpers copied from
//! tests/w4_c_counters2.rs (core-w4-counters2).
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
use bolt_core::W4cSmall2Ask;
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

/// The lane's question being asked, and whom.
fn asked(g: &Game) -> Option<(W4cSmall2Ask, usize)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cSmall2Pick(ask),
            player,
            ..
        }) => Some((ask, player)),
        _ => None,
    }
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
}

/// Passes until someone declares blockers; what can block what.
fn blocks(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    pass_until(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn untap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = false;
}

#[test]
fn every_lane_w4_c_small2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SMALL2_SCRIPTED {
        supported(name);
    }
    // Angelic Aberration: [needs: core-w4-scope] its effect is written
    // (`W4cSmall2Effect::SacrificeSmallForTokens`), but `Game::base_pt` leaves out what a `*` is worth
    // until that lane's `w4c_scope_base_pt` is merged, so a big Tarmogoyf would count as small.
}

#[test]
fn groundskeeper_returns_your_basic_lands_only() {
    let mut g = game_n(4);
    let k = put(&mut g, 0, "Groundskeeper");
    let forest = graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Command Tower");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 2, "Plains");
    act(&mut g, Action::Activate(k, 0));
    assert_eq!(object_targets(&g), [forest]);
    run(&mut g, first);
    assert_eq!(zone(&g, forest), Zone::Hand);
    assert!(!can(&g, Action::Activate(k, 0)), "no basic land card is left");
}

#[test]
fn ghost_of_ramirez_takes_back_a_card_milled_or_discarded_this_turn() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let ghost = put(&mut g, 0, "Ghost of Ramirez DePietro");
        let (small, big) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Serra Angel"));
        let old = graveyard(&mut g, q, "Lightning Bolt");
        // Seat `q` mills two; seat 0 draws two, then discards two.
        cast(&mut g, "Thought Scour", pick(vec![Target::Player(q)]));
        let milled: Vec<ObjId> = g.players[q]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| c != old)
            .collect();
        assert_eq!(milled.len(), 2);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let looting = cast(&mut g, "Faithless Looting", |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| *a == Action::Discard(bears) || *a == Action::Pick(bears))
                .unwrap_or(l[0])
        });
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        attack(&mut g, &[(ghost, q)], first);
        let b = blocks(&mut g);
        assert!(b.contains(&(small, ghost)) && !b.contains(&(big, ghost)));
        act(&mut g, Action::FinishBlocks);
        pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        let t = object_targets(&g);
        assert!(milled.iter().all(|c| t.contains(c)) && t.contains(&bears));
        assert!(!t.contains(&old), "it was there before");
        assert!(!t.contains(&looting), "it was cast, not discarded");
        assert!(can(&g, Action::No), "up to one");
        run(&mut g, pick(vec![obj(milled[0])]));
        assert_eq!(zone(&g, milled[0]), Zone::Hand);
        assert!(g.players[q].hand.contains(&milled[0]), "its owner's hand");
        assert_eq!(zone(&g, milled[1]), Zone::Graveyard);
    }
}

#[test]
fn endless_detour_lets_the_owner_choose_top_or_bottom() {
    for (n, q) in [(2, 1), (4, 2)] {
        // A card in a graveyard, a land permanent never.
        let mut g = multi(n);
        let bolt = graveyard(&mut g, q, "Lightning Bolt");
        let land = graveyard(&mut g, q, "Forest");
        let angel = put(&mut g, q, "Serra Angel");
        let d = hand(&mut g, 0, "Endless Detour");
        act(&mut g, Action::Cast(d));
        let t = object_targets(&g);
        assert!([bolt, land, angel].iter().all(|c| t.contains(c)));
        assert!(t
            .iter()
            .all(|&x| zone(&g, x) == Zone::Graveyard || !g.types_of(x).land));
        act(&mut g, Action::Target(obj(bolt)));
        pass_until(&mut g, |g| asked(g).is_some());
        assert_eq!(asked(&g), Some((W4cSmall2Ask::TopOrBottom, q)));
        assert_eq!(g.pending, Pending::Decide(q));
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!(g.players[q].library.first(), Some(&bolt));
        // A permanent.
        zap(&mut g, "Endless Detour", angel, yes_or_first);
        assert_eq!(g.players[q].library.last(), Some(&angel));
        // A spell: it leaves the stack and doesn't resolve.
        untap_basics(&mut g);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        let d = hand(&mut g, 0, "Endless Detour");
        act(&mut g, Action::Cast(d));
        assert!(object_targets(&g).contains(&bears));
        act(&mut g, Action::Target(obj(bears)));
        run(&mut g, yes_or_first);
        assert_eq!(g.players[0].library.last(), Some(&bears));
        assert_eq!(zone(&g, bears), Zone::Library);
    }
}

/// CR 702.34a: a spell cast with flashback is exiled "instead of putting it anywhere else".
#[test]
fn endless_detour_exiles_a_spell_cast_with_flashback() {
    let mut g = game2();
    let spell = graveyard(&mut g, 0, "Think Twice");
    act(&mut g, Action::CastFlashback(spell));
    let d = hand(&mut g, 0, "Endless Detour");
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(obj(spell)));
    let library = g.players[0].library.clone();
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, spell), Zone::Exile);
    assert_eq!(
        g.players[0].library, library,
        "it isn't there, and it drew nothing"
    );
}

#[test]
fn survivors_med_kit_offers_each_mode_once() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let kit = put(&mut g, 0, "Survivor's Med Kit");
        let other = put(&mut g, 0, "Survivor's Med Kit");
        for p in 0..n {
            g.t8.rad[p].0 = 3;
        }
        let h = hands(&g)[0];
        activate(&mut g, kit, 0, first);
        assert_eq!(hands(&g)[0], h + 1);
        untap(&mut g, kit);
        assert!(!can(&g, Action::Activate(kit, 0)), "already chosen");
        assert!(can(&g, Action::Activate(other, 0)), "another object's own choice");
        activate(&mut g, kit, 1, first);
        assert_eq!(tokens(&g, 0, "Food").len(), 1);
        untap(&mut g, kit);
        assert!(!can(&g, Action::Activate(kit, 1)));
        activate(&mut g, kit, 2, pick(vec![Target::Player(q)]));
        let mut want = vec![3; n];
        want[q] = 0;
        assert_eq!(rad(&g), want);
        assert_eq!(zone(&g, kit), Zone::Graveyard);
        assert_eq!(zone(&g, other), Zone::Battlefield);
    }
}

#[test]
fn shifting_ceratops_gains_the_keyword_you_choose() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shifting Ceratops");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    let no = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(no));
    run(&mut g, first);
    assert_eq!(zone(&g, c), Zone::Battlefield, "it can't be countered");
    act(&mut g, Action::Activate(c, 0));
    pass_until(&mut g, |g| asked(g).is_some());
    assert_eq!(asked(&g), Some((W4cSmall2Ask::WhichKeyword, 0)));
    assert_eq!(g.legal_actions().len(), 3);
    act(&mut g, Action::Mode(2));
    settle(&mut g);
    let k = g.keywords(c);
    assert!(k.has(Keywords::HASTE) && !k.has(Keywords::REACH) && !k.has(Keywords::TRAMPLE));
    activate(&mut g, c, 0, |g| {
        if can(g, Action::Mode(1)) {
            Action::Mode(1)
        } else {
            first(g)
        }
    });
    assert!(g.keywords(c).has(Keywords::HASTE) && g.keywords(c).has(Keywords::TRAMPLE));
    // Protection from blue.
    let bears = put(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Unsummon");
    act(&mut g, Action::Cast(u));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&c));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(c).has(Keywords::HASTE) && !g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn zimones_hypothesis_returns_odd_or_even_powers() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let angel = put(&mut g, q, "Serra Angel");
        // The counter makes the 2/2 a 3/3 first.
        cast(&mut g, "Zimone's Hypothesis", |g| match asked(g) {
            Some((W4cSmall2Ask::CounterOnCreature, 0)) => Action::Pick(bears),
            Some((W4cSmall2Ask::BounceOddOrEven, 0)) => Action::Mode(0),
            _ => first(g),
        });
        assert_eq!((zone(&g, bears), zone(&g, elves)), (Zone::Hand, Zone::Hand));
        assert!(g.players[q].hand.contains(&bears));
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        // No counter; zero is even.
        let thopter = put(&mut g, q, "Ornithopter");
        let elves = put(&mut g, q, "Llanowar Elves");
        cast(&mut g, "Zimone's Hypothesis", |g| match asked(g) {
            Some((W4cSmall2Ask::CounterOnCreature, 0)) => Action::No,
            Some((W4cSmall2Ask::BounceOddOrEven, 0)) => Action::Mode(1),
            _ => first(g),
        });
        assert_eq!((zone(&g, thopter), zone(&g, angel)), (Zone::Hand, Zone::Hand));
        assert_eq!((zone(&g, elves), g.obj(elves).counters), (Zone::Battlefield, 0));
    }
}

#[test]
fn twins_of_discord_keep_one_parity_from_blocking() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let twins = put(&mut g, 0, "Twins of Discord");
        let (even, odd) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Serra Angel"));
        attack(&mut g, &[(twins, q)], |g| match asked(g) {
            Some((W4cSmall2Ask::CantBlockOddOrEven, 0)) => Action::Mode(1),
            _ => first(g),
        });
        // One that arrives after the choice can't block either (CR 611.2c).
        let late = put(&mut g, q, "Grizzly Bears");
        assert_eq!(blocks(&mut g), [(odd, twins)]);
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        // Only that turn.
        let turn = if n == 2 { 5 } else { 7 };
        turn_of(&mut g, turn, 0);
        attack(&mut g, &[(twins, q)], |g| match asked(g) {
            Some((W4cSmall2Ask::CantBlockOddOrEven, 0)) => Action::Mode(0),
            _ => first(g),
        });
        let b = blocks(&mut g);
        assert!(b.contains(&(even, twins)) && b.contains(&(late, twins)) && !b.contains(&(odd, twins)));
    }
}

#[test]
fn twins_of_discord_give_colorless_creatures_bloodthirst() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Twins of Discord");
        let early = cast(&mut g, "Memnite", first);
        assert_eq!(g.obj(early).counters, 0, "nobody was hurt");
        cast(&mut g, "Lightning Bolt", pick(vec![Target::Player(q)]));
        let m = cast(&mut g, "Memnite", first);
        let bears = cast(&mut g, "Grizzly Bears", first);
        assert_eq!((g.obj(m).counters, g.obj(bears).counters), (2, 0));
        // Two Twins: two instances (CR 702.54c).
        put(&mut g, 0, "Twins of Discord");
        let m = cast(&mut g, "Memnite", first);
        assert_eq!(g.obj(m).counters, 4);
    }
}

#[test]
fn spirit_sisters_call_trades_for_a_card_of_a_shared_type() {
    for sacrifice in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Spirit-Sister's Call");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Lightning Bolt");
        drive(&mut g, Step::End, |g| match asked(g) {
            Some((W4cSmall2Ask::SacrificeToReturn, 0)) => {
                assert_eq!(
                    g.legal_actions(),
                    [Action::Pick(elves), Action::No],
                    "creatures only"
                );
                if sacrifice {
                    Action::Pick(elves)
                } else {
                    Action::No
                }
            }
            _ => {
                assert_eq!(object_targets(g), [bears]);
                first(g)
            }
        });
        if !sacrifice {
            assert_eq!(
                (zone(&g, bears), zone(&g, elves)),
                (Zone::Graveyard, Zone::Battlefield)
            );
            continue;
        }
        assert_eq!(
            (zone(&g, bears), zone(&g, elves)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        // Back to hand: exiled instead. As a new object it isn't any more.
        zap(&mut g, "Unsummon", bears, first);
        assert_eq!(zone(&g, bears), Zone::Exile);
    }
}

#[test]
fn spirit_sisters_call_returns_an_aura_attached() {
    let mut g = game2();
    let call = put(&mut g, 0, "Spirit-Sister's Call");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rancor = graveyard(&mut g, 0, "Rancor");
    drive(&mut g, Step::End, |g| match asked(g) {
        Some((W4cSmall2Ask::SacrificeToReturn, 0)) => Action::Pick(call),
        _ => first(g),
    });
    let host = g.obj(rancor).attached_to.map(|a| a.0);
    assert_eq!((zone(&g, rancor), host), (Zone::Battlefield, Some(bears)));
    zap(&mut g, "Disenchant", rancor, first);
    assert_eq!(
        zone(&g, rancor),
        Zone::Exile,
        "never in the graveyard, so it doesn't return"
    );
}

#[test]
fn siona_finds_an_aura_and_makes_soldiers() {
    let mut g = game_n(4);
    let rancor = g.add_card(0, cid("Rancor"), Zone::Library);
    let siona = cast(&mut g, "Siona, Captain of the Pyleas", |g| {
        if can(g, Action::Pick(rancor)) {
            assert_eq!(g.legal_actions(), [Action::Pick(rancor), Action::No]);
            Action::Pick(rancor)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, rancor), Zone::Hand);
    let soldiers = |g: &Game| tokens(g, 0, "Human Soldier").len();
    assert_eq!(soldiers(&g), 0);
    act(&mut g, Action::Cast(rancor));
    act(&mut g, Action::Target(obj(siona)));
    settle(&mut g);
    assert_eq!(soldiers(&g), 1);
    // Someone else's creature.
    let foe = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Pacifism", foe, first);
    assert_eq!(soldiers(&g), 1);
    // Staying attached is nothing new, turns later.
    turn_of(&mut g, 7, 0);
    assert_eq!(soldiers(&g), 1);
    // Animate Dead becomes attached to the creature it returns.
    let dead = graveyard(&mut g, 0, "Llanowar Elves");
    zap(&mut g, "Animate Dead", dead, first);
    assert_eq!((zone(&g, dead), soldiers(&g)), (Zone::Battlefield, 2));
}

#[test]
fn warbriar_blessing_makes_the_enchanted_creature_fight() {
    for (n, q) in [(2, 1), (4, 2)] {
        for respond in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let mine = put(&mut g, 0, "Memnite");
            let elves = put(&mut g, q, "Llanowar Elves");
            let w = hand(&mut g, 0, "Warbriar Blessing");
            act(&mut g, Action::Cast(w));
            let t = object_targets(&g);
            assert!(
                t.contains(&bears) && !t.contains(&elves),
                "a creature you control"
            );
            act(&mut g, Action::Target(obj(bears)));
            pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            let t = object_targets(&g);
            assert!(t.contains(&elves) && !t.contains(&mine));
            assert!(can(&g, Action::No), "up to one");
            act(&mut g, Action::Target(obj(elves)));
            assert_eq!(g.toughness(bears), 4);
            if respond {
                // The Aura leaves: the creature it last enchanted fights (CR 608.2h).
                zap(&mut g, "Disenchant", w, first);
                assert_eq!(zone(&g, w), Zone::Graveyard);
            }
            settle(&mut g);
            assert_eq!(zone(&g, elves), Zone::Graveyard);
            assert_eq!((zone(&g, bears), g.obj(bears).damage), (Zone::Battlefield, 1));
        }
    }
}

#[test]
fn izzet_generatorium_adds_one_and_draws_after_four_spent() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, "Glimmer of Genius", first);
        assert_eq!(g.players[0].energy, 2);
        assert!(!g.w4s2.on, "nothing of this lane is in the game");
        let engine = put(&mut g, 0, "Izzet Generatorium");
        put(&mut g, 1, "Izzet Generatorium"); // an opponent's does nothing for you
        cast(&mut g, "Glimmer of Genius", first);
        assert_eq!(g.players[0].energy, 5);
        let demon = put(&mut g, 0, "Demon of Dark Schemes");
        graveyard(&mut g, 1, "Llanowar Elves");
        assert!(!can(&g, Action::Activate(engine, 0)), "none spent");
        untap_basics(&mut g);
        activate(&mut g, demon, 0, first);
        assert_eq!((g.players[0].energy, g.w4s2_energy_spent(0)), (1, 4));
        let h = hands(&g)[0];
        activate(&mut g, engine, 0, first);
        assert_eq!(hands(&g)[0], h + 1);
        // Proliferating gives one more, and one more again.
        untap_basics(&mut g);
        let karn = put(&mut g, 0, "Karn's Bastion");
        let n_ability = g.def_of(karn).activated.len() - 1;
        activate(&mut g, karn, n_ability, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(0)) {
                Action::Mode(0)
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.players[0].energy, 3);
        // Another turn: the count starts over.
        untap(&mut g, engine);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.w4s2_energy_spent(0), 0);
        assert!(!can(&g, Action::Activate(engine, 0)));
    }
}

#[test]
fn blaster_hulk_costs_less_and_divides_eight() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let hulk = hand(&mut g, 0, "Blaster Hulk");
        let demon = put(&mut g, 0, "Demon of Dark Schemes");
        graveyard(&mut g, q, "Memnite");
        g.players[0].energy = 4;
        activate(&mut g, demon, 0, first);
        // {6}{R}{R} less four: four Mountains pay it, three lands don't.
        for id in g.permanents(0).collect::<Vec<_>>() {
            if g.types_of(id).land {
                g.objects[id.0 as usize].tapped = true;
            }
        }
        let mountains = named(&g, 0, "Mountain");
        for &m in &mountains[..3] {
            untap(&mut g, m);
        }
        assert!(!can(&g, Action::Cast(hulk)));
        untap(&mut g, mountains[3]);
        cast_with(&mut g, hulk, first);
        assert_eq!(zone(&g, hulk), Zone::Battlefield);
        // Haste; {E}{E}, then eight paid.
        g.players[0].energy = 6;
        let angel = put(&mut g, q, "Serra Angel");
        let life_before = life(&g)[q];
        let mut shots = vec![Action::Target(obj(angel)), Action::Target(Target::Player(q))];
        attack(&mut g, &[(hulk, q)], |g| {
            let l = g.legal_actions();
            match g.pending {
                Pending::ChooseTarget(_) => match shots.first().copied() {
                    Some(a) => {
                        assert!(l.contains(&Action::No), "up to eight targets");
                        shots.remove(0);
                        a
                    }
                    None => Action::No,
                },
                Pending::Divide(_) => {
                    assert_eq!(l.len(), 7, "at least one to each");
                    Action::Amount(5)
                }
                _ => yes_or_first(g),
            }
        });
        assert_eq!(
            g.players[0].energy, 1,
            "eight paid; one from Demon as the Angel died"
        );
        assert_eq!(zone(&g, angel), Zone::Graveyard);
        assert_eq!(life(&g)[q], life_before - 3);
        assert_eq!(g.w4s2_energy_spent(0), 12);
    }
}

#[test]
fn blaster_hulk_may_keep_its_energy() {
    let mut g = game2();
    let hulk = put(&mut g, 0, "Blaster Hulk");
    g.players[0].energy = 6;
    attack(&mut g, &[(hulk, 1)], no_or_first);
    assert_eq!((g.players[0].energy, life(&g)[1]), (8, 40));
}

#[test]
fn celes_discards_and_rewards_returning_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (a, b) = (hand(&mut g, 0, "Forest"), hand(&mut g, 0, "Forest"));
        let keep = hand(&mut g, 0, "Island");
        let celes = cast(&mut g, "Celes, Rune Knight", |g| {
            let l = g.legal_actions();
            [a, b]
                .iter()
                .map(|&c| Action::Discard(c))
                .find(|x| l.contains(x))
                .unwrap_or_else(|| no_or_first(g))
        });
        assert_eq!(
            (zone(&g, a), zone(&g, b), zone(&g, keep)),
            (Zone::Graveyard, Zone::Graveyard, Zone::Hand)
        );
        assert_eq!(hands(&g)[0], 1 + 3, "two discarded, three drawn");
        let bears = cast(&mut g, "Grizzly Bears", first);
        assert_eq!(
            (g.obj(celes).counters, g.obj(bears).counters),
            (0, 0),
            "from hand"
        );
        let elves = graveyard(&mut g, 0, "Llanowar Elves");
        zap(&mut g, "Reanimate", elves, first);
        let c = |g: &Game| [celes, bears, elves].map(|x| g.obj(x).counters);
        assert_eq!(c(&g), [1, 1, 1]);
        // Two at once, from two graveyards: one trigger.
        graveyard(&mut g, 0, "Memnite");
        graveyard(&mut g, 1, "Serra Angel");
        cast(&mut g, "Rise of the Dark Realms", first);
        assert_eq!(c(&g), [2, 2, 2]);
    }
}

#[test]
fn celes_draws_one_with_an_empty_hand() {
    let mut g = game2();
    cast(&mut g, "Celes, Rune Knight", first);
    assert_eq!(hands(&g)[0], 1);
}

/// CR 614.12: a permanent entering at the same time as Twins doesn't have bloodthirst yet, whichever of
/// them the engine moves first.
#[test]
fn twins_of_discord_give_nothing_to_what_enters_with_them() {
    let mut g = game2();
    cast(&mut g, "Lightning Bolt", pick(vec![Target::Player(1)]));
    let before = graveyard(&mut g, 0, "Memnite");
    let twins = graveyard(&mut g, 0, "Twins of Discord");
    let after = graveyard(&mut g, 0, "Memnite");
    cast(&mut g, "Rise of the Dark Realms", first);
    for c in [before, twins, after] {
        assert_eq!((zone(&g, c), g.obj(c).counters), (Zone::Battlefield, 0));
    }
    let later = cast(&mut g, "Memnite", first);
    assert_eq!(g.obj(later).counters, 2, "it enters under Twins");
}

/// "When this Aura enters, enchanted creature fights up to one target creature you don't control.":
/// "enchanted creature" is the one it enchants as the ability resolves (CR 608.2h).
#[test]
fn warbriar_blessing_fights_with_what_it_enchants_as_the_ability_resolves() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Warbriar Blessing");
    act(&mut g, Action::Cast(w));
    act(&mut g, Action::Target(obj(bears)));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(foe)));
    // The Aura is moved while the ability waits.
    let zcc = g.obj(angel).zcc;
    g.objects[w.0 as usize].attached_to = Some((angel, zcc));
    settle(&mut g);
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!((g.obj(bears).damage, g.obj(angel).damage), (0, 2));
}

/// Cards of this lane, in exile, where they do nothing: its hooks are on.
fn wake(g: &mut Game, lane: bool) {
    if lane {
        for name in bolt_cards::scripts::W4_C_SMALL2_SCRIPTED {
            g.add_card(1, cid(name), Zone::Exile);
        }
    }
    assert_eq!((g.w4s2.on, g.w4s2.watch_auras), (lane, lane));
}

/// Every way to get, pay or lose {E} moves the same energy as before; the lane only counts it.
#[test]
fn energy_payments_are_unchanged() {
    for lane in [false, true] {
        let game = |have: u32| {
            let mut g = game2();
            wake(&mut g, lane);
            g.players[0].energy = have;
            g
        };
        // (energy left, spent this turn)
        let now = |g: &Game, p: usize| (g.players[p].energy, g.w4s2_energy_spent(p));
        let spent = |n: u32| if lane { n } else { 0 };

        // An activation cost.
        let mut g = game(3);
        let demon = put(&mut g, 0, "Demon of Dark Schemes");
        graveyard(&mut g, 1, "Llanowar Elves");
        assert!(!can(&g, Action::Activate(demon, 0)), "three aren't four");
        g.players[0].energy = 5;
        activate(&mut g, demon, 0, first);
        assert_eq!(now(&g, 0), (1, spent(4)));

        // An alternative cost.
        let mut g = game(9);
        let nissa = put(&mut g, 0, "Nissa, Worldsoul Speaker");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::CastWith(bears, nissa));
        settle(&mut g);
        assert_eq!((zone(&g, bears), now(&g, 0)), (Zone::Battlefield, (1, spent(8))));

        // Got, then paid on resolution: by mana value, and by amount.
        let mut g = game(0);
        let foe = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, "Volatile Stormdrake", yes_or_first);
        assert_eq!((g.obj(foe).controller, now(&g, 0)), (0, (2, spent(2))));
        let mut g = game(6);
        let runner = put(&mut g, 0, "Lightning Runner");
        attack(&mut g, &[(runner, 1)], yes_or_first);
        assert_eq!(now(&g, 0), (0, spent(8)));

        // Paid as an effect's X (Chthonian Nightmare).
        let mut g = game(4);
        let c = put(&mut g, 0, "Chthonian Nightmare");
        let fodder = put(&mut g, 0, "Grizzly Bears");
        let back = graveyard(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::ActivateWith(c, 0, fodder));
        run(&mut g, pick(vec![obj(back)]));
        assert_eq!((zone(&g, back), zone(&g, c)), (Zone::Battlefield, Zone::Hand));
        assert_eq!(now(&g, 0), (3, spent(1)));

        // An opponent's, all lost: Final Act's last mode only.
        let mut g = game(4);
        g.players[1].energy = 3;
        let act_ = hand(&mut g, 0, "Final Act");
        act(&mut g, Action::CastModal(act_, 0b10000 - 1));
        settle(&mut g);
        assert_eq!((now(&g, 0), now(&g, 1)), ((4, 0), (0, spent(3))));

        // Proliferated.
        let mut g = game(1);
        let karn = put(&mut g, 0, "Karn's Bastion");
        let n = g.def_of(karn).activated.len() - 1;
        activate(&mut g, karn, n, first); // `Mode(0)`: seat 0, the only one with a counter
        assert_eq!(now(&g, 0), (2, 0));
    }
}

/// "Activate only once each turn", exhaust and "activate only once" limit what they did before.
#[test]
fn activation_limits_are_unchanged() {
    for lane in [false, true] {
        let mut g = game2();
        wake(&mut g, lane);
        let b = put(&mut g, 0, "Beledros Witherbloom");
        activate(&mut g, b, 0, first);
        assert_eq!(life(&g)[0], 30);
        assert!(!can(&g, Action::Activate(b, 0)), "once each turn");
        let goblin = put(&mut g, 0, "Greasewrench Goblin");
        activate(&mut g, goblin, 0, no_or_first);
        assert_eq!(g.obj(goblin).counters, 1);
        let red = put(&mut g, 0, "Redshift, Rocketeer Chief");
        let n = g.def_of(red).activated.len() - 1;
        untap_basics(&mut g);
        activate(&mut g, red, n, no_or_first);
        untap_basics(&mut g);
        assert!(!can(&g, Action::Activate(goblin, 0)) && !can(&g, Action::Activate(red, n)));
        // A new turn gives back only the one that says so.
        turn_of(&mut g, 5, 0);
        assert!(can(&g, Action::Activate(b, 0)));
        assert!(!can(&g, Action::Activate(goblin, 0)) && !can(&g, Action::Activate(red, n)));
        // An ability without a limit.
        let yawgmoth = put(&mut g, 0, "Yawgmoth, Thran Physician");
        let fodder = [put(&mut g, 0, "Memnite"), put(&mut g, 0, "Memnite")];
        for c in fodder {
            act(&mut g, Action::ActivateWith(yawgmoth, 0, c));
            run(&mut g, no_or_first);
            assert_eq!(zone(&g, c), Zone::Graveyard);
        }
    }
}

/// Each discarded card is discarded once, and triggers and the turn's count see it as before.
#[test]
fn discards_are_unchanged() {
    for lane in [false, true] {
        let mut g = game2();
        wake(&mut g, lane);
        let v = put(&mut g, 0, "Shadowstorm Vizier");
        let power = g.power(v);
        let gone = [hand(&mut g, 0, "Memnite"), hand(&mut g, 0, "Lightning Bolt")];
        cast(&mut g, "Faithless Looting", |g| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| {
                    gone.iter()
                        .any(|&c| *a == Action::Discard(c) || *a == Action::Pick(c))
                })
                .unwrap_or(l[0])
        });
        assert!(gone.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
        assert_eq!(g.power(v), power + 2, "one trigger for each");
        assert_eq!(g.discarded_turn[0], (g.turn, 2));
        assert_eq!(hands(&g), [2, 0]);
        // A card that goes there without being discarded isn't one.
        cast(&mut g, "Lightning Bolt", pick(vec![Target::Player(1)]));
        assert_eq!((g.power(v), g.discarded_turn[0]), (power + 2, (g.turn, 2)));
    }
}

/// Twilight Diviner entering together with others still triggers once, for each of them.
#[test]
fn entering_together_is_unchanged() {
    for lane in [false, true] {
        for diviner_first in [false, true] {
            let mut g = game2();
            wake(&mut g, lane);
            let d = diviner_first.then(|| graveyard(&mut g, 0, "Twilight Diviner"));
            let (elves, bears) = (
                graveyard(&mut g, 0, "Llanowar Elves"),
                graveyard(&mut g, 0, "Grizzly Bears"),
            );
            let d = d.unwrap_or_else(|| graveyard(&mut g, 0, "Twilight Diviner"));
            let mut offers = Vec::new();
            cast(&mut g, "Rise of the Dark Realms", |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Pick(elves)) {
                    offers.push(l);
                    Action::Pick(elves)
                } else {
                    no_or_first(g)
                }
            });
            assert!([elves, bears, d]
                .iter()
                .all(|&c| zone(&g, c) == Zone::Battlefield));
            assert_eq!(offers.len(), 1, "one trigger");
            assert!(offers[0].contains(&Action::Pick(bears)) && !offers[0].contains(&Action::Pick(d)));
            assert_eq!(tokens(&g, 0, "Llanowar Elves").len(), 1);
            assert!([elves, bears, d].iter().all(|&c| g.obj(c).counters == 0));
        }
    }
}

/// Cards that go through this lane's hooks do the same with and without a lane card in the game.
#[test]
fn other_cards_are_unchanged() {
    for lane in [false, true] {
        let mut g = game2();
        if lane {
            put(&mut g, 1, "Izzet Generatorium");
            put(&mut g, 1, "Spirit-Sister's Call");
            put(&mut g, 1, "Celes, Rune Knight");
        }
        assert_eq!(g.w4s2.on, lane);
        // Energy, targets, a reanimated creature, an Aura and a return to hand.
        cast(&mut g, "Glimmer of Genius", first);
        assert_eq!(g.players[0].energy, 2);
        let elves = graveyard(&mut g, 0, "Llanowar Elves");
        zap(&mut g, "Reanimate", elves, first);
        assert_eq!((zone(&g, elves), g.obj(elves).counters), (Zone::Battlefield, 0));
        zap(&mut g, "Rancor", elves, first);
        assert_eq!(g.power(elves), 3);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let runner = put(&mut g, 0, "Llanowar Elves");
        attack(&mut g, &[(runner, 1)], first);
        assert!(blocks(&mut g).contains(&(bears, runner)));
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        zap(&mut g, "Unsummon", elves, first);
        assert_eq!(zone(&g, elves), Zone::Hand);
    }
}

/// CR 702.127a: a spell cast from a graveyard for its aftermath is exiled "instead of putting it anywhere
/// else"; the other half, cast from hand, isn't.
#[test]
fn endless_detour_exiles_an_aftermath_half() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let fame = graveyard(&mut g, 0, "Claim // Fame");
        act(&mut g, Action::CastOmen(fame));
        act(&mut g, Action::Target(obj(bears)));
        pass_until(&mut g, |g| g.pending == Pending::Priority(q));
        let d = hand(&mut g, q, "Endless Detour");
        act(&mut g, Action::Cast(d));
        act(&mut g, Action::Target(obj(fame)));
        let library = g.players[0].library.clone();
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, fame), Zone::Exile);
        assert_eq!(g.players[0].library, library);
        assert_eq!(g.power(bears), 2, "it didn't resolve");
        // Claim, from hand.
        let elves = graveyard(&mut g, 0, "Llanowar Elves");
        let claim = hand(&mut g, 0, "Claim // Fame");
        untap_basics(&mut g);
        act(&mut g, Action::Cast(claim));
        act(&mut g, Action::Target(obj(elves)));
        zap(&mut g, "Endless Detour", claim, yes_or_first);
        assert_eq!(g.players[0].library.last(), Some(&claim));
        assert_eq!(zone(&g, elves), Zone::Graveyard);
    }
}

/// CR 800.4a: what a player who leaves the game owns leaves with them, also a permanent that would be
/// exiled if it left the battlefield.
#[test]
fn spirit_sisters_call_exiles_nothing_as_its_owner_leaves_the_game() {
    let mut g = multi(4);
    put(&mut g, 0, "Spirit-Sister's Call");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    drive(&mut g, Step::End, |g| match asked(g) {
        Some((W4cSmall2Ask::SacrificeToReturn, 0)) => Action::Pick(elves),
        _ => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    g.concede(0);
    assert_eq!((zone(&g, bears), zone(&g, elves)), (Zone::Left, Zone::Left));
    assert!(g.players[0].exile.is_empty());
}

/// CR 800.4a: a player leaves while another chooses: what they own isn't offered any more.
#[test]
fn choices_offer_nothing_of_a_player_who_left() {
    // Zimone's Hypothesis.
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let z = hand(&mut g, 0, "Zimone's Hypothesis");
    act(&mut g, Action::Cast(z));
    pass_until(&mut g, |g| asked(g).is_some());
    assert!(can(&g, Action::Pick(bears)));
    g.concede(2);
    assert_eq!(asked(&g), Some((W4cSmall2Ask::CounterOnCreature, 0)));
    assert_eq!(g.legal_actions(), [Action::Pick(elves), Action::No]);
    act(&mut g, Action::Pick(elves));
    assert_eq!(asked(&g), Some((W4cSmall2Ask::BounceOddOrEven, 0)));
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    assert_eq!((zone(&g, elves), g.power(elves)), (Zone::Battlefield, 2));
    assert_eq!((zone(&g, bears), g.obj(bears).counters), (Zone::Left, 0));
    // Spirit-Sister's Call, with a creature taken from the player who leaves.
    let mut g = multi(4);
    put(&mut g, 0, "Spirit-Sister's Call");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let taken = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Control Magic", taken, first);
    assert_eq!(g.obj(taken).controller, 0);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| asked(g).is_some());
    assert!(can(&g, Action::Pick(taken)));
    g.concede(2);
    assert_eq!(asked(&g), Some((W4cSmall2Ask::SacrificeToReturn, 0)));
    assert_eq!(g.legal_actions(), [Action::Pick(elves), Action::No]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        (zone(&g, angel), zone(&g, elves)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(zone(&g, taken), Zone::Left);
}

/// A card milled this turn that was a permanent since is a new object (CR 400.7), put into the graveyard
/// from the battlefield.
#[test]
fn ghost_of_ramirez_leaves_a_milled_card_that_died_since() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let ghost = put(&mut g, 0, "Ghost of Ramirez DePietro");
        let bears = g.add_card(q, cid("Grizzly Bears"), Zone::Library);
        let angel = g.add_card(q, cid("Serra Angel"), Zone::Library);
        cast(&mut g, "Thought Scour", pick(vec![Target::Player(q)]));
        assert_eq!(
            (zone(&g, bears), zone(&g, angel)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        zap(&mut g, "Reanimate", bears, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        zap(&mut g, "Murder", bears, first);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        attack(&mut g, &[(ghost, q)], first);
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(object_targets(&g), [angel]);
        act(&mut g, Action::Target(obj(angel)));
        settle(&mut g);
        assert!(g.players[q].hand.contains(&angel));
    }
}

/// CR 400.7, 608.2h: the Aura goes back to hand and enters again, attached to another creature, while its
/// first ability waits. That one is about the object that has left, and what it last enchanted; also once
/// the new one has left too.
#[test]
fn warbriar_blessing_cast_again_in_response_fights_with_its_first_host() {
    for (n, q) in [(2, 1), (4, 2)] {
        for leaves_again in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Leyline of Anticipation");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let angel = put(&mut g, 0, "Serra Angel");
            let foe = put(&mut g, q, "Memnite");
            let w = hand(&mut g, 0, "Warbriar Blessing");
            act(&mut g, Action::Cast(w));
            act(&mut g, Action::Target(obj(bears)));
            pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            act(&mut g, Action::Target(obj(foe)));
            untap_basics(&mut g);
            let roil = hand(&mut g, 0, "Into the Roil");
            act(&mut g, Action::Cast(roil));
            act(&mut g, Action::Target(obj(w)));
            pass_until(&mut g, |g| zone(g, w) == Zone::Hand);
            untap_basics(&mut g);
            act(&mut g, Action::Cast(w));
            act(&mut g, Action::Target(obj(angel)));
            pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            act(&mut g, Action::No);
            assert_eq!(g.obj(w).attached_to.map(|a| a.0), Some(angel));
            assert_eq!(zone(&g, foe), Zone::Battlefield, "the first ability waits");
            if leaves_again {
                untap_basics(&mut g);
                let d = hand(&mut g, 0, "Disenchant");
                act(&mut g, Action::Cast(d));
                act(&mut g, Action::Target(obj(w)));
                pass_until(&mut g, |g| zone(g, w) == Zone::Graveyard);
            }
            settle(&mut g);
            assert_eq!(zone(&g, foe), Zone::Graveyard);
            assert_eq!((g.obj(bears).damage, g.obj(angel).damage), (1, 0));
        }
    }
}

/// Celes entering together with a creature moved before her triggers for it, and once for the whole batch
/// (CR 603.6a).
#[test]
fn celes_sees_what_enters_with_her_from_graveyards() {
    for n in [2, 4] {
        for one_after in [false, true] {
            let mut g = multi(n);
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            let celes = graveyard(&mut g, 0, "Celes, Rune Knight");
            let mut all = vec![bears, celes];
            if one_after {
                all.push(graveyard(&mut g, 0, "Llanowar Elves"));
            }
            cast(&mut g, "Rise of the Dark Realms", no_or_first);
            for c in all {
                assert_eq!((zone(&g, c), g.obj(c).counters), (Zone::Battlefield, 1));
            }
        }
    }
}

/// Seat 0 answers its own spell `spell` with Endless Detour, putting it on top if it may.
fn detour(g: &mut Game, spell: ObjId) {
    assert_eq!(zone(g, spell), Zone::Stack);
    zap(g, "Endless Detour", spell, yes_or_first);
}

/// The way of lane E's to cast `c` offered now.
fn use_way(g: &mut Game, c: ObjId) {
    let l = g.legal_actions();
    let way = l
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY));
    act(g, way.expect("a way to cast it"));
}

/// Granted flashback and jump-start exile the spell "instead of putting it anywhere else" (CR 702.34a,
/// 702.133a); Kess only one that "would be put into your graveyard".
#[test]
fn endless_detour_exiles_a_spell_only_if_its_cost_says_so() {
    for (n, q) in [(2, 1), (4, 2)] {
        // Flashback granted by Lier.
        let mut g = multi(n);
        put(&mut g, 0, "Lier, Disciple of the Drowned");
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let (lives, library) = (life(&g), g.players[0].library.clone());
        use_way(&mut g, bolt);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(q)));
        detour(&mut g, bolt);
        assert_eq!(zone(&g, bolt), Zone::Exile);
        assert_eq!((life(&g), &g.players[0].library), (lives, &library));
        // Jump-start.
        let mut g = multi(n);
        let insight = graveyard(&mut g, 0, "Chemister's Insight");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let library = g.players[0].library.clone();
        use_way(&mut g, insight);
        act(&mut g, Action::Cast(insight));
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        detour(&mut g, insight);
        assert_eq!(zone(&g, insight), Zone::Exile);
        assert_eq!(g.players[0].library, library);
        // Kess.
        let mut g = multi(n);
        put(&mut g, 0, "Kess, Dissident Mage");
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let lives = life(&g);
        act(
            &mut g,
            Action::CastFromGraveyardAs(bolt, bolt_core::game::KESS_CAST),
        );
        act(&mut g, Action::Target(Target::Player(q)));
        detour(&mut g, bolt);
        assert_eq!(g.players[0].library.last(), Some(&bolt));
        assert_eq!((zone(&g, bolt), life(&g)), (Zone::Library, lives));
    }
}

/// The card Spirit-Sister's Call returned, once it left and came back, is a new object that isn't exiled
/// any more (CR 400.7).
#[test]
fn spirit_sisters_call_exiles_only_the_object_it_returned() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Spirit-Sister's Call");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        drive(&mut g, Step::End, |g| match asked(g) {
            Some((W4cSmall2Ask::SacrificeToReturn, 0)) => Action::Pick(elves),
            _ => first(g),
        });
        zap(&mut g, "Flicker of Fate", bears, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        zap(&mut g, "Unsummon", bears, first);
        assert_eq!(zone(&g, bears), Zone::Hand);
    }
}
