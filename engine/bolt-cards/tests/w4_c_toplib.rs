//! Push 4 core, lane toplib: cards that search or use the top of the library. Scripts in
//! src/scripts/w4_c_toplib.rs, engine in bolt-core/src/game/w4c_toplib.rs. Helpers from
//! handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![at(c)]));
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Seat `p` activates ability `n` of `id` (any answers: the first legal one) and it resolves.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// Passes to the declare attackers step and attacks seat `q`; the attack triggers wait on the stack.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the declare blockers step and blocks `(blocker, attacker)`.
fn block(g: &mut Game, blocks: &[(ObjId, ObjId)]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100, "nobody blocks: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &(blocker, attacker) in blocks {
        act(g, Action::Block { blocker, attacker });
    }
    act(g, Action::FinishBlocks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Passes until seat `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// The cards offered by this lane's question, if it is being asked.
fn offered(g: &Game) -> Option<Vec<ObjId>> {
    let Some(Decision::LookPick { .. }) = g.decision else {
        return None;
    };
    Some(picks(g))
}

fn picks(g: &Game) -> Vec<ObjId> {
    let legal = g.legal_actions().into_iter();
    let mut v: Vec<ObjId> = legal
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort();
    v
}

/// Picks the first of `want` that's offered, otherwise `No` (or the first legal answer).
fn take(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// `e` is attached to `c`.
fn wear(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = o(g, c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

#[test]
fn every_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_TOPLIB_SCRIPTED {
        supported(name);
    }
}

// ----- Mayael the Anima -----

#[test]
fn mayael_puts_a_creature_with_power_5_onto_the_battlefield() {
    let mut g = game2();
    let mayael = put(&mut g, 0, "Mayael the Anima");
    let sixth = library(&mut g, 0, "Colossal Dreadmaw");
    let small = library(&mut g, 0, "Grizzly Bears");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let big = library(&mut g, 0, "Colossal Dreadmaw");
    let wurm = library(&mut g, 0, "Wurmcoil Engine");
    let elf = library(&mut g, 0, "Llanowar Elves");
    let mut asked = 0;
    let mut answer = take(vec![big]);
    activate(&mut g, mayael, 0, |g| {
        if let Some(v) = offered(g) {
            asked += 1;
            assert_eq!(v, sorted(vec![big, wurm]), "not the sixth card");
            assert!(g.legal_actions().contains(&Action::No), "you may");
        }
        answer(g)
    });
    assert_eq!(asked, 1, "one creature card");
    assert_eq!(zone(&g, big), Zone::Battlefield);
    assert_eq!(
        g.players[0].library.last(),
        Some(&sixth),
        "the others left the top"
    );
    let bottom = sorted(g.players[0].library[..4].to_vec());
    assert_eq!(bottom, sorted(vec![small, bolt, wurm, elf]));
}

#[test]
fn mayael_may_take_nothing_and_still_shows_the_cards() {
    let mut g = game2();
    let mayael = put(&mut g, 0, "Mayael the Anima");
    let top: Vec<ObjId> = (0..5).map(|_| library(&mut g, 0, "Grizzly Bears")).collect();
    let mut asked = 0;
    activate(&mut g, mayael, 0, |g| {
        if let Some(v) = offered(g) {
            asked += 1;
            assert!(v.is_empty(), "power 2");
        }
        no_or_first(g)
    });
    assert_eq!(asked, 1);
    assert_eq!(sorted(g.players[0].library[..5].to_vec()), sorted(top));
}

// ----- Nazahn, Revered Bladesmith -----

#[test]
fn nazahn_puts_the_hammer_onto_the_battlefield_and_other_equipment_into_hand() {
    for hammer in [true, false] {
        let mut g = game2();
        let h = library(&mut g, 0, "Hammer of Nazahn");
        let boots = library(&mut g, 0, "Swiftfoot Boots");
        library(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Nazahn, Revered Bladesmith");
        let mut seen = Vec::new();
        let want = if hammer { h } else { boots };
        let mut answer = take(vec![want]);
        cast_with(&mut g, c, |g| {
            if matches!(g.decision, Some(Decision::Search { .. })) {
                seen = picks(g);
            }
            answer(g)
        });
        assert_eq!(seen, sorted(vec![h, boots]), "Equipment cards only");
        let expected = if hammer {
            (Zone::Battlefield, Zone::Library)
        } else {
            (Zone::Library, Zone::Hand)
        };
        assert_eq!((zone(&g, h), zone(&g, boots)), expected);
    }
}

#[test]
fn nazahn_taps_a_creature_of_the_player_the_equipped_creature_attacks() {
    let mut g = multi(4);
    put(&mut g, 0, "Nazahn, Revered Bladesmith");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    wear(&mut g, boots, bear);
    let theirs: Vec<Vec<ObjId>> = (1..4)
        .map(|q| (0..2).map(|_| put(&mut g, q, "Grizzly Bears")).collect())
        .collect();
    declare(&mut g, &[bear], 2);
    assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
    assert_eq!(sorted(object_targets(&g)), sorted(theirs[1].clone()));
    act(&mut g, Action::Target(at(theirs[1][1])));
    run(&mut g, yes_or_first);
    let tapped: Vec<bool> = theirs.iter().flatten().map(|&c| o(&g, c).tapped).collect();
    assert_eq!(tapped, [false, false, false, true, false, false]);
}

#[test]
fn nazahn_taps_nothing_for_a_creature_without_equipment() {
    let mut g = multi(4);
    put(&mut g, 0, "Nazahn, Revered Bladesmith");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    declare(&mut g, &[bear], 2);
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert!(!o(&g, theirs).tapped);
}

// ----- Strata Scythe -----

#[test]
fn strata_scythe_counts_everyones_lands_with_the_exiled_name() {
    let mut g = game_n(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let swamp = library(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Strata Scythe");
    cast_with(&mut g, c, take(vec![swamp]));
    assert_eq!((zone(&g, c), zone(&g, swamp)), (Zone::Battlefield, Zone::Exile));
    assert_eq!(pt(&g, bear), (2, 2), "not attached");
    wear(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (22, 22), "five Swamps for each of four players");
    put(&mut g, 3, "Swamp");
    put(&mut g, 3, "Island");
    assert_eq!(pt(&g, bear), (23, 23));
}

#[test]
fn strata_scythe_with_nothing_exiled_gives_nothing() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Strata Scythe");
    cast_with(&mut g, c, no_or_first);
    wear(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (2, 2));
}

// ----- Saheeli's Directive -----

#[test]
fn saheelis_directive_puts_cheap_artifacts_onto_the_battlefield_and_bins_the_rest() {
    let mut g = game2();
    let fifth = library(&mut g, 0, "Sol Ring");
    let ring = library(&mut g, 0, "Sol Ring");
    let solemn = library(&mut g, 0, "Solemn Simulacrum");
    let wurm = library(&mut g, 0, "Wurmcoil Engine");
    let bear = library(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Saheeli's Directive");
    let mut shown = Vec::new();
    let mut answer = take(vec![ring, solemn]);
    act(&mut g, Action::CastX(c, 4));
    run(&mut g, |g| {
        if let Some(v) = offered(g) {
            shown.push(v);
        }
        answer(g)
    });
    assert_eq!(shown[0], sorted(vec![ring, solemn]), "mana value 4 or less");
    let zones = [ring, solemn, wurm, bear, fifth].map(|x| zone(&g, x));
    use Zone::{Battlefield, Graveyard, Library};
    assert_eq!(zones, [Battlefield, Battlefield, Graveyard, Graveyard, Library]);
}

#[test]
fn saheelis_directive_may_leave_artifacts_to_the_graveyard() {
    let mut g = game2();
    let ring = library(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Saheeli's Directive");
    act(&mut g, Action::CastX(c, 1));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn saheelis_directive_can_be_improvised() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Ornithopter");
    let c = hand(&mut g, 0, "Saheeli's Directive");
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::CastX(c, 5)),
        "four other lands and an artifact"
    );
    assert!(!legal.contains(&Action::CastX(c, 6)));
}

// ----- Moonlight Bargain -----

fn five(g: &mut Game) -> Vec<ObjId> {
    let names = [
        "Grizzly Bears",
        "Lightning Bolt",
        "Sol Ring",
        "Forest",
        "Llanowar Elves",
    ];
    names.map(|n| library(g, 0, n)).to_vec()
}

#[test]
fn moonlight_bargain_keeps_what_is_paid_for() {
    let mut g = game2();
    let top = five(&mut g);
    let c = hand(&mut g, 0, "Moonlight Bargain");
    cast_with(&mut g, c, take(vec![top[1], top[3]]));
    let zones: Vec<Zone> = top.iter().map(|&x| zone(&g, x)).collect();
    use Zone::{Graveyard, Hand};
    assert_eq!(zones, [Graveyard, Hand, Graveyard, Hand, Graveyard]);
    assert_eq!(life(&g), [36, 40]);
}

#[test]
fn moonlight_bargain_keeps_only_what_your_life_can_pay_for() {
    for (start, kept) in [(5, 2), (2, 1), (1, 0)] {
        let mut g = game2();
        g.players[0].life = start;
        let top = five(&mut g);
        let c = hand(&mut g, 0, "Moonlight Bargain");
        let (mut paid, mut asked) = (0, 0);
        cast_with(&mut g, c, |g| match offered(g) {
            Some(v) => {
                asked += 1;
                paid += usize::from(!v.is_empty());
                v.first().map_or(Action::No, |&x| Action::Pick(x))
            }
            None => first(g),
        });
        assert!(asked >= 1, "the cards are looked at");
        assert_eq!(paid, kept, "from {start} life");
        assert_eq!(g.players[0].life, start - 2 * kept as i32);
        let hand = top.iter().filter(|&&x| zone(&g, x) == Zone::Hand);
        assert_eq!(hand.count(), kept);
    }
}

// ----- Predict -----

#[test]
fn predict_draws_two_when_the_named_card_is_milled() {
    let mut g = game2();
    for _ in 0..2 {
        library(&mut g, 0, "Forest");
    }
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Predict");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(0)));
    run(&mut g, |g| {
        let v = offered(g).expect("a name");
        assert!(
            v.iter().all(|x| !g.players[0].library.contains(x)),
            "no card of the library"
        );
        let mut names: Vec<&str> = v.iter().map(|&x| g.def_of(x).name.as_str()).collect();
        assert!(names.contains(&"Forest"), "your own library");
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "each name once");
        say(g, "Lightning Bolt")
    });
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2);
}

#[test]
fn predict_on_an_opponent_offers_only_names_you_can_see() {
    // Names: the Bolt in a graveyard (right), a Forest (wrong), or one that isn't on the list.
    for (say, drawn) in [(Some("Lightning Bolt"), 2), (Some("Forest"), 1), (None, 1)] {
        let mut g = game_n(4);
        graveyard(&mut g, 3, "Lightning Bolt");
        library(&mut g, 2, "Wurmcoil Engine");
        let top = library(&mut g, 2, "Lightning Bolt");
        let c = hand(&mut g, 0, "Predict");
        let before = g.players[0].hand.len();
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(2)));
        run(&mut g, |g| {
            let v = offered(g).expect("a name");
            assert!(v.iter().all(|&x| zone(g, x) != Zone::Library));
            let of = |x: &&ObjId| Some(g.def_of(**x).name.as_str()) == say;
            v.iter().find(of).map_or(Action::No, |&x| Action::Pick(x))
        });
        assert_eq!(zone(&g, top), Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), before - 1 + drawn, "{say:?}");
    }
}

// ----- Vault 112: Sadistic Simulation -----

#[test]
fn vault_112_stuns_a_creature_and_gives_energy() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vault 112: Sadistic Simulation");
    cast_with(&mut g, c, pick(vec![at(bear)]));
    assert!(o(&g, bear).tapped);
    assert_eq!((o(&g, bear).stun, g.players[0].energy), (1, 2));
}

#[test]
fn vault_112_gives_energy_without_a_target() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Vault 112: Sadistic Simulation");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].energy, 2);
}

/// Chapter III asks how much of three energy to pay. The library is these three cards.
fn chapter_three() -> (Game, [ObjId; 3]) {
    let mut g = game2();
    let v = put(&mut g, 0, "Vault 112: Sadistic Simulation");
    g.objects[v.0 as usize].lore = 2;
    g.players[0].energy = 3;
    g.players[0].library.clear();
    let cards = ["Forest", "Colossal Dreadmaw", "Lightning Bolt"].map(|n| library(&mut g, 0, n));
    library(&mut g, 0, "Plains"); // drawn first
    advance(&mut g, |g| g.turn == 5 && matches!(g.pending, Pending::Decide(0)));
    (g, cards)
}

#[test]
fn vault_112_plays_one_exiled_card_free() {
    for land in [false, true] {
        let (mut g, [forest, dreadmaw, bolt]) = chapter_three();
        act(&mut g, Action::Mode(3));
        assert_eq!(g.players[0].energy, 0);
        assert!(matches!(g.pending, Pending::FreeCast(0)), "{:?}", g.pending);
        for x in [forest, dreadmaw, bolt] {
            assert_eq!(zone(&g, x), Zone::Exile);
        }
        let (play, played) = if land {
            (Action::PlayLand(forest), forest)
        } else {
            (Action::Cast(dreadmaw), dreadmaw)
        };
        let legal = g.legal_actions();
        assert!(legal.contains(&play) && legal.contains(&Action::Cast(bolt)));
        act(&mut g, play);
        assert!(!matches!(g.pending, Pending::FreeCast(_)), "only one");
        settle(&mut g);
        assert_eq!(zone(&g, played), Zone::Battlefield);
        assert_eq!((zone(&g, bolt), tapped_lands(&g, 0)), (Zone::Exile, 0));
        assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
    }
}

#[test]
fn vault_112_exiles_nothing_for_no_energy() {
    let (mut g, cards) = chapter_three();
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].energy, 3);
    assert_eq!(g.players[0].library, cards, "not even shuffled");
}

// ----- Scattering Stroke -----

/// Clashes with `q`, everyone keeping their card on top.
fn clash_with(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match &g.decision {
        Some(Decision::ChooseOpponent { .. }) => Action::ChoosePlayer(q),
        _ => yes_or_first(g),
    }
}

/// Seat 0 counters its own Colossal Dreadmaw in its first main phase, clashing with these cards.
fn own_stroke(mine: &str, theirs: &str) -> Game {
    let mut g = game2();
    library(&mut g, 0, mine);
    library(&mut g, 1, theirs);
    let spell = hand(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Scattering Stroke");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(at(spell)));
    }
    run(&mut g, clash_with(1));
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    assert!(g.players[0].pool.is_empty(), "not in this main phase");
    g
}

#[test]
fn scattering_stroke_pays_back_in_the_next_main_phase_after_a_won_clash() {
    let mut g = own_stroke("Wurmcoil Engine", "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!((g.turn, g.step), (3, Step::Main2));
    act(&mut g, Action::Yes);
    run(&mut g, yes_or_first);
    assert_eq!(g.players[0].pool.len(), 6);
    assert!(g.players[0].pool.iter().all(|m| m.colorless));
    // Once only.
    turn_of(&mut g, 5, 0);
    assert!(g.players[0].pool.is_empty());
}

#[test]
fn scattering_stroke_gives_nothing_after_a_lost_clash() {
    let mut g = own_stroke("Grizzly Bears", "Wurmcoil Engine");
    advance(&mut g, |g| {
        assert!(!matches!(g.pending, Pending::Decide(_)));
        g.step == Step::Main2
    });
    assert!(g.triggered.is_empty() && g.items.is_empty());
}

#[test]
fn scattering_stroke_on_an_opponents_turn_waits_for_your_main_phase_and_may_be_declined() {
    let mut g = multi(4);
    turn_of(&mut g, 4, 1);
    library(&mut g, 0, "Wurmcoil Engine");
    library(&mut g, 3, "Grizzly Bears");
    let spell = hand(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Scattering Stroke");
    act(&mut g, Action::Cast(spell));
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(at(spell)));
    }
    run(&mut g, clash_with(3));
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    // Hands of eight are discarded down to seven on the way: only seat 0's question counts.
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(0)) && g.active == 0 && g.step == Step::Main1
    });
    assert_eq!(g.turn, 7, "not in another player's main phase");
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(g.players[0].pool.is_empty());
}

// ----- Technomancer -----

#[test]
fn technomancer_returns_artifact_creatures_up_to_mana_value_6_in_all() {
    let mut g = game2();
    let fourth = library(&mut g, 0, "Ornithopter");
    let bear = library(&mut g, 0, "Grizzly Bears");
    let overseer = library(&mut g, 0, "Steel Overseer");
    let thopter = library(&mut g, 0, "Ornithopter");
    let solemn = graveyard(&mut g, 0, "Solemn Simulacrum");
    let wurm = graveyard(&mut g, 0, "Wurmcoil Engine");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Ornithopter");
    let c = hand(&mut g, 0, "Technomancer");
    let mut shown = Vec::new();
    let mut answer = take(vec![solemn, overseer, thopter]);
    cast_with(&mut g, c, |g| {
        if let Some(v) = offered(g) {
            shown.push(v);
        }
        answer(g)
    });
    let all = sorted(vec![thopter, overseer, solemn, wurm]);
    let after_four = sorted(vec![thopter, overseer]);
    assert_eq!(shown[..3], [all, after_four, vec![thopter]]);
    for x in [solemn, overseer, thopter] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
    for x in [wurm, ring, bear, theirs] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(zone(&g, fourth), Zone::Library);
}

#[test]
fn technomancer_may_return_nothing() {
    let mut g = game2();
    let thopter = graveyard(&mut g, 0, "Ornithopter");
    let c = hand(&mut g, 0, "Technomancer");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(zone(&g, thopter), Zone::Graveyard);
    assert_eq!(g.players[0].graveyard.len(), 4, "three milled");
}

/// The names on offer in Predict's question.
fn names_offered(g: &Game) -> Vec<String> {
    let v = offered(g).expect("a name");
    v.iter().map(|&x| g.def_of(x).name.clone()).collect()
}

/// Names the first card offered with this name, or says one that isn't on the list.
fn say(g: &Game, name: &str) -> Action {
    let v = offered(g).expect("a name");
    let of = |x: &&ObjId| g.def_of(**x).name == name;
    v.iter().find(of).map_or(Action::No, |&x| Action::Pick(x))
}

/// Seat 0 casts Predict on seat `q`; its question is waiting.
fn predict(g: &mut Game, q: usize) {
    let c = hand(g, 0, "Predict");
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Player(q)));
    while offered(g).is_none() {
        act(g, Action::PassPriority);
    }
}

#[test]
fn predict_doesnt_give_away_which_card_is_on_top() {
    let mut g = game2();
    g.players[0].library.clear();
    let cards = [
        "Llanowar Elves",
        "Sol Ring",
        "Colossal Dreadmaw",
        "Ornithopter",
        "Wurmcoil Engine",
        "Lightning Bolt",
    ];
    for name in cards {
        library(&mut g, 0, name);
    }
    predict(&mut g, 0);
    let names = names_offered(&g);
    for name in cards {
        assert!(names.contains(&name.to_string()), "{name} is in your library");
    }
    let on_offer = offered(&g).expect("a name");
    assert!(on_offer.iter().all(|&x| zone(&g, x) != Zone::Library));
    g.check_invariants().expect("a consistent game");
    // In what the player imagines, any of them may be on top, and the question is the same.
    let mut tops = Vec::new();
    for seed in 0..40 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.legal_actions(), g.legal_actions());
        assert_eq!(names_offered(&h), names);
        let top = *h.players[0].library.last().expect("a card");
        tops.push(h.def_of(top).name.clone());
    }
    tops.sort();
    tops.dedup();
    assert!(tops.len() > 3, "always the same cards on top: {tops:?}");
}

#[test]
fn predict_asked_twice_makes_no_new_objects() {
    let mut g = game2();
    for name in ["Sol Ring", "Wurmcoil Engine", "Ornithopter"] {
        library(&mut g, 0, name);
    }
    predict(&mut g, 0);
    let no = Action::No;
    act(&mut g, no);
    settle(&mut g);
    let before = g.objects.len();
    predict(&mut g, 0);
    assert!(names_offered(&g).contains(&"Sol Ring".to_string()));
    assert_eq!(g.objects.len(), before + 1, "only the second Predict");
}

#[test]
fn predict_offers_names_from_every_public_zone() {
    let mut g = game_n(4);
    g.add_card(1, cid("Sol Ring"), Zone::Exile);
    let hidden = g.add_card(2, cid("Wurmcoil Engine"), Zone::Exile);
    g.objects[hidden.0 as usize].face_down = true;
    let top = library(&mut g, 2, "Sol Ring");
    let spell = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Player(3)));
    predict(&mut g, 2);
    let names = names_offered(&g);
    for name in ["Sol Ring", "Lightning Bolt", "Predict", "Ms. Bumbleflower"] {
        assert!(names.contains(&name.to_string()), "{name}: {names:?}");
    }
    assert!(!names.contains(&"Wurmcoil Engine".to_string()), "face down");
    let before = g.players[0].hand.len();
    let answer = say(&g, "Sol Ring");
    act(&mut g, answer);
    settle(&mut g);
    assert_eq!(zone(&g, top), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 2);
}

#[test]
fn mayael_counts_a_power_that_is_defined_by_the_card() {
    let mut g = multi(4);
    let mayael = put(&mut g, 0, "Mayael the Anima");
    // 25 lands; the opponents have 40 life and you have 40.
    let lands = library(&mut g, 0, "Cultivator Colossus");
    let same = library(&mut g, 0, "Molimo, Maro-Sorcerer");
    let life = library(&mut g, 0, "Serra Avatar");
    // These only get bigger on the battlefield (CR 604.3a).
    library(&mut g, 0, "Zell Dincht");
    for _ in 0..6 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    library(&mut g, 0, "Jarad, Golgari Lich Lord");
    let mut seen = Vec::new();
    let mut answer = take(vec![same]);
    activate(&mut g, mayael, 0, |g| {
        if let Some(v) = offered(g) {
            seen = v;
        }
        answer(g)
    });
    assert_eq!(seen, sorted(vec![lands, same, life]));
    assert_eq!(zone(&g, same), Zone::Battlefield);
    assert_eq!(pt(&g, same), (25, 25));
}

#[test]
fn mayael_reads_a_defined_power_that_is_too_small() {
    let mut g = game_with(2, 1);
    for _ in 0..3 {
        put(&mut g, 0, "Sol Ring");
    }
    let mayael = put(&mut g, 0, "Mayael the Anima");
    let big = library(&mut g, 0, "Molimo, Maro-Sorcerer");
    library(&mut g, 0, "Mortivore");
    graveyard(&mut g, 0, "Grizzly Bears");
    let mut seen = Vec::new();
    activate(&mut g, mayael, 0, |g| {
        if let Some(v) = offered(g) {
            seen = v;
        }
        no_or_first(g)
    });
    assert_eq!(
        seen,
        vec![big],
        "five lands, and one creature card in a graveyard"
    );
}

/// Seat 0 counters its own Adventure, cast from `card`, and wins the clash. The mana in the next main
/// phase.
fn stroke_on_the_adventure_of(card: &str) -> usize {
    let mut g = game_with(2, 9);
    library(&mut g, 0, "Wurmcoil Engine");
    library(&mut g, 1, "Grizzly Bears");
    let spell = hand(&mut g, 0, card);
    let c = hand(&mut g, 0, "Scattering Stroke");
    act(&mut g, Action::CastOmen(spell));
    act(&mut g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(at(spell)));
    }
    run(&mut g, clash_with(1));
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Yes);
    run(&mut g, yes_or_first);
    g.players[0].pool.len()
}

#[test]
fn scattering_stroke_counts_the_half_that_was_cast() {
    // CR 716.3b: {2}{G}, not Beanstalk Giant's {6}{G}; {3}{W}{W}, not Realm-Cloaked Giant's {5}{W}{W}.
    assert_eq!(
        stroke_on_the_adventure_of("Beanstalk Giant // Fertile Footsteps"),
        3
    );
    assert_eq!(stroke_on_the_adventure_of("Realm-Cloaked Giant // Cast Off"), 5);
}

#[test]
fn reject_imperfection_counts_the_half_that_was_cast() {
    for (card, proliferated) in [
        ("Beanstalk Giant // Fertile Footsteps", true),
        ("Realm-Cloaked Giant // Cast Off", false),
    ] {
        let mut g = game_with(2, 9);
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].counters = 1;
        let spell = hand(&mut g, 0, card);
        let c = hand(&mut g, 0, "Reject Imperfection");
        act(&mut g, Action::CastOmen(spell));
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            [Action::Target(at(spell)), Action::Pick(bear)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or_else(|| yes_or_first(g))
        });
        assert_eq!(zone(&g, spell), Zone::Graveyard);
        assert_eq!(o(&g, bear).counters, 1 + i32::from(proliferated), "{card}");
    }
}

#[test]
fn zaffai_counts_the_half_that_was_cast() {
    for (card, elementals) in [
        ("Beanstalk Giant // Fertile Footsteps", 0),
        ("Realm-Cloaked Giant // Cast Off", 1),
    ] {
        let mut g = game_with(2, 9);
        put(&mut g, 0, "Zaffai, Thunder Conductor");
        let spell = hand(&mut g, 0, card);
        act(&mut g, Action::CastOmen(spell));
        // The trigger resolves first, before Cast Off destroys the token.
        while g.items.len() > 1 || !matches!(g.pending, Pending::Priority(_)) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(tokens(&g, 0, "Elemental").len(), elementals, "{card}");
    }
}

#[test]
fn strata_scythe_forgets_its_card_when_it_leaves() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let swamp = library(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Strata Scythe");
    cast_with(&mut g, c, take(vec![swamp]));
    wear(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (12, 12));
    let wisp = hand(&mut g, 0, "Flickerwisp");
    cast_with(&mut g, wisp, pick(vec![at(c)]));
    assert_eq!(zone(&g, c), Zone::Exile);
    advance(&mut g, |g| zone(g, c) == Zone::Battlefield);
    // A new object, with nothing exiled yet (CR 400.7), and nothing found this time.
    wear(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (2, 2));
    run(&mut g, no_or_first);
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn predict_tells_another_seat_nothing_about_your_library() {
    let mut g = game_n(4);
    for name in ["Murder", "Duress"] {
        hand(&mut g, 0, name);
    }
    for name in ["Sol Ring", "Wurmcoil Engine", "Ornithopter"] {
        library(&mut g, 0, name);
    }
    predict(&mut g, 0);
    let sorted_names = |g: &Game| {
        let mut v = names_offered(g);
        v.sort();
        v
    };
    let names = sorted_names(&g);
    let hand_of = |g: &Game| {
        let cards = g.players[0].hand.iter();
        let mut v: Vec<String> = cards.map(|&c| g.def_of(c).name.clone()).collect();
        v.sort();
        v
    };
    let mut hands = 0;
    for seed in 0..20 {
        let mut h = g.clone();
        h.determinize(1, seed);
        // Hand and library together are the same cards. A name missing or there twice would tell
        // which of the two it's really in.
        assert_eq!(sorted_names(&h), names, "seed {seed}");
        hands += usize::from(hand_of(&h) != hand_of(&g));
    }
    assert!(hands > 0, "another hand was imagined");
}

#[test]
fn predict_doesnt_name_an_opponents_foretold_card() {
    let mut g = game_n(4);
    let c = g.add_card(2, cid("Wurmcoil Engine"), Zone::Exile);
    let zcc = g.obj(c).zcc;
    g.foretold.push((c, zcc));
    predict(&mut g, 2);
    assert!(!names_offered(&g).contains(&"Wurmcoil Engine".to_string()));
}

#[test]
fn predict_says_nothing_about_an_opponents_library() {
    // The same names whatever is in the library of the opponent it targets.
    let names = |cards: &[&str]| {
        let mut g = game_n(4);
        for name in cards {
            library(&mut g, 2, name);
        }
        predict(&mut g, 2);
        names_offered(&g)
    };
    let with = names(&["Wurmcoil Engine", "Colossal Dreadmaw"]);
    assert!(!with.contains(&"Wurmcoil Engine".to_string()));
    assert_eq!(with, names(&[]));
}
