//! Cards push 4, core lane nfill1. Scripts in src/scripts/w4_c_nfill1.rs. Helpers copied from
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
use bolt_core::W4cControlAsk;
use bolt_core::W4cNfill1Ask;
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
fn asked(g: &Game) -> Option<(W4cNfill1Ask, usize)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cNfill1Pick(ask),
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

/// How many of seat `p`'s lands are tapped.
fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The creatures `Pick` offers now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

#[test]
fn every_lane_w4_c_nfill1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_NFILL1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn games_without_the_lanes_cards_dont_switch_its_hooks_on() {
    let mut g = game_n(4);
    let archive = put(&mut g, 0, "Hedron Archive");
    assert!(!g.w4c_nfill1.on);
    assert!(
        !can(&g, Action::TapForMana(archive, 5)),
        "tapped by the automatic payer only"
    );
    act(&mut g, Action::Activate(archive, 0));
    assert_eq!(tapped_lands(&g, 0), 2, "the full cost");
    settle(&mut g);
    // The payer uses artifacts for a spell as it always did.
    let mut g = game_with(2, 0);
    let ring = put(&mut g, 0, "Sol Ring");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert!(g.obj(ring).tapped);
}

/// Ruling (2022-02-18): "[...] the first activated ability of an artifact you begin to activate in a
/// turn [...]. Later ones don't get the discount, even if the first ability you activated didn't cost
/// any mana."
#[test]
fn tezzeret_makes_only_the_turns_first_artifact_ability_cheaper() {
    let mut g = game_n(4);
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let (a, b) = (put(&mut g, 0, "Hedron Archive"), put(&mut g, 0, "Hedron Archive"));
    act(&mut g, Action::Activate(a, 0));
    assert_eq!(tapped_lands(&g, 0), 0, "{{2}} less");
    assert!(!g.obj(b).tapped, "and nothing else paid");
    settle(&mut g);
    act(&mut g, Action::Activate(b, 0));
    assert_eq!(tapped_lands(&g, 0), 2, "the second costs its full {{2}}");
    settle(&mut g);
    // Another player's artifacts get nothing, on their own turn or not.
    let theirs = put(&mut g, 2, "Hedron Archive");
    turn_of(&mut g, 5, 2);
    let before = tapped_lands(&g, 2);
    act(&mut g, Action::Activate(theirs, 0));
    assert_eq!(tapped_lands(&g, 2), before + 2);
    settle(&mut g);
    // "Each turn": also another player's.
    let own = put(&mut g, 0, "Hedron Archive");
    untap_basics(&mut g);
    act(&mut g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Activate(own, 0));
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn tezzerets_discount_covers_generic_mana_only_and_needs_an_artifact() {
    let mut g = game_n(2);
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let victim = put(&mut g, 1, "Grizzly Bears");
    let capsule = put(&mut g, 0, "Executioner's Capsule");
    act(&mut g, Action::Activate(capsule, 0));
    run(&mut g, pick(vec![obj(victim)]));
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}}{{B}} less {{2}} is {{B}}");
    assert_eq!(zone(&g, victim), Zone::Graveyard);
    // Seven generic mana, with five lands: only the discount makes it possible.
    let mut g = game_with(2, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let obelisk = put(&mut g, 0, "Unstable Obelisk");
    assert!(!can(&g, Action::Activate(obelisk, 0)));
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    assert!(can(&g, Action::Activate(obelisk, 0)));
    act(&mut g, Action::Activate(obelisk, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(tapped_lands(&g, 0), 5);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

/// Ruling (2022-02-18): "Notably, this does not exclude mana abilities."
#[test]
fn tapping_an_artifact_for_mana_uses_tezzerets_discount_up() {
    let mut g = game_n(2);
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let (a, b) = (put(&mut g, 0, "Hedron Archive"), put(&mut g, 0, "Hedron Archive"));
    assert!(can(&g, Action::TapForMana(b, 5)), "the player's own choice");
    act(&mut g, Action::TapForMana(b, 5));
    assert!(!can(&g, Action::TapForMana(a, 5)), "nothing left to decide");
    let b2 = put(&mut g, 0, "Wayfarer's Bauble");
    act(&mut g, Action::Activate(b2, 0));
    assert_eq!(tapped_lands(&g, 0), 0, "paid with the {{C}}{{C}}");
    assert!(g.players[0].pool.is_empty(), "all of it: no discount");
}

/// The automatic payer leaves artifacts alone while the discount is there, if lands can pay.
#[test]
fn the_payer_doesnt_waste_tezzerets_discount() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let ring = put(&mut g, 0, "Sol Ring");
    let archive = put(&mut g, 0, "Hedron Archive");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert!(!g.obj(ring).tapped && !g.obj(archive).tapped);
    assert_eq!(tapped_lands(&g, 0), 2);
    act(&mut g, Action::Activate(archive, 0));
    assert_eq!(tapped_lands(&g, 0), 2, "still {{2}} less");
    assert!(!g.obj(ring).tapped);
    settle(&mut g);
    // With too few lands the artifacts pay after all, and the discount is gone.
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let ring = put(&mut g, 0, "Sol Ring");
    let archive = put(&mut g, 0, "Hedron Archive");
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    assert!(g.obj(ring).tapped != g.obj(archive).tapped);
    let bauble = put(&mut g, 0, "Wayfarer's Bauble");
    act(&mut g, Action::Activate(bauble, 0));
    let tapped = [ring, archive, stone].iter().filter(|&&x| g.obj(x).tapped);
    assert_eq!(tapped.count(), 2, "its full {{2}}");
}

/// CR 702.51a: "you may tap an untapped creature you control rather than pay that mana". Which creatures
/// convoke is the player's choice, whatever the payer does about the discount.
#[test]
fn saving_tezzerets_discount_taps_no_creature_the_player_didnt_pick() {
    for (mountains, convoking) in [(2, 0), (2, 1), (4, 0), (3, 1)] {
        let mut g = game_with(4, 0);
        put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
        let ring = put(&mut g, 0, "Sol Ring");
        for _ in 0..mountains {
            put(&mut g, 0, "Mountain");
        }
        let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        let stoke = hand(&mut g, 0, "Stoke the Flames"); // {2}{R}{R}
        act(&mut g, Action::Cast(stoke));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(matches!(g.decision, Some(Decision::W3cPConvoke { .. })));
        for &x in &bears[..convoking] {
            act(&mut g, Action::Pick(x));
        }
        if matches!(g.decision, Some(Decision::W3cPConvoke { .. })) {
            act(&mut g, Action::Yes);
        }
        let tapped = bears.iter().filter(|&&x| g.obj(x).tapped).count();
        assert_eq!(tapped, convoking, "{mountains} Mountains");
        assert_eq!(
            g.obj(ring).tapped,
            mountains + convoking < 4,
            "only if the rest can't pay: {mountains} Mountains, {convoking} convoking"
        );
        settle(&mut g);
        assert_eq!(life(&g), [40, 36, 40, 40]);
    }
}

#[test]
fn tezzeret_draws_two_and_discards_two_or_an_artifact() {
    let mut g = game_n(4);
    let tez = put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let stone = hand(&mut g, 0, "Mind Stone");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(tez, 0));
    run(&mut g, |_| Action::Discard(stone));
    assert_eq!(hands(&g), [3, 0, 0, 0], "one artifact card is enough");
    turn_of(&mut g, 7, 0);
    let before = hands(&g)[0];
    act(&mut g, Action::Loyalty(tez, 0));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        if asked == 1 {
            Action::Discard(bears)
        } else {
            g.legal_actions()[0]
        }
    });
    assert_eq!(asked, 2);
    assert_eq!(hands(&g)[0], before, "two drawn, two discarded");
}

