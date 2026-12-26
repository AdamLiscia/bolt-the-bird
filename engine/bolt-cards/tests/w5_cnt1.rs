//! Cards push 5, core lane cnt1: the cards its counts unlock (src/scripts/w5_cnt1.rs). Helpers
//! copied from tests/w5_post1.rs; tests/w5_core_cnt1.rs plays the pieces themselves.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

/// Adds a made-up creature with these creature types to the game's definitions; its index.
fn typed(g: &mut Game, name: &str, subtypes: &[&str], legendary: bool) -> usize {
    let mut d = CardDef::creature(name, "{1}", 1, 1, Keywords::NONE);
    d.subtypes = subtypes.iter().map(|s| s.to_string()).collect();
    d.types.legendary = legendary;
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Seat `p` controls made-up creatures with these creature types, one type each.
fn with_types(g: &mut Game, p: usize, types: &[&str]) {
    for (i, t) in types.iter().enumerate() {
        let d = typed(g, &format!("Test Typed {i} {t}"), &[t], false);
        put_def(g, p, d);
    }
}

const TYPES: [&str; 16] = [
    "Elf", "Goblin", "Wizard", "Warrior", "Rogue", "Cleric", "Zombie", "Angel", "Dragon", "Merfolk",
    "Vampire", "Cat", "Bird", "Insect", "Knight", "Soldier",
];

/// Passes until `done`, answering targets and decisions with `f` (no attacks or blocks).
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes to the second main phase of this turn (through beginning of combat).
fn past_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ---- federation ----

#[test]
fn sarek_draws_for_every_five_types_and_counters_at_three() {
    let mut g = game_with(4, 1);
    let sarek = put(&mut g, 0, "Sarek, Federation Ambassador"); // Vulcan, Advisor
    with_types(&mut g, 0, &TYPES[..8]); // 10 types: two cards
    with_types(&mut g, 2, &TYPES[8..]); // not seat 0's
    let h = hand_len(&g, 0);
    past_combat(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(counters(&g, sarek), 0, "fewer than three");
    let mut g = game_with(2, 1);
    let sarek = put(&mut g, 0, "Sarek, Federation Ambassador");
    with_types(&mut g, 0, &TYPES[..13]); // 15 types: three cards
    let h = hand_len(&g, 0);
    past_combat(&mut g);
    assert_eq!(hand_len(&g, 0), h + 3);
    assert_eq!(counters(&g, sarek), 2);
}

#[test]
fn hoshi_sato_looks_at_the_top_x() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears"); // Bear; Hoshi is a Human Scientist: X = 3
    let cards: Vec<ObjId> = ["Divination", "Opt", "Cancel"]
        .iter()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    let deeper = g.players[0].library[g.players[0].library.len() - 4];
    let hoshi = hand(&mut g, 0, "Hoshi Sato, Exolinguist");
    cast_with(&mut g, hoshi, pick_card);
    let in_hand: Vec<&ObjId> = cards.iter().filter(|&&c| zone(&g, c) == Zone::Hand).collect();
    assert_eq!(in_hand.len(), 1);
    assert_eq!(
        *g.players[0].library.last().unwrap(),
        deeper,
        "the other two went to the bottom"
    );
    let bottom = &g.players[0].library[..2];
    assert!(cards
        .iter()
        .filter(|&&c| zone(&g, c) == Zone::Library)
        .all(|c| bottom.contains(c)));
}

#[test]
fn saavik_hits_a_blocking_creature_of_a_non_adjacent_opponent() {
    let mut g = game_with(4, 2);
    let mine = put(&mut g, 0, "Grizzly Bears"); // Bear; Saavik: Vulcan, Advisor: X = 3
    let blocker = put(&mut g, 2, "Colossal Dreadmaw");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(mine, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(2)));
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: mine,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    let saavik = hand(&mut g, 0, "Saavik, Stoic Student");
    act(&mut g, Action::Cast(saavik));
    run(&mut g, pick(vec![Target::Object(blocker)]));
    assert_eq!(g.objects[blocker.0 as usize].damage, 3);
}

// ---- differently named lands ----

