//! Push 4 core, lane lastpower: "that creature" and "that spell" once it has left: its power and
//! toughness as they last were (CR 608.2h), also when the card is back as another object (CR 400.7).
//! Engine: bolt-core/src/game/w4c_lastpower.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Lands enough for a creature and an answer to it.
fn table(n: usize) -> Game {
    let mut g = game_with(n, 9);
    g.multi_combat = n > 2;
    g
}

/// Passes until `done`, answering targets with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat `p` casts `name`; it has entered with `more` +1/+1 counters, and what triggered on that waits
/// on the stack with seat 0 having priority.
fn enters(g: &mut Game, p: usize, name: &str, more: i32, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    let waits = |g: &Game| {
        zone(g, c) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    };
    until(g, waits, f);
    g.objects[c.0 as usize].counters = more;
    c
}

/// Seat 0 casts `name` at `c` and everything resolves, "may" being answered yes.
fn respond(g: &mut Game, name: &str, c: ObjId) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    let mut target = pick(vec![at(c)]);
    run(g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            target(g)
        }
    });
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ----- Tribute to the World Tree -----

#[test]
fn tribute_to_the_world_tree_draws_for_a_big_creature_that_died() {
    for n in [2, 4] {
        // Power 5 printed; 2 and one counter; 2.
        for (name, more, draws) in [
            ("Fire Elemental", 0, 1),
            ("Grizzly Bears", 1, 1),
            ("Grizzly Bears", 0, 0),
        ] {
            let mut g = table(n);
            put(&mut g, 0, "Tribute to the World Tree");
            let c = enters(&mut g, 0, name, more, first);
            let before = cards(&g, 0);
            respond(&mut g, "Murder", c);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            assert_eq!(cards(&g, 0), before + draws, "{n} players: {name} and {more}");
            assert_eq!(g.obj(c).counters, 0, "none for a card in the graveyard");
        }
    }
}

#[test]
fn tribute_to_the_world_tree_asks_about_the_creature_that_left_not_the_new_one() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Tribute to the World Tree");
        // A 5/5 as it leaves, a 2/2 as it's back: a card for the old one, counters on the new one.
        let c = enters(&mut g, 0, "Grizzly Bears", 3, first);
        let before = cards(&g, 0);
        respond(&mut g, "Cloudshift", c);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(cards(&g, 0), before + 1, "{n} players");
        assert_eq!(g.obj(c).counters, 2, "{n} players: only its own trigger's");
    }
}

#[test]
fn a_creature_that_left_twice_has_each_ones_last_power() {
    let mut g = table(4);
    put(&mut g, 0, "Tribute to the World Tree");
    let c = enters(&mut g, 0, "Grizzly Bears", 3, first);
    let before = cards(&g, 0);
    // Back as a 2/2 with its own trigger above the first one, then killed.
    let shift = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(shift));
    let was = g.obj(c).zcc;
    let back = |g: &Game| {
        g.obj(c).zcc != was && zone(g, c) == Zone::Battlefield && g.pending == Pending::Priority(0)
    };
    until(&mut g, back, pick(vec![at(c)]));
    assert_eq!(g.items.len(), 2, "a trigger for each");
    respond(&mut g, "Murder", c);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(cards(&g, 0), before + 1, "for the 5/5, not for the 2/2");
}

#[test]
fn tribute_to_the_world_tree_as_before_while_the_creature_is_there() {
    let mut g = table(4);
    put(&mut g, 0, "Tribute to the World Tree");
    let bear = enters(&mut g, 0, "Grizzly Bears", 0, first);
    settle(&mut g);
    assert_eq!(g.obj(bear).counters, 2);
}

// ----- Selvala, Heart of the Wilds -----

#[test]
fn selvala_compares_the_last_power_of_a_creature_that_died() {
    for n in [2, 4] {
        for (rival, draws) in [("Grizzly Bears", 1), ("Fire Elemental", 0)] {
            let mut g = table(n);
            put(&mut g, 0, "Selvala, Heart of the Wilds");
            put(&mut g, 0, rival);
            let c = enters(&mut g, 0, "Fire Elemental", 0, first);
            let before = cards(&g, 0);
            respond(&mut g, "Murder", c);
            assert_eq!(cards(&g, 0), before + draws, "{n} players: beside {rival}");
        }
    }
}