/// Ruling (2022-02-18): "If the target of Tezzeret's second loyalty ability is a Vehicle, it will have
/// its printed power and toughness."
#[test]
fn tezzeret_makes_an_artifact_a_creature_for_good() {
    let mut g = game_n(4);
    let tez = put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let ring = put(&mut g, 2, "Sol Ring");
    act(&mut g, Action::Loyalty(tez, 1));
    assert!(object_targets(&g).contains(&ring), "any player's artifact");
    run(&mut g, pick(vec![obj(ring)]));
    let t = g.types_of(ring);
    assert!(t.artifact && t.creature);
    assert_eq!((g.power(ring), g.toughness(ring)), (4, 4));
    turn_of(&mut g, 7, 0);
    assert!(g.types_of(ring).creature, "it doesn't end");
    let mut g = game_n(2);
    let tez = put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    act(&mut g, Action::Loyalty(tez, 1));
    run(&mut g, pick(vec![obj(copter)]));
    assert!(g.types_of(copter).creature);
    assert_eq!((g.power(copter), g.toughness(copter)), (3, 3));
}

#[test]
fn tezzerets_emblem_draws_for_each_of_your_artifacts_tapped() {
    let mut g = game_n(4);
    let tez = put(&mut g, 0, "Tezzeret, Betrayer of Flesh");
    g.objects[tez.0 as usize].loyalty = 6;
    act(&mut g, Action::Loyalty(tez, 2));
    settle(&mut g);
    assert_eq!(zone(&g, tez), Zone::Graveyard);
    let before = hands(&g);
    let ring = put(&mut g, 0, "Sol Ring");
    let staff = put(&mut g, 0, "Staff of Domination");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Memnite");
    // "{4}, {T}: Tap target creature": the staff taps as its cost; a nonartifact creature doesn't count.
    act(&mut g, Action::Activate(staff, 3));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
    let rings = g.obj(ring).tapped as usize;
    assert_eq!(hands(&g)[0], before[0] + 1 + rings);
    // Another player's artifact doesn't.
    untap(&mut g, staff);
    untap_basics(&mut g);
    let (now, was) = (hands(&g)[0], g.obj(ring).tapped);
    act(&mut g, Action::Activate(staff, 3));
    run(&mut g, pick(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped);
    assert_eq!(hands(&g)[0], now + 1 + (g.obj(ring).tapped && !was) as usize);
    assert_eq!(&hands(&g)[1..], &before[1..]);
}

/// Rulings (2024-06-07): base power and toughness are the printed ones or those an effect sets, without
/// "effects that modify power and/or toughness without setting them"; a characteristic-defining ability
/// ("*/*") is taken into account.
#[test]
fn angelic_aberration_trades_creatures_with_base_one_or_less() {
    let mut g = game_n(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let turtle = put(&mut g, 0, "Aegis Turtle"); // 0/5
    let bears = put(&mut g, 0, "Grizzly Bears");
    let memnite = put(&mut g, 0, "Memnite");
    plus(&mut g, memnite, 3); // 4/4, its base still 1/1
    let theirs = put(&mut g, 2, "Llanowar Elves");
    // A stolen one counts for its controller, a lent one doesn't.
    g.objects[theirs.0 as usize].controller = 0;
    let lent = put(&mut g, 0, "Memnite");
    g.objects[lent.0 as usize].controller = 3;
    let angel = hand(&mut g, 0, "Angelic Aberration");
    act(&mut g, Action::Cast(angel));
    pass_until(&mut g, |g| asked(g).is_some());
    assert_eq!(asked(&g), Some((W4cNfill1Ask::SacrificeSmall, 0)));
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![elves, turtle, memnite, theirs];
    want.sort();
    assert_eq!(offered, want, "not the Bears, nor the 4/4 itself");
    assert!(can(&g, Action::No));
    act(&mut g, Action::Pick(memnite));
    assert_eq!(
        zone(&g, memnite),
        Zone::Battlefield,
        "all at once, after the last choice"
    );
    act(&mut g, Action::Pick(theirs));
    assert_eq!(picks(&g).len(), 2);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, memnite), Zone::Graveyard);
    assert!(g.players[2].graveyard.contains(&theirs), "its owner's graveyard");
    assert!([elves, turtle, bears, angel, lent]
        .iter()
        .all(|&x| zone(&g, x) == Zone::Battlefield));
    let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(made.len(), 2, "as many as were sacrificed");
    for x in made {
        assert_eq!((g.power(x), g.toughness(x)), (4, 4));
        assert!(g.keywords(x).has(Keywords::FLYING) && g.keywords(x).has(Keywords::VIGILANCE));
        assert!(!g.colors_of(x).iter().any(|&c| c));
    }
    assert!(!g.colors_of(angel).iter().any(|&c| c), "devoid");
}