#[test]
fn seven_of_nine_discards_unless_five_named_lands() {
    for (k, five) in [(1, true), (0, false)] {
        let mut g = game_with(2, k);
        if !five {
            for land in ["Plains", "Island", "Swamp", "Mountain", "Plains"] {
                put(&mut g, 0, land);
            }
        }
        put(&mut g, 0, "Seven of Nine, Unassimilated");
        turn_of(&mut g, 4, 1);
        let h = hand_len(&g, 0);
        turn_of(&mut g, 5, 0);
        // The draw step's card and the trigger's, then a discard with four names.
        assert_eq!(
            hand_len(&g, 0),
            if five { h + 2 } else { h + 1 },
            "five names: {five}"
        );
    }
}

#[test]
fn seven_of_nine_becomes_7_9_for_good_with_seven_named_lands() {
    let mut g = game_with(2, 2);
    let seven = put(&mut g, 0, "Seven of Nine, Unassimilated");
    assert!(!legal(&g, Action::Activate(seven, 0)), "five names");
    put(&mut g, 0, "Command Tower");
    put(&mut g, 0, "Exotic Orchard");
    assert!(legal(&g, Action::Activate(seven, 0)));
    act(&mut g, Action::Activate(seven, 0));
    settle(&mut g);
    assert_eq!((g.power(seven), g.toughness(seven)), (7, 9));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(seven), g.toughness(seven)), (7, 9));
}

#[test]
fn branching_timeline_puts_the_permanents_onto_the_battlefield_tapped() {
    let mut g = game_with(2, 2); // five land names: X = 5
    let names = ["Divination", "Mind Stone", "Opt", "Grizzly Bears", "Forest"];
    let cards: Vec<ObjId> = names
        .iter()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    let tl = hand(&mut g, 0, "Branching Timeline");
    cast_with(&mut g, tl, first);
    for (i, &c) in cards.iter().enumerate() {
        let permanent = matches!(names[i], "Mind Stone" | "Grizzly Bears" | "Forest");
        if permanent {
            assert_eq!(zone(&g, c), Zone::Battlefield, "{}", names[i]);
            assert!(tapped(&g, c));
        } else {
            assert!(
                g.players[0].library[..2].contains(&c),
                "{} on the bottom",
                names[i]
            );
        }
    }
}

/// They enter tapped (a replacement, CR 614.1c): an enters-tapped watcher sees them. A revealed
/// Aura card goes to the bottom with the rest (this lane's cap).
#[test]
fn branching_timeline_permanents_enter_tapped_for_an_enters_tapped_watcher() {
    let mut g = game_with(2, 2);
    let amulet = put(&mut g, 0, "Amulet of Vigor");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let pacifism = g.add_card(0, cid("Pacifism"), Zone::Library);
    let tl = hand(&mut g, 0, "Branching Timeline");
    cast_with(&mut g, tl, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(
        !tapped(&g, bears),
        "Amulet of Vigor saw it enter tapped and untapped it"
    );
    assert!(!tapped(&g, amulet));
    assert_eq!(
        zone(&g, pacifism),
        Zone::Library,
        "the Aura card goes with the rest"
    );
    assert!(g.players[0].library[..4].contains(&pacifism), "on the bottom");
}

// ---- counters ----

#[test]
fn necroplasm_destroys_each_creature_with_mana_value_equal_to_its_counters() {
    let mut g = game_with(2, 1);
    let n = put(&mut g, 0, "Necroplasm");
    g.objects[n.0 as usize].counters = 1;
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, n), Zone::Battlefield);
    turn_of(&mut g, 5, 0);
    assert_eq!(counters(&g, n), 2, "upkeep counter");
}

// ---- parley ----

#[test]
fn phabine_parley_at_four_seats() {
    let mut g = game_with(4, 1);
    let ph = put(&mut g, 0, "Phabine, Boss's Confidant");
    g.add_card(2, cid("Grizzly Bears"), Zone::Library); // seat 2: nonland; the others: Plains
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    past_combat(&mut g);
    let citizens = tokens(&g, 0, "Citizen");
    assert_eq!(citizens.len(), 3);
    for &c in &citizens {
        assert!(g.keywords(c).has(Keywords::HASTE));
        assert_eq!(g.power(c), 2, "+1/+1 for the one nonland card");
    }
    assert_eq!(g.power(ph), 4);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p] + 1, "seat {p} draws");
    }
}

