//! Cards push 3, core lane Q: firebending. Scripts in src/scripts/w3_c_q.rs. Helpers copied from
//! tests/w3_s11.rs (`turn_of` from w3_s18.rs).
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
    g.multi_combat = n > 2;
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

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve with `f`.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?} {:?}", g.step, g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat, unblocked, answering with `f`, to the second main phase.
fn unblocked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn yard(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id);
    id
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Passes to `p`'s next end step (its triggers resolved with the first legal answer).
fn to_end(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

/// Seat 0's unspent red mana, all of its unspent mana.
fn pool(g: &Game) -> (usize, usize) {
    let p = &g.players[0].pool;
    (p.iter().filter(|m| m.colors[3]).count(), p.len())
}

/// `x` attacks seat `q`: `n` {R} once its triggers resolve, there through every combat step and
/// gone in the second main phase.
fn firebends(g: &mut Game, x: ObjId, q: usize, n: usize) {
    attack(g, &[x], q, first);
    assert_eq!((g.step, pool(g)), (Step::DeclareAttackers, (n, n)));
    for step in [Step::DeclareBlockers, Step::CombatDamage, Step::EndCombat] {
        advance(g, |g| {
            g.step == step && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        });
        assert_eq!(pool(g), (n, n), "{step:?}");
    }
    unblocked(g, first);
    assert_eq!(pool(g), (0, 0), "combat is over");
}

#[test]
fn every_lane_w3_c_q_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_Q_SCRIPTED {
        supported(name);
    }
    // Parked:
    // Fire Nation Attacks: [needs:token=2/2 red Soldier with firebending 1] only the token: no grown token has that ability.
    // Cruel Administrator: [needs:token=2/2 red Soldier with firebending 1] only the token: no grown token has that ability.
    // Firebender Ascension: [needs:token=2/2 red Soldier with firebending 1][needs:copy] a trigger on a creature you control attacking causing a triggered ability of it to trigger, and copying that ability.
    // The Legend of Roku // Avatar Roku: [needs:token=4/4 red Dragon with flying and firebending 4][needs:multiplayer] ExileTopToPlayAll's "until the end of your next turn" closes too early at 3+ seats.
    // The Rise of Sozin // Fire Lord Sozin: [needs:zone-cast] naming a card and exiling up to four of that name from a target opponent's graveyard, hand and library; and "you may pay {X}. When you do" with any number of targets of total mana value X or less.
    // Avatar Aang // Aang, Master of Elements: [needs:keyword-trigger] waterbend, earthbend and airbend events (no "whenever you waterbend, earthbend, firebend, or airbend"), and which of the four were done this turn.
    // Boiling Rock Rioter: [needs:zone-cast] casting one Ally spell from among cards exiled with it as it attacks, and the tap-an-untapped-Ally exile linked to it.
    // Azula, Cunning Usurper: [needs:zone-cast] target opponent choosing a creature then a nonland graveyard card to exile, and casting those cards on your turn with flash and mana of any type.
    // Iroh, Grand Lotus: [needs:zone-cast] a static flashback for graveyard cards during your turn, at a set cost ({1} for Lessons), next to a card's own flashback cost.
}

// ---- Firebending N ----

#[test]
fn fire_sages_bend_and_grow_with_it() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Sages");
    firebends(&mut g, c, 1, 1);
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Sages");
    attack(&mut g, &[c], 1, first);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((counters(&g, c), pool(&g)), (1, (0, 0)), "its own mana pays");
}

#[test]
fn vindictive_warden_has_menace_bends_and_pings_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = put(&mut g, 0, "Vindictive Warden");
        assert!(has(&g, c, Keywords::MENACE));
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        let mut want = vec![39; n];
        want[0] = 40;
        assert_eq!(life(&g), want);
        firebends(&mut g, c, n / 2, 1);
    }
}