/// CR 800.4a: what a player who leaves owns leaves with them, chosen already or not.
#[test]
fn angelic_aberration_forgets_creatures_whose_owner_leaves_during_the_choice() {
    let mut g = multi(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let memnite = put(&mut g, 0, "Memnite");
    let stolen = [put(&mut g, 2, "Llanowar Elves"), put(&mut g, 2, "Memnite")];
    for x in stolen {
        g.objects[x.0 as usize].controller = 0;
    }
    let angel = hand(&mut g, 0, "Angelic Aberration");
    act(&mut g, Action::Cast(angel));
    pass_until(&mut g, |g| asked(g).is_some());
    assert_eq!(picks(&g).len(), 4);
    act(&mut g, Action::Pick(stolen[0]));
    g.concede(2);
    assert_eq!(asked(&g), Some((W4cNfill1Ask::SacrificeSmall, 0)));
    assert_eq!(picks(&g), [elves, memnite], "seat 2's other one has left too");
    act(&mut g, Action::Pick(elves));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(zone(&g, memnite), Zone::Battlefield);
    assert!(stolen.iter().all(|&x| zone(&g, x) == Zone::Left));
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 1);
}

#[test]
fn angelic_aberration_counts_a_stars_worth_and_may_take_none() {
    let mut g = game_n(2);
    for name in ["Grizzly Bears", "Lightning Bolt", "Divination"] {
        graveyard(&mut g, 1, name);
    }
    let goyf = put(&mut g, 0, "Tarmogoyf"); // 3/4 by its own ability
    let elves = put(&mut g, 0, "Llanowar Elves");
    let angel = hand(&mut g, 0, "Angelic Aberration");
    act(&mut g, Action::Cast(angel));
    pass_until(&mut g, |g| asked(g).is_some());
    assert_eq!(picks(&g), [elves]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert!([goyf, elves].iter().all(|&x| zone(&g, x) == Zone::Battlefield));
    assert!(!g.permanents(0).any(|x| g.is_token(x)));
    // Nothing to choose from: no question.
    let mut g = game_n(2);
    let angel = hand(&mut g, 0, "Angelic Aberration");
    act(&mut g, Action::Cast(angel));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

/// Ruling (2024-06-07): "A spell cast using flashback will always be exiled afterward, whether it
/// resolves, is countered, or leaves the stack in some other way."
#[test]
fn wreck_and_rebuild_has_its_mode_chosen_both_times() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let ring = put(&mut g, q, "Sol Ring");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let bears = put(&mut g, q, "Grizzly Bears");
        let wreck = hand(&mut g, 0, "Wreck and Rebuild");
        act(&mut g, Action::CastModal(wreck, 0));
        let t = object_targets(&g);
        assert!(t.contains(&ring) && t.contains(&anthem) && !t.contains(&bears));
        run(&mut g, pick(vec![obj(ring)]));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!(zone(&g, wreck), Zone::Graveyard);
        assert_eq!(tapped_lands(&g, 0), 3);
        // Its second mode, with flashback.
        assert!(can(&g, Action::CastModal(wreck, 0)) && can(&g, Action::CastModal(wreck, 1)));
        assert!(!can(&g, Action::CastFlashback(wreck)), "not without a mode");
        let tower = graveyard(&mut g, 0, "Command Tower"); // it needn't be a milled card
        let theirs = graveyard(&mut g, q, "Forest");
        let library = g.players[0].library.len();
        act(&mut g, Action::CastModal(wreck, 1));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered = g.legal_actions();
            Action::Pick(tower)
        });
        assert_eq!(
            tapped_lands(&g, 0),
            3 + 5 + 1,
            "{{3}}{{R}}{{G}}, and the land enters tapped"
        );
        assert_eq!(g.players[0].library.len(), library - 5);
        assert!(offered.contains(&Action::No), "you may");
        assert!(!offered.contains(&Action::Pick(theirs)), "only your graveyard");
        assert_eq!(zone(&g, tower), Zone::Battlefield);
        assert!(g.obj(tower).tapped);
        assert_eq!(zone(&g, wreck), Zone::Exile);
        assert!(!can(&g, Action::CastModal(wreck, 0)));
    }
}