#[test]
fn ambassador_kehleyr_counts_nonland_cards_revealed() {
    let mut g = game_with(4, 1);
    let k = put(&mut g, 0, "Ambassador K'Ehleyr");
    g.add_card(1, cid("Grizzly Bears"), Zone::Library);
    g.add_card(3, cid("Opt"), Zone::Library);
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    past_combat(&mut g);
    assert_eq!(counters(&g, k), 2);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p] + 1);
    }
}

// ---- a cast spell's X ----

#[test]
fn zaxara_makes_a_hydra_with_x_counters() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Zaxara, the Exemplary");
    let s = hand(&mut g, 0, "Stroke of Genius");
    act(&mut g, Action::CastX(s, 3));
    run(&mut g, pick(vec![Target::Player(1)]));
    let hydras = tokens(&g, 0, "Hydra");
    assert_eq!(hydras.len(), 1);
    assert_eq!((g.power(hydras[0]), counters(&g, hydras[0])), (3, 3));
}

#[test]
fn geometers_arthropod_looks_at_the_top_x() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Geometer's Arthropod");
    let a = g.add_card(0, cid("Divination"), Zone::Library);
    let b = g.add_card(0, cid("Opt"), Zone::Library);
    let s = hand(&mut g, 0, "Stroke of Genius");
    act(&mut g, Action::CastX(s, 2));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            pick_card(g)
        }
    });
    assert_eq!([a, b].iter().filter(|&&c| zone(&g, c) == Zone::Hand).count(), 1);
    assert!([a, b].iter().any(|&c| g.players[0].library[0] == c));
}

#[test]
fn deekah_makes_a_fractal_by_the_spells_mana_value() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Deekah, Fractal Theorist");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 1);
    assert_eq!(counters(&g, f[0]), 3);
}

// ---- the Nth resolution ----

#[test]
fn rumor_gatherer_draws_instead_on_the_second_resolution() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Rumor Gatherer");
    let h = hand_len(&g, 0);
    let lib = library(&g, 0);
    let r = hand(&mut g, 0, "Raise the Alarm");
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), h + 1, "one scry, one draw");
    assert_eq!(library(&g, 0), lib - 1);
}

// ---- win conditions ----

#[test]
fn lilianas_contract_wins_with_four_differently_named_demons() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Liliana's Contract");
    let (h, life) = (hand_len(&g, 0), g.players[0].life);
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), g.players[0].life), (h - 1 + 4, life - 4));
    for d in [
        "Archfiend of Despair",
        "Rune-Scarred Demon",
        "Bloodgift Demon",
        "Bloodgift Demon",
    ] {
        put(&mut g, 0, d);
    }
    turn_of(&mut g, 5, 0);
    assert!(!g.is_over(), "three names");
    put(&mut g, 0, "Lord of the Pit");
    advance(&mut g, |g| g.is_over() || g.turn == 8);
    assert!(g.is_over() && g.players[1].lost, "four names: seat 0 wins");
}

#[test]
fn biovisionary_wins_at_any_end_step_with_four() {
    let mut g = game_with(2, 1);
    for _ in 0..3 {
        put(&mut g, 0, "Biovisionary");
    }
    advance(&mut g, |g| g.is_over() || g.turn == 4);
    assert!(!g.is_over());
    put(&mut g, 0, "Biovisionary");
    advance(&mut g, |g| g.is_over() || g.turn == 5);
    assert!(g.is_over() && g.players[1].lost, "at seat 1's end step");
}

#[test]
fn happily_ever_after_needs_all_three() {
    let mut g = game_with(2, 1);
    let h = hand(&mut g, 0, "Happily Ever After");
    let hands: Vec<usize> = (0..2).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, h, first);
    assert_eq!(g.players[1].life, 45);
    assert_eq!(hand_len(&g, 1), hands[1] + 1);
    for c in [
        "Serra Angel",
        "Phantom Warrior",
        "Typhoid Rats",
        "Goblin Guide",
        "Grizzly Bears",
        "Sol Ring",
    ] {
        put(&mut g, 0, c);
    }
    g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard); // instant; no sorcery yet: five types
    turn_of(&mut g, 5, 0);
    assert!(!g.is_over(), "five card types");
    g.add_card(0, cid("Divination"), Zone::Graveyard);
    advance(&mut g, |g| g.is_over() || g.turn == 8);
    assert!(g.is_over() && g.players[1].lost);
}