#[test]
fn selvalas_card_goes_to_the_controller_of_the_creature_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Selvala, Heart of the Wilds");
        turn_of(&mut g, 4, 1);
        let c = enters(&mut g, 1, "Fire Elemental", 0, first);
        let before: Vec<usize> = (0..n).map(|p| cards(&g, p)).collect();
        respond(&mut g, "Murder", c);
        let after: Vec<usize> = (0..n).map(|p| cards(&g, p)).collect();
        assert_eq!(after[1], before[1] + 1, "{n} players");
        assert_eq!(after[0], before[0], "{n} players");
    }
}

#[test]
fn selvala_counts_the_new_object_among_the_other_creatures() {
    let mut g = table(4);
    put(&mut g, 0, "Selvala, Heart of the Wilds");
    // The one that left was as big as the one that's back, not bigger: only the new one's trigger draws.
    let c = enters(&mut g, 0, "Fire Elemental", 0, first);
    let before = cards(&g, 0);
    respond(&mut g, "Cloudshift", c);
    assert_eq!(cards(&g, 0), before + 1);
}

// ----- "You gain life equal to that creature's toughness" or power -----

#[test]
fn life_for_the_last_toughness_of_a_creature_that_died() {
    for n in [2, 4] {
        for (card, name, toughness) in [
            ("Trostani, Selesnya's Voice", "Fire Elemental", 4),
            ("Angelic Chorus", "Fire Elemental", 4),
            ("Verdant Sun's Avatar", "Fire Elemental", 4),
            ("Righteous Valkyrie", "Serra Angel", 4),
            ("Wolverine Riders", "Llanowar Elves", 1),
        ] {
            for (answer, again) in [("Murder", 0), ("Cloudshift", toughness)] {
                let mut g = table(n);
                put(&mut g, 0, card);
                let c = enters(&mut g, 0, name, 1, first);
                let before = life(&g)[0];
                respond(&mut g, answer, c);
                // One more for its counter; the one that's back has none, and its own trigger.
                let want = before + toughness + 1 + again;
                assert_eq!(life(&g)[0], want, "{n} players: {card}, {answer}");
            }
        }
    }
}

#[test]
fn archon_of_redemption_gains_the_last_power() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Archon of Redemption");
        let c = enters(&mut g, 0, "Serra Angel", 1, first);
        let before = life(&g)[0];
        respond(&mut g, "Murder", c);
        assert_eq!(life(&g)[0], before + 5, "{n} players");
    }
}

#[test]
fn ikra_shidiqi_gains_the_last_toughness() {
    for n in [2, 4] {
        for (answer, zone_after) in [("Murder", Zone::Graveyard), ("Cloudshift", Zone::Battlefield)] {
            let mut g = table(n);
            put(&mut g, 0, "Ikra Shidiqi, the Usurper");
            let c = put(&mut g, 0, "Fire Elemental");
            g.objects[c.0 as usize].counters = 2;
            declare(&mut g, &[c], n - 1);
            let hit = |g: &Game| !g.items.is_empty() && g.pending == Pending::Priority(0);
            advance(&mut g, hit);
            let before = life(&g)[0];
            respond(&mut g, answer, c);
            assert_eq!(zone(&g, c), zone_after);
            assert_eq!(life(&g)[0], before + 6, "{n} players: {answer}");
        }
    }
}

// ----- Jaws of Defeat: with a real target too -----

#[test]
fn jaws_of_defeat_takes_the_last_difference() {
    for n in [2, 4] {
        for answer in ["Murder", "Cloudshift"] {
            let mut g = table(n);
            put(&mut g, 0, "Jaws of Defeat");
            let q = Target::Player(n - 1);
            let c = enters(&mut g, 0, "Fire Elemental", 0, pick(vec![q]));
            let before = life(&g)[n - 1];
            let card = hand(&mut g, 0, answer);
            act(&mut g, Action::Cast(card));
            run(&mut g, pick(vec![at(c), q]));
            let again = i32::from(answer == "Cloudshift"); // for the new one
            assert_eq!(life(&g)[n - 1], before - 1 - again, "{n} players: {answer}");
        }
    }
}