#[test]
fn wreck_and_rebuild_may_leave_the_lands_in_the_graveyard() {
    let mut g = game_n(4);
    let tower = graveyard(&mut g, 0, "Command Tower");
    let lands = g.permanents(0).count();
    let wreck = hand(&mut g, 0, "Wreck and Rebuild");
    act(&mut g, Action::CastModal(wreck, 1));
    run(&mut g, |_| Action::No);
    assert_eq!(g.permanents(0).count(), lands);
    assert_eq!(zone(&g, tower), Zone::Graveyard);
}

/// Whether The Pandorica's controller is asked if it untaps.
fn asked_to_untap(g: &Game) -> bool {
    matches!(
        g.decision,
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cControlPick(W4cControlAsk::UntapSource),
            ..
        })
    )
}

/// Seat 0's Pandorica sends `x` away.
fn seal(g: &mut Game, x: ObjId) -> ObjId {
    let box_ = put(g, 0, "The Pandorica");
    act(g, Action::Activate(box_, 0));
    run(g, pick(vec![obj(x)]));
    assert!(g.phased_out_now(x) && g.obj(box_).tapped);
    box_
}

#[test]
fn the_pandorica_keeps_a_permanent_away_while_it_stays_tapped() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let clamp = put(&mut g, 2, "Skullclamp");
    let zcc = g.obj(angel).zcc;
    g.objects[clamp.0 as usize].attached_to = Some((angel, zcc));
    g.objects[angel.0 as usize].tapped = true;
    let land = named(&g, 2, "Plains")[0];
    let box_ = put(&mut g, 0, "The Pandorica");
    act(&mut g, Action::Activate(box_, 0));
    let t = object_targets(&g);
    assert!(t.contains(&angel) && t.contains(&clamp) && !t.contains(&land) && !t.contains(&box_));
    run(&mut g, pick(vec![obj(angel)]));
    assert!(
        g.phased_out_now(angel) && g.phased_out_now(clamp),
        "what's attached goes with it"
    );
    assert!(!g.obj(angel).tapped, "it untapped first");
    // Its controller's untap steps don't bring it back.
    turn_of(&mut g, 5, 2);
    assert!(g.phased_out_now(angel) && g.phased_out_now(clamp));
    let mut asks = 0;
    turn_with(&mut g, 7, 0, |g| {
        asks += asked_to_untap(g) as usize;
        no_or_first(g)
    });
    assert_eq!(asks, 1);
    assert!(g.obj(box_).tapped && !can(&g, Action::Activate(box_, 0)));
    turn_of(&mut g, 9, 2);
    assert!(g.phased_out_now(angel));
    turn_with(&mut g, 11, 0, yes_or_first);
    assert!(!g.obj(box_).tapped);
    assert!(
        !g.phased_out_now(angel) && !g.phased_out_now(clamp),
        "in seat 0's upkeep"
    );
    assert_eq!(
        (g.obj(angel).zcc, g.obj(angel).controller),
        (zcc, 2),
        "the same object"
    );
    assert_eq!(g.obj(clamp).attached_to, Some((angel, zcc)));
    // Only as a sorcery.
    assert!(can(&g, Action::Activate(box_, 0)));
    turn_of(&mut g, 12, 1);
    act(&mut g, Action::PassPriority);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::Activate(box_, 0)));
}

#[test]
fn the_pandoricas_trigger_uses_the_stack_when_it_untaps_or_leaves() {
    for spell in ["Dramatic Reversal", "Disenchant", "Into the Roil"] {
        supported(spell);
        let mut g = game_n(4);
        let angel = put(&mut g, 2, "Serra Angel");
        let box_ = seal(&mut g, angel);
        untap_basics(&mut g);
        let s = hand(&mut g, 0, spell);
        act(&mut g, Action::Cast(s));
        if let Pending::ChooseTarget(_) = g.pending {
            act(&mut g, Action::Target(obj(box_)));
        }
        pass_until(&mut g, |g| !g.items.iter().any(|i| i.source == s));
        assert!(g.phased_out_now(angel), "not before the trigger resolves");
        assert_eq!(g.items.iter().filter(|i| i.source == box_).count(), 1);
        settle(&mut g);
        assert!(!g.phased_out_now(angel));
        assert_eq!(g.obj(angel).controller, 2);
    }
}