#[test]
fn rough_rhino_cavalry_bends_and_exhausts_once() {
    let mut g = game2();
    let c = put(&mut g, 0, "Rough Rhino Cavalry");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(counters(&g, c) == 2 && has(&g, c, Keywords::TRAMPLE));
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)), "exhausted");
    firebends(&mut g, c, 1, 2);
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)), "for good");
    assert!(counters(&g, c) == 2 && !has(&g, c, Keywords::TRAMPLE));
}

#[test]
fn azula_on_the_hunt_bends_and_finds_a_clue() {
    let mut g = game2();
    let c = put(&mut g, 0, "Azula, On the Hunt");
    firebends(&mut g, c, 1, 2);
    assert_eq!((life(&g)[0], tokens(&g, 0, "Clue").len()), (39, 1));
}

#[test]
fn zuko_exiled_prince_plays_the_exiled_card_with_his_mana() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Zuko, Exiled Prince");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    put(&mut g, 0, "Mountain");
    attack(&mut g, &[c], 1, first);
    assert_eq!(pool(&g), (3, 3));
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && matches!(g.pending, Pending::Priority(0))
    });
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((zone(&g, bolt), pool(&g)), (Zone::Exile, (0, 0)));
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
    let mut g = game2();
    let c = put(&mut g, 0, "Zuko, Exiled Prince");
    firebends(&mut g, c, 1, 3);
}

#[test]
fn uncle_iroh_bends_and_discounts_lessons() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Uncle Iroh");
    for land in ["Swamp", "Mountain"] {
        put(&mut g, 0, land);
    }
    let lesson = hand(&mut g, 0, "Ozai's Cruelty"); // {2}{B}
    let other = hand(&mut g, 0, "Divination"); // {2}{U}
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(lesson)) && !l.contains(&Action::Cast(other)));
    cast_with(&mut g, lesson, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38);
    firebends(&mut g, c, 1, 1);
}

#[test]
fn tundra_tank_protects_then_is_crewed_and_bends() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let tank = hand(&mut g, 0, "Tundra Tank");
    cast_with(&mut g, tank, pick(vec![obj(bear)]));
    assert!(has(&g, bear, Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 5, 0);
    assert!(!has(&g, bear, Keywords::INDESTRUCTIBLE));
    act(&mut g, Action::ActivateWith(tank, 0, bear));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.types_of(tank).creature);
    firebends(&mut g, tank, 1, 1);
}

#[test]
fn jeong_jeong_copies_the_next_lesson_only() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Jeong Jeong, the Deserter");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(counters(&g, c), 1);
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)), "exhausted");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), vec![40, 40, 40, 37], "no Lesson, no copy");
    // The Lesson hits seat 1; its copy, with a new target, seat 2.
    let cruelty = hand(&mut g, 0, "Ozai's Cruelty");
    act(&mut g, Action::Cast(cruelty));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(vec![Target::Player(2)])(g)
        }
    });
    assert_eq!(life(&g), vec![40, 38, 38, 37]);
    let again = hand(&mut g, 0, "Ozai's Cruelty");
    act(&mut g, Action::Cast(again));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 38, 36, 37], "the next one only");
    let mut g = game2();
    let c = put(&mut g, 0, "Jeong Jeong, the Deserter");
    firebends(&mut g, c, 1, 1);
}

#[test]
fn jeong_jeongs_copy_waits_for_this_turn_only() {
    let mut g = game2();
    let c = put(&mut g, 0, "Jeong Jeong, the Deserter");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    turn_of(&mut g, 5, 0);
    let cruelty = hand(&mut g, 0, "Ozai's Cruelty");
    cast_with(&mut g, cruelty, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn ran_and_shaw_twin_with_three_dragon_or_lesson_cards() {
    for (cards, twins) in [
        (vec!["Ozai's Cruelty", "Shivan Dragon", "Ozai's Cruelty"], 1),
        (vec!["Ozai's Cruelty", "Shivan Dragon", "Lightning Bolt"], 0),
    ] {
        let mut g = game2();
        for c in cards {
            graveyard(&mut g, 0, c);
        }
        let c = hand(&mut g, 0, "Ran and Shaw");
        cast_with(&mut g, c, first);
        let made = tokens(&g, 0, "Ran and Shaw");
        assert_eq!(made.len(), twins);
        assert_eq!(zone(&g, c), Zone::Battlefield, "no legend rule for the pair");
        for t in made {
            assert!(!g.types_of(t).legendary && has(&g, t, Keywords::FLYING));
        }
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!((g.power(c), g.toughness(c)), (6, 4));
    }
    // Not cast: no twin.
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Ozai's Cruelty");
    }
    let c = put(&mut g, 0, "Ran and Shaw");
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(c)]));
    assert!(tokens(&g, 0, "Ran and Shaw").is_empty());
}