// ----- Eshki, Temur's Roar -----

#[test]
fn eshki_asks_what_a_countered_spell_was() {
    for n in [2, 4] {
        // Krosan Colossus is a 9/9 card; face down it was a 2/2 spell (CR 708.2a).
        for (name, face_down, draws) in [("Fire Elemental", false, 1), ("Krosan Colossus", true, 0)] {
            let mut g = table(n);
            let eshki = put(&mut g, 0, "Eshki, Temur's Roar");
            let c = hand(&mut g, 0, name);
            act(
                &mut g,
                if face_down {
                    Action::CastAlternative(c)
                } else {
                    Action::Cast(c)
                },
            );
            assert_eq!(g.items.len(), 2, "the spell and the trigger");
            let before = (cards(&g, 0), life(&g));
            respond(&mut g, "Counterspell", c);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            assert_eq!(g.obj(eshki).counters, 1);
            assert_eq!(cards(&g, 0), before.0 + draws, "{n} players: {name}");
            assert_eq!(life(&g), before.1, "{n} players: {name}: less than 6");
        }
    }
}

// ----- "It deals damage" once the creature has left (CR 608.2h, 113.7a) -----

/// Seat 0 casts `name` at `c`; anything else asked for a target gets `q`.
fn answer_at(g: &mut Game, name: &str, c: ObjId, q: Target) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(c)));
    run(g, pick(vec![q]));
}

/// Attacks `q` with `c`; the damage is dealt, and what triggered on it waits with seat 0 having priority.
fn hits(g: &mut Game, c: ObjId, q: usize) {
    declare(g, &[c], q);
    let was = life(g)[q];
    advance(g, |g| {
        g.players[q].life < was && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// `name`, owned by `owner` and controlled by `p`.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let c = put(g, owner, name);
    g.objects[c.0 as usize].controller = p;
    c
}

#[test]
fn a_dragon_that_left_deals_damage_for_the_dragons_there_now() {
    for n in [2, 4] {
        // Dragon Whelps beside it as the ability resolves; Scourge of Valkas is a Dragon itself.
        for (card, whelps, dragons) in [
            ("Dragon Tempest", 0, 0),
            ("Dragon Tempest", 2, 2),
            ("Scourge of Valkas", 0, 1),
            ("Scourge of Valkas", 1, 2),
        ] {
            let mut g = table(n);
            put(&mut g, 0, card);
            for _ in 0..whelps {
                put(&mut g, 0, "Dragon Whelp");
            }
            let q = Target::Player(n - 1);
            let c = enters(&mut g, 0, "Shivan Dragon", 0, pick(vec![q]));
            let before = life(&g);
            answer_at(&mut g, "Murder", c, q);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            let mut after = before.clone();
            after[n - 1] -= dragons;
            assert_eq!(life(&g), after, "{n} players: {card} and {whelps}");

            // Back as another object: its own trigger too, each for all the Dragons there now.
            let mut g = table(n);
            put(&mut g, 0, card);
            for _ in 0..whelps {
                put(&mut g, 0, "Dragon Whelp");
            }
            let c = enters(&mut g, 0, "Shivan Dragon", 0, pick(vec![q]));
            let mut after = life(&g);
            answer_at(&mut g, "Cloudshift", c, q);
            assert_eq!(zone(&g, c), Zone::Battlefield);
            after[n - 1] -= 2 * (dragons + 1);
            assert_eq!(life(&g), after, "{n} players: {card} and {whelps}, back");
        }
    }
}

#[test]
fn a_dragon_that_left_still_has_lifelink_and_deathtouch() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Dragon Tempest");
        put(&mut g, 0, "Dragon Whelp");
        let big = put(&mut g, n - 1, "Krosan Colossus");
        let c = enters(&mut g, 0, "Shivan Dragon", 0, pick(vec![at(big)]));
        g.objects[c.0 as usize].granted = Keywords::LIFELINK.with(Keywords::DEATHTOUCH);
        let before = life(&g)[0];
        answer_at(&mut g, "Murder", c, at(big));
        assert_eq!(life(&g)[0], before + 1, "{n} players");
        assert_eq!(zone(&g, big), Zone::Graveyard, "{n} players");
    }
}