/// A copy that leaves is its own card again, but what it had triggers (CR 603.10a).
#[test]
fn a_copy_of_the_pandorica_brings_the_permanent_back_as_it_leaves() {
    let mut g = game_n(4);
    let original = put(&mut g, 1, "The Pandorica");
    let angel = put(&mut g, 2, "Serra Angel");
    let steel = hand(&mut g, 0, "Sculpting Steel");
    act(&mut g, Action::Cast(steel));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let copy = Action::Pick(original);
        if l.contains(&copy) {
            copy
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(steel).name, "The Pandorica");
    act(&mut g, Action::Activate(steel, 0));
    run(&mut g, pick(vec![obj(angel)]));
    assert!(g.phased_out_now(angel) && g.obj(steel).tapped);
    zap(&mut g, "Disenchant", steel, first);
    assert_eq!(g.def_of(steel).name, "Sculpting Steel");
    assert_eq!(zone(&g, steel), Zone::Graveyard);
    assert!(!g.phased_out_now(angel), "at once, not in seat 2's untap step");
    assert_eq!((g.turn, g.obj(angel).controller), (3, 2));
}

/// CR 800.4d: a trigger that a player who left would control isn't put on the stack. "It can't phase in
/// for as long as The Pandorica remains tapped" goes on: another player owns it.
#[test]
fn the_pandorica_goes_on_holding_when_the_player_who_used_it_leaves() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let box_ = put(&mut g, 1, "The Pandorica");
    g.objects[box_.0 as usize].controller = 0;
    act(&mut g, Action::Activate(box_, 0));
    run(&mut g, pick(vec![obj(angel)]));
    assert!(g.phased_out_now(angel) && g.obj(box_).tapped);
    g.concede(0);
    assert_eq!((zone(&g, box_), g.obj(box_).controller), (Zone::Battlefield, 1));
    assert!(g.obj(box_).tapped);
    turn_with(&mut g, 4, 1, no_or_first);
    turn_with(&mut g, 5, 2, no_or_first);
    assert!(g.obj(box_).tapped && g.phased_out_now(angel), "still held");
    turn_with(&mut g, 7, 1, yes_or_first);
    assert!(!g.obj(box_).tapped);
    assert!(g.phased_out_now(angel), "nobody's trigger");
    turn_of(&mut g, 8, 2);
    assert!(!g.phased_out_now(angel), "as any phased-out permanent");
}

/// "For as long as The Pandorica remains tapped" does nothing if it's untapped already (CR 611.2b): the
/// permanent phases in as usual, before its controller's untap step (CR 702.26a), stolen or not.
#[test]
fn the_pandorica_untapped_in_response_holds_nothing_back() {
    let mut g = game_n(4);
    let angel = put(&mut g, 3, "Serra Angel");
    g.objects[angel.0 as usize].controller = 1;
    let box_ = put(&mut g, 0, "The Pandorica");
    act(&mut g, Action::Activate(box_, 0));
    act(&mut g, Action::Target(obj(angel)));
    let s = hand(&mut g, 0, "Dramatic Reversal");
    act(&mut g, Action::Cast(s));
    settle(&mut g);
    assert!(!g.obj(box_).tapped && g.phased_out_now(angel));
    turn_of(&mut g, 4, 1);
    assert!(!g.phased_out_now(angel), "its controller's next untap step");
    assert_eq!(g.obj(angel).controller, 1);
}

/// Seat 0 casts Murder at `x`; how many cards each seat's hand changed by.
fn drawn_as_it_dies(g: &mut Game, x: ObjId) -> Vec<isize> {
    let before = hands(g);
    zap(g, "Murder", x, first);
    assert_ne!(zone(g, x), Zone::Battlefield);
    (0..before.len())
        .map(|p| hands(g)[p] as isize - before[p] as isize)
        .collect()
}

/// Rulings (2024-03-08): "Normally, a creature’s base power is the power printed on the card [...]. If an
/// effect modifies a creature’s power without setting it, that is not included when determining its base
/// power."
#[test]
fn jason_bright_draws_for_zombies_and_mutants_with_changed_power() {
    let mut g = game_n(4);
    let jason = put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let plain = put(&mut g, 0, "Gravecrawler");
    let grown = put(&mut g, 0, "Gravecrawler");
    plus(&mut g, grown, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, bears, 1);
    let theirs = put(&mut g, 2, "Gravecrawler");
    plus(&mut g, theirs, 1);
    let stolen = put(&mut g, 2, "Gravecrawler");
    plus(&mut g, stolen, 1);
    g.objects[stolen.0 as usize].controller = 0;
    supported("Murder");
    assert_eq!(
        drawn_as_it_dies(&mut g, plain),
        [0, 0, 0, 0],
        "2 is its base power"
    );
    assert_eq!(drawn_as_it_dies(&mut g, grown), [1, 0, 0, 0]);
    assert_eq!(
        drawn_as_it_dies(&mut g, bears),
        [0, 0, 0, 0],
        "neither a Zombie nor a Mutant"
    );
    assert_eq!(drawn_as_it_dies(&mut g, theirs), [0, 0, 0, 0], "not yours");
    assert_eq!(
        drawn_as_it_dies(&mut g, stolen),
        [1, 0, 0, 0],
        "yours when it died"
    );
    // Itself: a Zombie Mutant, once.
    plus(&mut g, jason, 1);
    assert_eq!(drawn_as_it_dies(&mut g, jason), [1, 0, 0, 0]);
}

/// Ruling (2024-03-08): "If a creature has a characteristic-defining ability that sets its power,
/// indicated with a * [...], that ability is taken into account when determining its base power."
#[test]
fn jason_bright_doesnt_draw_for_a_zombie_whose_star_made_its_power() {
    let mut g = game_n(2);
    put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let star = put(&mut g, 0, "Soulless One");
    supported("Soulless One");
    assert!(g.power(star) > 0, "worth something");
    assert_eq!(drawn_as_it_dies(&mut g, star), [0, 0]);
    let star = put(&mut g, 0, "Soulless One");
    plus(&mut g, star, 1);
    assert_eq!(drawn_as_it_dies(&mut g, star), [1, 0]);
}