#[test]
fn ran_and_shaw_twin_even_if_they_die_first() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Ozai's Cruelty");
    }
    let c = hand(&mut g, 0, "Ran and Shaw");
    act(&mut g, Action::Cast(c));
    while zone(&g, c) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    let made = tokens(&g, 0, "Ran and Shaw");
    assert_eq!(made.len(), 1);
    g.objects[made[0].0 as usize].since_turn = 0;
    firebends(&mut g, made[0], 1, 2);
}

#[test]
fn fire_lord_azula_copies_spells_only_while_attacking() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Lord Azula");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37, "not attacking yet");
    attack(&mut g, &[c], 1, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((life(&g)[1], pool(&g)), (31, (1, 1)));
    // Still an attacking creature in the end of combat step (CR 511.3).
    advance(&mut g, |g| {
        g.step == Step::EndCombat && matches!(g.pending, Pending::Priority(0))
    });
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 31 - 4 - 6);
    unblocked(&mut g, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 18, "combat is over");
}

#[test]
fn fire_lord_azula_copies_a_countered_spell_and_a_permanent_spell() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Lord Azula");
    attack(&mut g, &[c], 1, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(bolt)));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37, "the copy resolves; the spell was countered");
    // A copy of a permanent spell becomes a token.
    let snap = hand(&mut g, 0, "Snapcaster Mage");
    act(&mut g, Action::Cast(snap));
    run(&mut g, first);
    assert_eq!(
        (
            named(&g, 0, "Snapcaster Mage").len(),
            tokens(&g, 0, "Snapcaster Mage").len()
        ),
        (2, 1)
    );
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Lord Azula");
    firebends(&mut g, c, 1, 2);
}

// ---- Firebending X ----

#[test]
fn firebending_student_bends_for_her_power() {
    let mut g = game2();
    let c = put(&mut g, 0, "Firebending Student");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((g.power(c), g.toughness(c)), (2, 3), "prowess");
    firebends(&mut g, c, 1, 2);
    // Counted as it resolves, prowess in response included.
    let mut g = game2();
    let c = put(&mut g, 0, "Firebending Student");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(pool(&g), (2, 2));
}

#[test]
fn fire_lord_zuko_grows_everyone_from_exile() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Lord Zuko");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    // Enters from exile: the bear comes back, and counts itself.
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(bear)]));
    assert_eq!(
        (counters(&g, c), counters(&g, bear), counters(&g, theirs)),
        (1, 1, 0)
    );
    // Cast from exile: once for the cast; the spell doesn't enter from exile.
    let squee = g.add_card(0, cid("Squee, the Immortal"), Zone::Exile);
    cast_with(&mut g, squee, first);
    assert_eq!(
        (counters(&g, c), counters(&g, bear), counters(&g, squee)),
        (2, 2, 0)
    );
    // Not from exile.
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert_eq!(counters(&g, c), 2);
    firebends(&mut g, c, 1, 4);
}

#[test]
fn fire_lord_zuko_sees_himself_return_and_doubles_with_panharmonicon() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Lord Zuko");
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(c)]));
    assert_eq!(counters(&g, c), 1);
    put(&mut g, 0, "Panharmonicon");
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(c)]));
    assert_eq!(counters(&g, c), 2);
}