#[test]
fn warstorm_surge_uses_the_last_power_of_a_creature_that_died() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Warstorm Surge");
        let q = Target::Player(n - 1);
        let c = enters(&mut g, 0, "Fire Elemental", 2, pick(vec![q]));
        let before = life(&g)[n - 1];
        answer_at(&mut g, "Murder", c, q);
        assert_eq!(life(&g)[n - 1], before - 7, "{n} players");
    }
}

/// Saskia for seat 0, with `q` as the chosen player.
fn saskia(g: &mut Game, q: usize) -> ObjId {
    let s = hand(g, 0, "Saskia the Unyielding");
    act(g, Action::Cast(s));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::ChoosePlayer(q)) {
            Action::ChoosePlayer(q)
        } else {
            l[0] // two players: the opponent
        }
    });
    s
}

#[test]
fn saskias_creature_deals_its_damage_though_it_left() {
    for n in [2, 4] {
        for answer in ["Murder", "Cloudshift"] {
            let mut g = table(n);
            // At four: seat 3 is hit, seat 2 chosen.
            let chosen = if n == 2 { 1 } else { 2 };
            saskia(&mut g, chosen);
            let c = put(&mut g, 0, "Fire Elemental");
            hits(&mut g, c, n - 1);
            let mut after = life(&g);
            respond(&mut g, answer, c);
            after[chosen] -= 5;
            assert_eq!(life(&g), after, "{n} players: {answer}");
        }
    }
}

#[test]
fn saskias_chosen_player_is_known_once_she_has_left() {
    for n in [2, 4] {
        let mut g = table(n);
        let chosen = if n == 2 { 1 } else { 2 };
        let s = saskia(&mut g, chosen);
        let c = put(&mut g, 0, "Fire Elemental");
        hits(&mut g, c, n - 1);
        let mut after = life(&g);
        respond(&mut g, "Murder", s);
        assert_ne!(zone(&g, s), Zone::Battlefield);
        after[chosen] -= 5;
        assert_eq!(life(&g), after, "{n} players");
    }
}

#[test]
fn saskias_chosen_player_is_known_though_she_died_in_that_combat() {
    let mut g = table(4);
    let s = saskia(&mut g, 2);
    let c = put(&mut g, 0, "Fire Elemental");
    let wall = put(&mut g, 3, "Krosan Colossus");
    let mut after = life(&g);
    declare(&mut g, &[s, c], 3);
    block(&mut g, &[(wall, s)]);
    to_main2(&mut g);
    assert_ne!(zone(&g, s), Zone::Battlefield);
    after[3] -= 5;
    after[2] -= 5;
    assert_eq!(life(&g), after);
}

#[test]
fn kedisss_commander_deals_its_damage_though_it_left() {
    for answer in ["Murder", "Cloudshift"] {
        let mut g = table(4);
        put(&mut g, 0, "Kediss, Emberclaw Familiar");
        let c = put(&mut g, 0, "Fire Elemental");
        g.commanders[0] = Some(c);
        hits(&mut g, c, 2);
        let mut after = life(&g);
        let card = hand(&mut g, 0, answer);
        act(&mut g, Action::Cast(card));
        // The commander stays where it goes.
        let mut target = pick(vec![at(c)]);
        run(&mut g, |g| {
            if g.legal_actions().contains(&Action::No) {
                Action::No
            } else {
                target(g)
            }
        });
        after[1] -= 5;
        after[3] -= 5;
        assert_eq!(life(&g), after, "{answer}");
    }
}

#[test]
fn a_goaded_creature_that_left_deals_damage_to_its_last_controller() {
    for n in [2, 4] {
        // Whose card it is: seat 1's own, or another player's that seat 1 controls.
        for owner in [1, if n == 2 { 0 } else { 2 }] {
            let mut g = table(n);
            let c = stolen(&mut g, owner, 1, "Fire Elemental");
            let ancestor = hand(&mut g, 0, "Vengeful Ancestor");
            cast_with(&mut g, ancestor, pick(vec![at(c)]));
            assert!(g.is_goaded(c));
            turn_of(&mut g, 4, 1);
            declare(&mut g, &[c], if n == 2 { 0 } else { 3 });
            assert_eq!(g.items.len(), 1, "the damage waits");
            priority_to(&mut g, 0);
            let mut after = life(&g);
            respond(&mut g, "Murder", c);
            assert_eq!(zone(&g, c), Zone::Graveyard);
            after[1] -= 1;
            assert_eq!(life(&g), after, "{n} players: owned by {owner}");
        }
    }
}