#[test]
fn jason_bright_sacrifices_a_creature_for_a_counter_and_flying() {
    let mut g = game_n(4);
    let jason = put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let zombie = put(&mut g, 0, "Gravecrawler");
    plus(&mut g, zombie, 1);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let before = hands(&g);
    assert!(!can(&g, Action::ActivateWith(jason, 0, theirs)));
    act(&mut g, Action::ActivateWith(jason, 0, zombie));
    assert!(!object_targets(&g).contains(&theirs), "a creature you control");
    run(&mut g, pick(vec![obj(jason)]));
    assert_eq!(zone(&g, zombie), Zone::Graveyard);
    assert_eq!(hands(&g), [before[0] + 1, before[1], before[2], before[3]]);
    assert_eq!((g.power(jason), g.toughness(jason)), (3, 4));
    assert!(g.keywords(jason).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(jason).has(Keywords::FLYING));
    assert_eq!(g.power(jason), 3);
}

/// Seat 0's Cleric, Rogue and Wizard.
fn three_of_a_party(g: &mut Game) -> [ObjId; 3] {
    [
        "Adept Watershaper",
        "Tetsuko Umezawa, Fugitive",
        "Clinquant Skymage",
    ]
    .map(|name| {
        supported(name);
        put(g, 0, name)
    })
}

/// Rulings (2020-09-25): "Each creature you control can be counted for only one of those checks."; "if
/// you control a Cleric and a Cleric Wizard, the number of creatures in your party is two"; "that number
/// is counted as the ability resolves. If that creature is still on the battlefield when the ability
/// resolves, it'll be counted if appropriate."
#[test]
fn squad_commander_makes_a_kor_warrior_for_each_creature_in_your_party() {
    let mut g = game_n(4);
    put(&mut g, 2, "Tetsuko Umezawa, Fugitive"); // another player's Rogue
    cast(&mut g, "Squad Commander", first);
    let made = tokens(&g, 0, "Kor Warrior");
    assert_eq!(made.len(), 1, "itself");
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    assert_eq!(g.colors_of(made[0]), [true, false, false, false, false]);
    assert!(g.has_subtype(made[0], "Kor") && g.has_subtype(made[0], "Warrior"));
    let mut g = game_n(4);
    put(&mut g, 0, "Adept Watershaper"); // a Cleric
    let both = put(&mut g, 0, "Clinquant Skymage");
    g.objects[both.0 as usize].extra_subtypes.push("Cleric");
    put(&mut g, 0, "Elvish Warrior"); // a second Warrior adds nothing
    cast(&mut g, "Squad Commander", first);
    assert_eq!(tokens(&g, 0, "Kor Warrior").len(), 3);
}

/// Rulings (2020-09-25): it "affects only creatures you control at the time it resolves"; "the affected
/// creatures won't lose +1/+0 or indestructible if you no longer have a full party".
#[test]
fn squad_commander_strengthens_your_creatures_with_a_full_party() {
    let mut g = game_n(4);
    let squad = put(&mut g, 0, "Squad Commander");
    let [cleric, _, wizard] = three_of_a_party(&mut g);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    drive(&mut g, Step::BeginCombat, first);
    for (x, power) in [(squad, 4), (cleric, 4), (wizard, 2)] {
        assert_eq!(g.power(x), power);
        assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE));
    }
    assert!(g.power(theirs) == 2 && !g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    let late = put(&mut g, 0, "Grizzly Bears");
    g.objects[wizard.0 as usize].controller = 2;
    assert_eq!((g.power(cleric), g.power(late)), (4, 2));
    // Not on another player's turn, and only until end of turn.
    drive(&mut g, Step::Main2, first);
    turn_of(&mut g, 4, 1);
    g.objects[wizard.0 as usize].controller = 0;
    drive(&mut g, Step::BeginCombat, first);
    assert_eq!(g.power(cleric), 3);
    assert!(!g.keywords(cleric).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn squad_commander_needs_the_full_party_twice() {
    // Three of the four: nothing triggers.
    let mut g = game_n(4);
    put(&mut g, 0, "Squad Commander");
    let [_, _, wizard] = three_of_a_party(&mut g);
    g.objects[wizard.0 as usize].controller = 2;
    act(&mut g, Action::PassPriority);
    while g.step == Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.step == Step::BeginCombat && g.items.is_empty());
    // Lost before it resolves: no effect (CR 603.4).
    let mut g = game_n(4);
    let squad = put(&mut g, 0, "Squad Commander");
    let [_, _, wizard] = three_of_a_party(&mut g);
    pass_until(&mut g, |g| g.step == Step::BeginCombat && !g.items.is_empty());
    g.objects[wizard.0 as usize].controller = 2;
    settle(&mut g);
    assert_eq!(g.power(squad), 3);
}

/// Seat 0's Ultron attacks seat 2 with `card` to discard; `pays` for the Robot or not. (Hand sizes,
/// the Robots made, how often seat 0 was asked to pay.)
fn ultron_attacks(card: &str, pays: bool) -> (Game, ObjId, usize) {
    let mut g = multi(4);
    let ultron = put(&mut g, 0, "Ultron, Unlimited");
    let junk = hand(&mut g, 0, card);
    let mut asks = 0;
    attack(&mut g, &[(ultron, 2)], |g| {
        let l = g.legal_actions();
        let yes = if pays { Action::Yes } else { Action::No };
        if l.contains(&Action::Yes) {
            asks += 1;
            assert_eq!(g.pending, Pending::Decide(0), "Ultron's controller");
            return yes;
        }
        *l.iter()
            .find(|a| **a == Action::Discard(junk) || **a == Action::Pick(junk))
            .unwrap_or(&l[0])
    });
    assert_eq!(zone(&g, junk), Zone::Graveyard);
    assert_eq!(hands(&g), [1, 0, 0, 0], "one drawn, one discarded");
    (g, ultron, asks)
}

/// CR 701.50a: draw a card, then discard a card; a nonland card puts a +1/+1 counter on it. The card
/// has no rulings.
#[test]
fn ultron_connives_as_he_attacks_and_may_build_a_robot() {
    let (g, ultron, asks) = ultron_attacks("Grizzly Bears", true);
    assert_eq!(asks, 1);
    assert_eq!((g.power(ultron), g.toughness(ultron)), (3, 3));
    let made = tokens(&g, 0, "Robot Villain");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    assert!(g.types_of(made[0]).artifact && g.types_of(made[0]).creature);
    assert!(!g.colors_of(made[0]).iter().any(|&c| c));
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}}");
    // Declined: a land discarded gives no counter, and nothing is paid or made.
    let (g, ultron, asks) = ultron_attacks("Island", false);
    assert_eq!(asks, 1);
    assert_eq!(g.power(ultron), 2);
    assert!(tokens(&g, 0, "Robot Villain").is_empty());
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn ultron_sees_every_creature_you_control_connive_and_nobody_elses() {
    supported("A.I.M. Scientists");
    let mut g = game_n(4);
    put(&mut g, 0, "Ultron, Unlimited");
    cast(&mut g, "A.I.M. Scientists", yes_or_first);
    assert_eq!(
        tokens(&g, 0, "Robot Villain").len(),
        1,
        "another creature of yours"
    );
    // Seat 2's own creature connives: seat 0 gets nothing.
    turn_of(&mut g, 5, 2);
    let theirs = hand(&mut g, 2, "A.I.M. Scientists");
    cast_with(&mut g, theirs, yes_or_first);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Robot Villain").len(), usize::from(p == 0));
    }
}