// ---- graveyards, hands, draws ----

#[test]
fn masters_councillors_counts_big_graveyards_and_mills_on_the_second_draw() {
    let mut g = game_with(2, 2);
    let m = put(&mut g, 0, "Master's Councillors");
    for _ in 0..7 {
        g.add_card(1, cid("Plains"), Zone::Graveyard);
    }
    assert_eq!(g.power(m), 3);
    let gy = g.players[1].graveyard.len();
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].graveyard.len(), gy + 3);
}

#[test]
fn thought_sponge_enters_with_the_most_an_opponent_drew_and_draws_its_power() {
    let mut g = game_with(2, 3);
    let s = hand(&mut g, 0, "Stroke of Genius");
    act(&mut g, Action::CastX(s, 2));
    run(&mut g, pick(vec![Target::Player(1)]));
    let sp = hand(&mut g, 0, "Thought Sponge");
    cast_with(&mut g, sp, first);
    assert_eq!(counters(&g, sp), 2);
    let h = hand_len(&g, 0);
    bolt(&mut g, Target::Object(sp));
    assert_eq!(zone(&g, sp), Zone::Graveyard);
    assert_eq!(
        hand_len(&g, 0),
        h + 3,
        "its power as it last existed: a 1/1 with two counters"
    );
}

#[test]
fn tales_of_the_ancestors_fills_each_hand_to_the_most() {
    let mut g = game_with(4, 2);
    for _ in 0..3 {
        g.add_card(2, cid("Plains"), Zone::Hand);
    }
    let t = hand(&mut g, 0, "Tales of the Ancestors");
    let most = (0..4).map(|p| hand_len(&g, p)).max().unwrap();
    cast_with(&mut g, t, first);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), most, "seat {p}");
    }
}

// ---- creatures you control ----

#[test]
fn archpriest_of_iona_counts_the_party() {
    let mut g = game_with(2, 1);
    let a = put(&mut g, 0, "Archpriest of Iona");
    assert_eq!(g.power(a), 1, "itself: a Cleric");
    with_types(&mut g, 0, &["Wizard", "Rogue"]);
    assert_eq!(g.power(a), 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    past_combat(&mut g);
    assert!(!g.keywords(bears).has(Keywords::FLYING), "no full party");
    let mut g = game_with(2, 1);
    let a = put(&mut g, 0, "Archpriest of Iona");
    with_types(&mut g, 0, &["Wizard", "Rogue", "Warrior"]);
    assert_eq!(g.power(a), 4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance_with(
        &mut g,
        |g| g.step == Step::Main2 && g.items.is_empty(),
        pick(vec![Target::Object(bears)]),
    );
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert_eq!(g.power(bears), 3);
}

#[test]
fn stirring_honormancer_takes_one_and_mills_the_rest() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears"); // with the Honormancer: X = 2
    let a = g.add_card(0, cid("Divination"), Zone::Library);
    let b = g.add_card(0, cid("Opt"), Zone::Library);
    let s = hand(&mut g, 0, "Stirring Honormancer");
    cast_with(&mut g, s, pick_card);
    let zones = [zone(&g, a), zone(&g, b)];
    assert!(zones.contains(&Zone::Hand) && zones.contains(&Zone::Graveyard));
}

#[test]
fn heroes_podium_pumps_legendary_creatures_by_the_others() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Heroes' Podium");
    let leg = typed(&mut g, "Test Legend", &["Human"], true);
    let a = put_def(&mut g, 0, leg);
    let b = put_def(&mut g, 0, leg);
    let c = put_def(&mut g, 0, leg);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put_def(&mut g, 1, leg);
    for x in [a, b, c] {
        assert_eq!((g.power(x), g.toughness(x)), (3, 3));
    }
    assert_eq!(g.power(bears), 2);
    assert_eq!(g.power(theirs), 1);
}