#[test]
fn an_equipped_creature_that_left_deals_the_damage_of_its_ability() {
    for n in [2, 4] {
        for equipment in ["Viridian Longbow", "Thornbite Staff"] {
            let mut g = table(n);
            let c = put(&mut g, 0, "Fire Elemental");
            let e = put(&mut g, 0, equipment);
            wear(&mut g, e, c);
            act(&mut g, Action::Activate(e, 0));
            until(
                &mut g,
                |g| g.pending == Pending::Priority(0),
                pick(vec![Target::Player(n - 1)]),
            );
            assert_eq!(g.items.len(), 1);
            let mut after = life(&g);
            respond(&mut g, "Murder", c);
            after[n - 1] -= 1;
            assert_eq!(life(&g), after, "{n} players: {equipment}");
        }
    }
}

// ----- A fight without one of the two (CR 701.14b) -----

#[test]
fn no_damage_from_a_fight_once_one_of_the_two_has_left() {
    for n in [2, 4] {
        for (answer, fights) in [("Murder", 0), ("Cloudshift", 1)] {
            // Another creature's fight, and Gruul Ragebeast's own.
            for (own, name, power) in [(false, "Fire Elemental", 5), (true, "Gruul Ragebeast", 6)] {
                let mut g = table(n);
                if !own {
                    put(&mut g, 0, "Gruul Ragebeast");
                }
                let d = put(&mut g, n - 1, "Krosan Colossus");
                // A 0/30: whatever fights it lives, so a second fight would show.
                g.objects[d.0 as usize].copy_base_pt = Some((0, 30));
                let c = enters(&mut g, 0, name, 0, pick(vec![at(d)]));
                answer_at(&mut g, answer, c, at(d));
                // The new object's own fight only.
                assert_eq!(o(&g, d).damage, fights * power, "{n} players: {name}, {answer}");
            }
        }
        let mut g = table(n);
        put(&mut g, 0, "Gruul Ragebeast");
        let d = put(&mut g, n - 1, "Krosan Colossus");
        let c = enters(&mut g, 0, "Fire Elemental", 0, pick(vec![at(d)]));
        respond(&mut g, "Murder", d);
        assert_eq!(zone(&g, d), Zone::Graveyard);
        assert_eq!(
            (zone(&g, c), o(&g, c).damage),
            (Zone::Battlefield, 0),
            "{n} players"
        );
    }
}

// ----- "Its controller" once it has left -----

#[test]
fn fecundity_asks_the_last_controller() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Fecundity");
        let c = stolen(&mut g, n - 1, 0, "Fire Elemental");
        let before = (cards(&g, 0), cards(&g, n - 1));
        respond(&mut g, "Murder", c);
        assert_eq!(cards(&g, 0), before.0 + 1, "{n} players");
        assert_eq!(cards(&g, n - 1), before.1, "{n} players");
    }
}

#[test]
fn phyrexian_obliterator_makes_the_last_controller_sacrifice() {
    for n in [2, 4] {
        let mut g = table(n);
        let wall = put(&mut g, 1, "Phyrexian Obliterator");
        let owner = if n == 2 { 1 } else { 2 };
        let c = stolen(&mut g, owner, 0, "Fire Elemental");
        let count = |g: &Game| -> Vec<usize> { (0..n).map(|p| g.permanents(p).count()).collect() };
        let mut after = count(&g);
        declare(&mut g, &[c], 1);
        block(&mut g, &[(wall, c)]);
        to_main2(&mut g);
        // Each kills the other; then seat 0 sacrifices five.
        assert_eq!(zone(&g, c), Zone::Graveyard);
        after[0] -= 6;
        after[1] -= 1;
        assert_eq!(count(&g), after, "{n} players");
    }
}