/// Seat 0 casts `spell`, its targets being `at`; how many cards each seat's hand changed by.
fn drawn_by(g: &mut Game, spell: &str, at: &[ObjId]) -> Vec<isize> {
    supported(spell);
    untap_basics(g);
    let before = hands(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    let mut left = at.to_vec();
    run(g, move |g| {
        let l = g.legal_actions();
        let next = left.iter().position(|&x| l.contains(&Action::Target(obj(x))));
        next.map_or(l[0], |i| Action::Target(obj(left.remove(i))))
    });
    assert_eq!(zone(g, s), Zone::Graveyard);
    (0..before.len())
        .map(|p| hands(g)[p] as isize - before[p] as isize)
        .collect()
}

/// CR 603.10a, 704.3: creatures that die together each look back to when all of them, and Jason Bright,
/// were still there, whichever the engine moves first.
#[test]
fn jason_bright_sees_creatures_die_together_with_him_and_their_lord() {
    // Destroyed by one effect, by one for each target, and by state-based actions.
    for spell in ["Damnation", "Hex", "Blasphemous Act"] {
        // Jason first, then two with counters and a plain one.
        let mut g = game_n(4);
        let jason = put(&mut g, 0, "Jason Bright, Glowing Prophet");
        let grown = [put(&mut g, 0, "Gravecrawler"), put(&mut g, 0, "Gravecrawler")];
        for x in grown {
            plus(&mut g, x, 1);
        }
        let plain = put(&mut g, 0, "Gravecrawler");
        let theirs = [put(&mut g, 2, "Gravecrawler"), put(&mut g, 2, "Grizzly Bears")];
        plus(&mut g, theirs[0], 1);
        let all = [jason, grown[0], grown[1], plain, theirs[0], theirs[1]];
        assert_eq!(drawn_by(&mut g, spell, &all), [2, 0, 0, 0], "{spell}");
        assert!(all.iter().all(|&x| zone(&g, x) == Zone::Graveyard), "{spell}");
        // The lord first: a plain Gravecrawler and Jason had +1/+1 from it, itself nothing.
        let mut g = game_n(4);
        let lord = put(&mut g, 0, "Lord of the Undead");
        let crawler = put(&mut g, 0, "Gravecrawler");
        let jason = put(&mut g, 0, "Jason Bright, Glowing Prophet");
        let others: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let mut all = vec![lord, crawler, jason];
        all.extend(&others);
        assert_eq!(drawn_by(&mut g, spell, &all), [2, 0, 0, 0], "{spell}");
        assert!(all.iter().all(|&x| zone(&g, x) == Zone::Graveyard), "{spell}");
    }
}

/// What dies later is looked at anew: not as it was when something else died.
#[test]
fn jason_bright_forgets_a_lord_that_died_before() {
    let mut g = game_n(2);
    put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let lord = put(&mut g, 0, "Lord of the Undead");
    let crawler = put(&mut g, 0, "Gravecrawler");
    assert_eq!(g.power(crawler), 3);
    assert_eq!(drawn_as_it_dies(&mut g, lord), [0, 0]);
    assert_eq!(drawn_as_it_dies(&mut g, crawler), [0, 0]);
    // With the lord still there, and with an Equipment.
    put(&mut g, 0, "Lord of the Undead");
    let crawler = put(&mut g, 0, "Gravecrawler");
    assert_eq!(drawn_as_it_dies(&mut g, crawler), [1, 0]);
    let mut g = game_n(2);
    put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let crawler = put(&mut g, 0, "Gravecrawler");
    let axe = put(&mut g, 0, "Bonesplitter");
    let zcc = g.obj(crawler).zcc;
    g.objects[axe.0 as usize].attached_to = Some((crawler, zcc));
    assert_eq!(g.power(crawler), 4);
    assert_eq!(drawn_as_it_dies(&mut g, crawler), [1, 0]);
}

/// The same for a copy of him, which is its own card again once it has died.
#[test]
fn a_copy_of_jason_bright_sees_creatures_die_together_with_it() {
    let mut g = game_n(4);
    let jason = put(&mut g, 2, "Jason Bright, Glowing Prophet");
    let meta = hand(&mut g, 0, "Phyrexian Metamorph");
    act(&mut g, Action::Cast(meta));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let copy = Action::Pick(jason);
        if l.contains(&copy) {
            copy
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(meta).name, "Jason Bright, Glowing Prophet");
    let mut zombies: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Gravecrawler")).collect();
    for &x in &zombies {
        plus(&mut g, x, 1);
    }
    plus(&mut g, meta, 1);
    // Two before it and two after, and itself.
    let last = zombies.split_off(2);
    let mut order = zombies;
    order.push(meta);
    order.extend(last);
    order.push(jason);
    assert_eq!(drawn_by(&mut g, "Hex", &order), [5, 0, 0, 0]);
    assert_eq!(g.def_of(meta).name, "Phyrexian Metamorph");
}

/// Angelic Aberration's creatures are sacrificed together too.
#[test]
fn jason_bright_sees_a_lord_sacrificed_together_with_a_zombie() {
    let mut g = game_n(4);
    put(&mut g, 0, "Jason Bright, Glowing Prophet");
    let lord = put(&mut g, 0, "Undead Warchief"); // 1/1, and +2/+1 for each Zombie of yours
    let crawler = put(&mut g, 0, "Gravecrawler");
    assert_eq!((g.power(lord), g.power(crawler)), (3, 4));
    let before = hands(&g)[0];
    let angel = hand(&mut g, 0, "Angelic Aberration");
    act(&mut g, Action::Cast(angel));
    pass_until(&mut g, |g| asked(g).is_some());
    act(&mut g, Action::Pick(lord));
    act(&mut g, Action::Pick(crawler));
    settle(&mut g);
    assert_eq!(zone(&g, crawler), Zone::Graveyard);
    assert_eq!(hands(&g)[0], before + 2);
}

/// CR 608.2c: the modes of a spell are followed in order, so the Equipment has left before the Zombie
/// that carried it dies.
#[test]
fn jason_bright_sees_the_modes_of_a_spell_one_after_another() {
    supported("Casualties of War");
    // "Destroy target creature" alone, then after "destroy target artifact".
    for (modes, drawn) in [(0b10, 1), (0b11, 0)] {
        let mut g = game_n(4);
        put(&mut g, 0, "Jason Bright, Glowing Prophet");
        let crawler = put(&mut g, 0, "Gravecrawler");
        let axe = put(&mut g, 0, "Bonesplitter");
        let zcc = g.obj(crawler).zcc;
        g.objects[axe.0 as usize].attached_to = Some((crawler, zcc));
        let before = hands(&g)[0];
        let war = hand(&mut g, 0, "Casualties of War");
        act(&mut g, Action::CastModal(war, modes - 1)); // each set of modes is one
        if modes == 0b11 {
            act(&mut g, Action::Target(obj(axe)));
        }
        act(&mut g, Action::Target(obj(crawler)));
        settle(&mut g);
        assert_eq!(zone(&g, crawler), Zone::Graveyard);
        assert_eq!(zone(&g, axe) == Zone::Graveyard, modes == 0b11);
        assert_eq!(hands(&g)[0], before + drawn);
    }
}

/// CR 608.2e: each player chooses in turn, then all of them sacrifice at once.
#[test]
fn jason_bright_sees_each_player_sacrifice_at_once() {
    supported("Fleshbag Marauder");
    // The player with Jason sacrifices next after the lord's, or last.
    for q in [1, 3] {
        let mut g = game_n(4);
        let lord = put(&mut g, 0, "Lord of the Undead"); // every other Zombie, anyone's
        put(&mut g, 2, "Grizzly Bears");
        put(&mut g, q, "Jason Bright, Glowing Prophet");
        let crawler = put(&mut g, q, "Gravecrawler");
        assert_eq!(g.power(crawler), 3);
        let before = hands(&g);
        cast(&mut g, "Fleshbag Marauder", |g| {
            let l = g.legal_actions();
            let mut want = [lord, crawler].map(Action::Pick).into_iter();
            want.find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(zone(&g, lord), Zone::Graveyard);
        assert_eq!(zone(&g, crawler), Zone::Graveyard);
        for p in 0..4 {
            assert_eq!(hands(&g)[p], before[p] + usize::from(p == q), "seat {p}");
        }
    }
}