/// "You may reveal": the legendary creature card can be left with the rest.
#[test]
fn heroes_podium_look_is_optional() {
    let mut g = game_with(2, 2);
    let podium = put(&mut g, 0, "Heroes' Podium");
    let leg = typed(&mut g, "Test Legend", &["Human"], true);
    let card = g.add_card(0, leg, Zone::Library);
    act(
        &mut g,
        Action::ActivateX {
            id: podium,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(card)) {
            offered = l.clone();
            Action::No
        } else {
            l[0]
        }
    });
    assert!(offered.contains(&Action::No), "the reveal is optional");
    assert_eq!(zone(&g, card), Zone::Library, "left with the rest");
}

#[test]
fn gyome_makes_food_for_nontoken_creatures_that_entered() {
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Gyome, Master Chef");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    let r = hand(&mut g, 0, "Raise the Alarm");
    cast_with(&mut g, r, first);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn shaile_counters_creatures_that_entered_under_your_control_this_turn() {
    let mut g = game_with(2, 3);
    let s = put(&mut g, 0, "Shaile, Dean of Radiance");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    let old = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!((counters(&g, b), counters(&g, old), counters(&g, s)), (1, 0, 0));
}

#[test]
fn embrose_counters_and_burns_another_creature_and_draws_when_a_countered_one_dies() {
    let mut g = game_with(2, 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shaile, Dean of Radiance");
    assert!(g.def_of(c).modal_back);
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, first);
    let e = named(&g, 0, "Embrose, Dean of Shadow");
    assert_eq!(e.len(), 1, "the back face resolved");
    let e = e[0];
    g.objects[e.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(e, 0));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            offered = l.clone();
            Action::Target(Target::Object(bears))
        } else {
            l[0]
        }
    });
    assert!(
        !offered.contains(&Action::Target(Target::Object(e))),
        "another target creature"
    );
    assert_eq!(
        (counters(&g, bears), g.obj(bears).damage),
        (1, 2),
        "the counter, then 2 damage"
    );
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "a 3/3 with 2 damage lives");
    let before = hand_len(&g, 0);
    bolt(&mut g, Target::Object(bears));
    assert_eq!(
        hand_len(&g, 0),
        before + 1,
        "a creature you control with a +1/+1 counter died"
    );
    g.objects[theirs.0 as usize].counters = 1;
    let before = hand_len(&g, 0);
    bolt(&mut g, Target::Object(theirs));
    bolt(&mut g, Target::Object(theirs));
    assert_eq!(hand_len(&g, 0), before, "not one you don't control");
}

// ---- converge ----

/// A game where seat 0 has exactly these lands.
fn game_lands(lands: &[&str]) -> Game {
    let mut g = game_with(2, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

#[test]
fn sundering_archaic_exiles_up_to_the_colors_spent() {
    let mut g = game_lands(&["Plains", "Plains", "Island", "Island", "Swamp", "Swamp"]); // three colors
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let s = hand(&mut g, 0, "Sundering Archaic");
    act(&mut g, Action::Cast(s));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        offered.extend(l.iter().copied());
        if l.contains(&Action::Target(Target::Object(small))) {
            Action::Target(Target::Object(small))
        } else {
            l[0]
        }
    });
    assert!(!offered.contains(&Action::Target(Target::Object(big))));
    assert_eq!(zone(&g, small), Zone::Exile);
}

#[test]
fn transcendent_archaic_draws_by_colors_then_discards_two() {
    let mut g = game_lands(&["Plains", "Plains", "Plains", "Island", "Island", "Swamp", "Swamp"]);
    let t = hand(&mut g, 0, "Transcendent Archaic");
    let h = hand_len(&g, 0);
    cast_with(&mut g, t, yes_or_first);
    assert_eq!(hand_len(&g, 0), h - 1 + 3 - 2);
}

// ---- the cast spell's mana value ----

#[test]
fn hammerhead_tyrant_bounces_up_to_the_spells_mana_value() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Hammerhead Tyrant");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        offered.extend(l.iter().copied());
        if l.contains(&Action::Target(Target::Object(small))) {
            Action::Target(Target::Object(small))
        } else {
            l[0]
        }
    });
    assert!(!offered.contains(&Action::Target(Target::Object(big))));
    assert_eq!(zone(&g, small), Zone::Hand);
}