#[test]
fn mesmeric_orb_mills_the_last_controller() {
    let mut g = table(4);
    put(&mut g, 0, "Mesmeric Orb");
    let c = stolen(&mut g, 2, 1, "Fire Elemental");
    g.objects[c.0 as usize].tapped = true;
    // Seat 1's untap step; the trigger waits in the upkeep.
    advance(&mut g, |g| {
        g.turn == 4 && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!((g.active, g.items.len()), (1, 1));
    let mut after: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    respond(&mut g, "Murder", c);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    after[1] -= 1;
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, after, "its last controller, not its owner");
}

#[test]
fn contested_war_zone_goes_to_the_last_controller() {
    let mut g = table(4);
    let land = put(&mut g, 0, "Contested War Zone");
    let c = stolen(&mut g, 2, 1, "Fire Elemental");
    turn_of(&mut g, 4, 1);
    hits(&mut g, c, 0);
    respond(&mut g, "Murder", c);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(o(&g, land).controller, 1, "its last controller, not its owner");
}

// ----- "Its controller" once it's back under somebody else's control: another object (CR 400.7) -----

#[test]
fn fecundity_asks_the_last_controller_though_the_card_is_back() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = table(n);
        put(&mut g, 0, "Fecundity");
        let c = stolen(&mut g, q, 0, "Fire Elemental");
        let necromancer = put(&mut g, q, "Doomed Necromancer");
        let before = (cards(&g, 0), cards(&g, q));
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        let died = |g: &Game| zone(g, c) == Zone::Graveyard && g.pending == Pending::Priority(q);
        until(&mut g, died, pick(vec![at(c)]));
        assert_eq!(g.items.len(), 1, "Fecundity's trigger waits");
        // In response its owner returns it; the Necromancer dies for that, and is its own.
        act(&mut g, Action::Activate(necromancer, 0));
        let mut target = pick(vec![at(c)]);
        run(&mut g, |g| {
            if g.legal_actions().contains(&Action::Yes) {
                Action::Yes
            } else {
                target(g)
            }
        });
        assert_eq!((zone(&g, c), o(&g, c).controller), (Zone::Battlefield, q));
        assert_eq!(cards(&g, 0), before.0 + 1, "{n} players: for the Elemental");
        assert_eq!(cards(&g, q), before.1 + 1, "{n} players: for the Necromancer");
    }
}

#[test]
fn edric_asks_the_last_controller_though_the_card_is_back() {
    let mut g = table(4);
    put(&mut g, 0, "Edric, Spymaster of Trest");
    let c = stolen(&mut g, 2, 1, "Fire Elemental");
    turn_of(&mut g, 4, 1);
    declare(&mut g, &[c], 3);
    let was = life(&g)[3];
    advance(&mut g, |g| {
        g.players[3].life < was && !g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    let before: Vec<usize> = (0..4).map(|p| cards(&g, p)).collect();
    // Seat 1's own answer: it's back under its owner's control.
    let blink = hand(&mut g, 1, "Momentary Blink");
    act(&mut g, Action::Cast(blink));
    let mut target = pick(vec![at(c)]);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            target(g)
        }
    });
    assert_eq!((zone(&g, c), o(&g, c).controller), (Zone::Battlefield, 2));
    let after: Vec<usize> = (0..4).map(|p| cards(&g, p)).collect();
    assert_eq!(after, [before[0], before[1] + 1, before[2], before[3]]);
}

#[test]
fn phyrexian_obliterator_asks_the_last_controller_though_the_card_is_back() {
    for n in [2, 4] {
        let mut g = table(n);
        let wall = put(&mut g, 1, "Phyrexian Obliterator");
        let owner = if n == 2 { 1 } else { 2 };
        let c = stolen(&mut g, owner, 0, "Krosan Colossus");
        let count = |g: &Game| -> Vec<usize> { (0..n).map(|p| g.permanents(p).count()).collect() };
        let mut after = count(&g);
        declare(&mut g, &[c], 1);
        block(&mut g, &[(wall, c)]);
        let hit = |g: &Game| zone(g, wall) == Zone::Graveyard && g.pending == Pending::Priority(0);
        until(&mut g, hit, first);
        assert_eq!((g.items.len(), zone(&g, c)), (1, Zone::Battlefield));
        respond(&mut g, "Momentary Blink", c);
        assert_eq!(o(&g, c).controller, owner);
        // The Colossus dealt 9 and went to its owner; the Obliterator died.
        after[0] -= 9 + 1;
        after[owner] += 1;
        after[1] -= 1;
        assert_eq!(count(&g), after, "{n} players");
    }
}