#[test]
fn sun_warriors_bend_for_each_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Sun Warriors");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    let ally = tokens(&g, 0, "Ally");
    assert_eq!(ally.len(), 1);
    assert_eq!((g.power(ally[0]), g.toughness(ally[0])), (1, 1));
    firebends(&mut g, c, 1, 2);
}

// ---- Firebending while, and granted ----

#[test]
fn fire_nation_cadets_bend_with_a_lesson_in_the_graveyard() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Nation Cadets");
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Ozai's Cruelty");
    firebends(&mut g, c, 1, 0);
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Nation Cadets");
    graveyard(&mut g, 0, "Ozai's Cruelty");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    firebends(&mut g, c, 1, 2);
}

#[test]
fn fire_nation_cadets_need_the_lesson_only_as_they_attack() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Nation Cadets");
    let lesson = graveyard(&mut g, 0, "Ozai's Cruelty");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    // The Lesson goes with the trigger on the stack: it still resolves.
    g.players[0].graveyard.retain(|&x| x != lesson);
    g.players[0].hand.push(lesson);
    g.objects[lesson.0 as usize].zone = Zone::Hand;
    settle(&mut g);
    assert_eq!(pool(&g), (2, 2));
}

#[test]
fn sozins_comet_gives_each_creature_firebending_5() {
    let mut g = game2();
    let mine: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let comet = hand(&mut g, 0, "Sozin's Comet");
    cast_with(&mut g, comet, first);
    attack(&mut g, &mine, 1, first);
    assert_eq!(pool(&g), (10, 10));
    advance(&mut g, |g| {
        g.step == Step::EndCombat && matches!(g.pending, Pending::Priority(0))
    });
    assert_eq!(pool(&g), (10, 10));
    unblocked(&mut g, first);
    assert_eq!(pool(&g), (0, 0));
    turn_of(&mut g, 5, 0);
    attack(&mut g, &mine, 1, first);
    assert_eq!(pool(&g), (0, 0), "until end of turn");
}

#[test]
fn sozins_comet_is_foretold_and_cast_on_a_later_turn() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let comet = hand(&mut g, 0, "Sozin's Comet");
    let foretell = Action::Activate(comet, 0);
    assert!(g.legal_actions().contains(&foretell), "{:?}", g.legal_actions());
    act(&mut g, foretell);
    settle(&mut g);
    assert_eq!(zone(&g, comet), Zone::Exile);
    assert!(!g.legal_actions().contains(&Action::Cast(comet)), "not this turn");
    turn_of(&mut g, 5, 0);
    for land in ["Forest", "Island"] {
        let land = named(&g, 0, land)[0];
        g.objects[land.0 as usize].tapped = true; // three lands left: {2}{R}
    }
    cast_with(&mut g, comet, first);
    firebends(&mut g, bear, 1, 5);
}

// ---- With other cards ----

#[test]
fn a_firebender_without_abilities_does_not_bend() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire Sages");
    let aura = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, aura, pick(vec![obj(c)]));
    attack(&mut g, &[c], 1, first);
    assert_eq!(pool(&g), (0, 0));
}

#[test]
fn birgis_mana_outlasts_firebendings() {
    let mut g = game2();
    put(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    let c = put(&mut g, 0, "Azula, On the Hunt");
    attack(&mut g, &[c], 1, first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(pool(&g), (2, 2), "one spent, Birgi's one added");
    advance(&mut g, |g| {
        g.step == Step::EndCombat && matches!(g.pending, Pending::Priority(0))
    });
    assert_eq!(pool(&g), (2, 2));
    unblocked(&mut g, first);
    assert_eq!(pool(&g), (1, 1), "Birgi's");
}

#[test]
fn an_extra_combat_bends_again_and_keeps_nothing() {
    let mut g = game_with(2, 5);
    put(&mut g, 0, "Aggravated Assault");
    let c = put(&mut g, 0, "Zuko, Exiled Prince");
    firebends(&mut g, c, 1, 3);
    let aa = named(&g, 0, "Aggravated Assault")[0];
    act(&mut g, Action::Activate(aa, 0));
    settle(&mut g);
    firebends(&mut g, c, 1, 3);
}