// ---- mana spent, cast from a graveyard ----

#[test]
fn molten_note_deals_the_mana_spent_and_untaps() {
    let mut g = game_with(2, 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let m = hand(&mut g, 0, "Molten Note");
    act(&mut g, Action::CastX(m, 2));
    run(&mut g, pick(vec![Target::Object(big)]));
    assert_eq!(g.objects[big.0 as usize].damage, 4);
    assert!(!tapped(&g, bears));
}

#[test]
fn recursive_recruitment_counters_only_from_the_graveyard() {
    let mut g = game_with(2, 3);
    let r = hand(&mut g, 0, "Recursive Recruitment");
    cast_with(&mut g, r, first);
    let cadets = tokens(&g, 0, "Cadet");
    assert_eq!(cadets.len(), 2);
    assert!(cadets.iter().all(|&c| counters(&g, c) == 0));
    for _ in 0..6 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    // Seven cards there before it's cast; six while it's on the stack: two counters each.
    act(&mut g, Action::CastFlashback(r));
    settle(&mut g);
    let cadets = tokens(&g, 0, "Cadet");
    assert_eq!(cadets.len(), 4);
    assert_eq!(cadets.iter().filter(|&&c| counters(&g, c) == 2).count(), 2);
}

// ---- discarded this way ----

#[test]
fn occult_epiphany_spirits_per_card_type_discarded() {
    let mut g = game_with(2, 3);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let o = hand(&mut g, 0, "Occult Epiphany");
    act(&mut g, Action::CastX(o, 2));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [
            Action::Pick(bears),
            Action::Pick(bolt),
            Action::Discard(bears),
            Action::Discard(bolt),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert_eq!(
        (zone(&g, bears), zone(&g, bolt)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 2);
    assert!(spirits
        .iter()
        .all(|&s| g.keywords(s).has(Keywords::FLYING) && g.colors_of(s)[0]));
}

#[test]
fn spellbound_dragon_gets_the_discarded_cards_mana_value() {
    let mut g = game_with(2, 1);
    let dragon = put(&mut g, 0, "Spellbound Dragon");
    let big = hand(&mut g, 0, "Colossal Dreadmaw");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(dragon));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(big), Action::Discard(big)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, big), Zone::Graveyard);
    assert_eq!(g.power(dragon), 3 + 6);
}

// ---- reveal ----

#[test]
fn audacious_reshapers_reveals_until_an_artifact() {
    let mut g = game_with(2, 2);
    let r = put(&mut g, 0, "Audacious Reshapers");
    let stone = put(&mut g, 0, "Mind Stone");
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let a = g.add_card(0, cid("Divination"), Zone::Library);
    let b = g.add_card(0, cid("Opt"), Zone::Library);
    let life = g.players[0].life;
    act(&mut g, Action::ActivateWith(r, 0, stone));
    settle(&mut g);
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(g.players[0].life, life - 3);
    assert!(g.players[0].library[..2].contains(&a) && g.players[0].library[..2].contains(&b));
}

#[test]
fn keen_duelist_against_a_non_adjacent_opponent() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Keen Duelist");
    advance(&mut g, |g| g.turn == 6);
    let mine = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let theirs = g.add_card(2, cid("Colossal Dreadmaw"), Zone::Library);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    advance_with(
        &mut g,
        |g| g.turn == 7 && g.step == Step::Main1,
        pick(vec![Target::Player(2)]),
    );
    assert_eq!(g.players[0].life, life[0] - 6);
    assert_eq!(g.players[2].life, life[2] - 2);
    assert_eq!((g.players[1].life, g.players[3].life), (life[1], life[3]));
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Hand, Zone::Hand));
}

// ---- support and guards ----

#[test]
fn every_lane_w5_cnt1_card_is_supported() {
    for name in bolt_cards::scripts::W5_CNT1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
}

#[test]
fn only_lane_w5_cnt1_cards_use_the_cnt1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_CNT1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_cnt1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.enters_counters,
                    f.subsystems.w3c_a
                );
                s.contains("LaneW5cCnt1") || s.contains("W5cCnt1")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane cnt1's pieces",
                d.name
            );
        }
    }
}