#[test]
fn phyrexian_obliterator_asks_the_controller_of_a_source_that_left_before_it_dealt_damage() {
    // The Dragon's card is on the battlefield again, seat 2's, as the old Dragon deals the damage.
    let mut g = table(4);
    put(&mut g, 0, "Dragon Tempest");
    put(&mut g, 0, "Dragon Whelp");
    let wall = put(&mut g, 1, "Phyrexian Obliterator");
    let c = enters(&mut g, 0, "Shivan Dragon", 0, pick(vec![at(wall)]));
    g.move_card(c, Zone::Exile);
    g.move_card(c, Zone::Battlefield);
    g.triggered.clear(); // Dragon Tempest's for the new one
    g.objects[c.0 as usize].controller = 2;
    let count = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.permanents(p).count()).collect() };
    let mut after = count(&g);
    settle(&mut g);
    assert_eq!(g.obj(wall).damage, 1, "for the Whelp");
    after[0] -= 1;
    assert_eq!(count(&g), after);
}

// ----- A player who has left the game (CR 800.4a), at four seats -----

#[test]
fn no_damage_to_a_chosen_player_who_left() {
    let mut g = table(4);
    saskia(&mut g, 2);
    let c = put(&mut g, 0, "Fire Elemental");
    g.objects[c.0 as usize].granted = Keywords::LIFELINK;
    hits(&mut g, c, 3);
    let before = life(&g);
    g.concede(2);
    settle(&mut g);
    assert_eq!(
        life(&g),
        before,
        "nobody else instead, and no life for damage that isn't dealt"
    );
}

#[test]
fn no_damage_to_a_controller_who_left_with_the_creature() {
    let mut g = table(4);
    let c = put(&mut g, 1, "Fire Elemental");
    let ancestor = hand(&mut g, 0, "Vengeful Ancestor");
    cast_with(&mut g, ancestor, pick(vec![at(c)]));
    turn_of(&mut g, 4, 1);
    declare(&mut g, &[c], 3);
    priority_to(&mut g, 0);
    let before = life(&g);
    g.concede(1);
    settle(&mut g);
    assert_eq!(life(&g), before);
}

#[test]
fn a_creature_whose_controller_left_is_its_owners_again() {
    // It's still that creature (CR 800.4a ends the control effect): its controller is its owner now.
    let mut g = table(4);
    let c = stolen(&mut g, 2, 1, "Fire Elemental");
    let ancestor = hand(&mut g, 0, "Vengeful Ancestor");
    cast_with(&mut g, ancestor, pick(vec![at(c)]));
    turn_of(&mut g, 4, 1);
    declare(&mut g, &[c], 3);
    priority_to(&mut g, 0);
    let mut after = life(&g);
    g.concede(1);
    assert_eq!((zone(&g, c), o(&g, c).controller), (Zone::Battlefield, 2));
    settle(&mut g);
    after[2] -= 1;
    assert_eq!(life(&g), after);
}

#[test]
fn edric_asks_the_controller_of_a_creature_that_left_with_its_owner() {
    for concede in [false, true] {
        let mut g = table(4);
        put(&mut g, 0, "Edric, Spymaster of Trest");
        let c = stolen(&mut g, 2, 1, "Fire Elemental");
        turn_of(&mut g, 4, 1);
        hits(&mut g, c, 3);
        let before: Vec<usize> = (0..4).map(|p| cards(&g, p)).collect();
        if concede {
            g.concede(2);
            run(&mut g, yes_or_first);
        } else {
            respond(&mut g, "Murder", c);
        }
        assert_ne!(zone(&g, c), Zone::Battlefield);
        assert_eq!(cards(&g, 1), before[1] + 1, "conceded: {concede}");
        assert_eq!(cards(&g, 0), before[0], "conceded: {concede}");
    }
}
