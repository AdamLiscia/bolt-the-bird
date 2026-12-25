//! Cards push 5, lane T (tokens): the tokens it grew, against their printed text, and the cards it scripted (src/scripts/w5_t.rs). Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

const C: [bool; 5] = [false; 5];
const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const B: [bool; 5] = [false, false, true, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const BG: [bool; 5] = [false, false, true, false, true];

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- The grown tokens ----

/// A token as the card that makes it prints it.
struct Print {
    key: &'static str,
    /// A card in the pool that makes it, and the words of that card's text that describe it.
    maker: (&'static str, &'static str),
    name: &'static str,
    subtypes: &'static [&'static str],
    colors: [bool; 5],
    pt: (i32, i32),
    keywords: Keywords,
    artifact: bool,
}

/// Taken from the cards' text.
fn prints() -> Vec<Print> {
    let p = |key, maker, name, subtypes, colors, pt, keywords, artifact| Print {
        key,
        maker,
        name,
        subtypes,
        colors,
        pt,
        keywords,
        artifact,
    };
    let (no, fly) = (Keywords::NONE, Keywords::FLYING);
    vec![
        p(
            "worm_1_1_black_green",
            (
                "Wriggling Grub",
                "create two 1/1 black and green Worm creature tokens.",
            ),
            "Worm",
            &["Worm"],
            BG,
            (1, 1),
            no,
            false,
        ),
        p(
            "serf_0_1_black",
            ("Sengir Autocrat", "create three 0/1 black Serf creature tokens."),
            "Serf",
            &["Serf"],
            B,
            (0, 1),
            no,
            false,
        ),
        p(
            "robot_1_1_artifact_flying",
            (
                "Robotics Mastery",
                "create two 1/1 colorless Robot artifact creature tokens with flying.",
            ),
            "Robot",
            &["Robot"],
            C,
            (1, 1),
            fly,
            true,
        ),
        p(
            "dinosaur_dragon_4_4_red_flying",
            (
                "Draconautics Engineer",
                "Create a 4/4 red Dinosaur Dragon creature token with flying.",
            ),
            "Dinosaur Dragon",
            &["Dinosaur", "Dragon"],
            R,
            (4, 4),
            fly,
            false,
        ),
        p(
            "zombie_1_1_white",
            ("Wizened Mentor", "you create a 1/1 white Zombie creature token."),
            "Zombie",
            &["Zombie"],
            W,
            (1, 1),
            no,
            false,
        ),
        p(
            "merfolk_1_1_blue",
            (
                "Namor, Atlantean King",
                "create a 1/1 blue Merfolk creature token.",
            ),
            "Merfolk",
            &["Merfolk"],
            U,
            (1, 1),
            no,
            false,
        ),
    ]
}

/// This lane's plain grown tokens are exactly as printed (name, colors, types, P/T, keywords, no
/// abilities), and each has its pool row. The quoted text is the maker's own.
#[test]
fn w5_t_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let base = include_str!("../../../assets/CMD_oracle.json");
    let rows: Vec<serde_json::Value> = [base, ext]
        .iter()
        .flat_map(|j| serde_json::from_str::<Vec<serde_json::Value>>(j).unwrap())
        .collect();
    for p in prints() {
        let k = p.key;
        let (maker, words) = p.maker;
        let card = rows.iter().find(|r| r["name"] == maker);
        let text = card.unwrap_or_else(|| panic!("{maker}"))["oracle_text"].as_str();
        assert!(text.unwrap().contains(words), "{maker}: {words}");
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" ")),
            (p.name, p.subtypes.join(" ")),
            "{k}"
        );
        assert_eq!(d.colors, p.colors, "{k}");
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && !t.legendary && t.artifact == p.artifact, "{k}");
        assert!(!t.enchantment && !t.land && !t.planeswalker, "{k}");
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
    }
}

// ---- The cards whose token was already grown ----

/// Rinoa cast by seat 0 of four (Angelo with her), a Bears beside them, then seat 0's next turn:
/// she attacks seat 2, whose own three creatures mustn't count. The trigger is on the stack, aimed
/// at the Bears.
fn rinoa_attacks_seat_two() -> (Game, ObjId, ObjId, ObjId) {
    let mut g = game_n(4);
    g.multi_combat = true;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = [2, 2, 2, 1, 3]
        .into_iter()
        .map(|q| put(&mut g, q, "Grizzly Bears"))
        .collect();
    let rinoa = hand(&mut g, 0, "Rinoa Heartilly");
    cast_with(&mut g, rinoa, first);
    let angelo = tokens(&g, 0, "Angelo");
    assert_eq!(angelo.len(), 1, "one Angelo");
    assert_eq!(g.obj(angelo[0]).def, grown("angelo"));
    for q in 1..4 {
        assert!(tokens(&g, q, "Angelo").is_empty(), "seat {q}");
    }
    turn_of(&mut g, 7, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(rinoa, 2));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && offered.contains(&angelo[0]));
    assert!(!offered.contains(&rinoa), "another");
    assert!(theirs.iter().all(|x| !offered.contains(x)), "you control");
    act(&mut g, Action::Target(obj(bear)));
    assert_eq!(g.power(bear), 2, "not before it resolves");
    (g, rinoa, angelo[0], bear)
}

#[test]
fn rinoa_brings_angelo_and_pumps_by_only_your_creatures() {
    supported("Rinoa Heartilly");
    let (mut g, rinoa, angelo, bear) = rinoa_attacks_seat_two();
    settle(&mut g);
    // Rinoa, Angelo and the Bears; not the five creatures of the other three seats.
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    assert_eq!((g.power(rinoa), g.toughness(rinoa)), (4, 4));
    assert_eq!((g.power(angelo), g.toughness(angelo)), (1, 1));
    turn_of(&mut g, 8, 1);
    assert_eq!(life(&g), [40, 40, 36, 40], "only seat 2 was attacked");
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2), "until end of turn");
}

#[test]
fn rinoa_counts_your_creatures_as_the_trigger_resolves() {
    let (mut g, _, angelo, bear) = rinoa_attacks_seat_two();
    murder(&mut g, angelo, first);
    assert!(tokens(&g, 0, "Angelo").is_empty());
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4), "Rinoa and the Bears");
}

#[test]
fn eager_glyphmage_brings_one_flying_inkling() {
    supported("Eager Glyphmage");
    let mut g = game2();
    let c = hand(&mut g, 0, "Eager Glyphmage");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    let made = tokens(&g, 0, "Inkling");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("inkling_1_1_white_black_flying"));
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
    assert!(g.keywords(made[0]).has(Keywords::FLYING));
    assert!(tokens(&g, 1, "Inkling").is_empty());
}

/// Seat 1's board for Mutant Chain Reaction: what it can take, then what it can't.
fn chain_reaction_board(g: &mut Game) -> (Vec<ObjId>, Vec<ObjId>) {
    let good = [
        "Sol Ring",
        "Glorious Anthem",
        "Serra Angel",
        "Steel Wall",
        "Ornithopter",
    ];
    let good = good.iter().map(|n| put(g, 1, n)).collect();
    let bear = put(g, 1, "Grizzly Bears");
    let land = named(g, 1, "Plains")[0];
    (good, vec![bear, land])
}

fn one_mutagen(g: &Game) {
    let made = tokens(g, 0, "Mutagen");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("mutagen"));
    assert!(tokens(g, 1, "Mutagen").is_empty(), "the caster's");
}

#[test]
fn mutant_chain_reaction_destroys_each_kind_of_target() {
    supported("Mutant Chain Reaction");
    // An artifact, an enchantment, a flyer, an artifact creature without flying, and one with it.
    for i in 0..5 {
        let mut g = game2();
        let (good, bad) = chain_reaction_board(&mut g);
        let c = hand(&mut g, 0, "Mutant Chain Reaction");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(good.iter().all(|x| offered.contains(x)), "{offered:?}");
        assert!(bad.iter().all(|x| !offered.contains(x)), "{offered:?}");
        act(&mut g, Action::Target(obj(good[i])));
        settle(&mut g);
        for (k, &x) in good.iter().enumerate() {
            let want = if k == i {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(x).zone, want, "target {i}, permanent {k}");
        }
        assert!(bad.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
        one_mutagen(&g);
    }
}

#[test]
fn mutant_chain_reaction_with_no_target_still_makes_the_mutagen() {
    // Declined with targets there, and cast with none on the battlefield.
    for board in [true, false] {
        let mut g = game2();
        let good = if board {
            chain_reaction_board(&mut g).0
        } else {
            vec![]
        };
        let c = hand(&mut g, 0, "Mutant Chain Reaction");
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g).is_empty(), !board);
        act(&mut g, Action::No); // asked even with nothing to target
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "resolved");
        assert!(good.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
        one_mutagen(&g);
    }
}

/// CR 608.2b: its only target gone, the spell doesn't resolve, so there's no Mutagen either.
#[test]
fn mutant_chain_reaction_does_nothing_if_its_target_is_gone() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Mutant Chain Reaction");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(angel)));
    murder(&mut g, angel, first);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Mutagen").is_empty());
}

#[test]
fn eusocial_engineering_makes_a_robot_on_your_landfall_only() {
    supported("Eusocial Engineering");
    let mut g = game2();
    let c = hand(&mut g, 0, "Eusocial Engineering");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Robot").is_empty());
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    let made = tokens(&g, 0, "Robot");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("robot_2_2_artifact"));
    assert!(g.types_of(made[0]).artifact && g.types_of(made[0]).creature);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(theirs));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Robot").len(), 1, "an opponent's land");
}

#[test]
fn eusocial_engineering_warps_for_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eusocial Engineering");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Robot").len(), 1);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(c).zone, Zone::Exile, "warped");
}

#[test]
fn knight_luminary_brings_a_human_soldier_and_warps() {
    supported("Knight Luminary");
    for warp in [false, true] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Knight Luminary");
        act(
            &mut g,
            if warp {
                Action::CastAlternative(c)
            } else {
                Action::Cast(c)
            },
        );
        settle(&mut g);
        let made = tokens(&g, 0, "Human Soldier");
        assert_eq!(made.len(), 1);
        assert_eq!(g.obj(made[0]).def, grown("human_soldier_1_1_white"));
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
        assert_eq!(g.colors_of(made[0]), W);
        advance(&mut g, |g| g.active == 1);
        let want = if warp { Zone::Exile } else { Zone::Battlefield };
        assert_eq!(g.obj(c).zone, want, "warp {warp}");
        assert_eq!(tokens(&g, 0, "Human Soldier").len(), 1, "the token stays");
    }
}

#[test]
fn endless_foot_assault_sends_a_ninja_at_each_opponent() {
    supported("Endless Foot Assault");
    for seats in [2usize, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let foot = hand(&mut g, 0, "Endless Foot Assault");
        act(&mut g, Action::CastX(foot, 1)); // squad paid once
        settle(&mut g);
        assert_eq!(named(&g, 0, "Endless Foot Assault").len(), 2);
        let q = (seats - 2).max(1); // 4 seats: seat 2, not next to the attacker
        attack_with(&mut g, &[bears], q, first);
        let ninjas = tokens(&g, 0, "Ninja");
        assert_eq!(ninjas.len(), 2 * (seats - 1), "{seats} seats: two Assaults");
        assert!(ninjas.iter().all(|&x| g.obj(x).tapped && g.colors_of(x) == B));
        finish_combat(&mut g);
        for p in 1..seats {
            // The Bears (2) at seat q; two Ninjas (1 each) at every opponent.
            let want = if p == q { 36 } else { 38 };
            assert_eq!(life(&g)[p], want, "{seats} seats, player {p}");
        }
    }
}

#[test]
fn roadkill_rodney_brings_copies_that_make_mutagen() {
    supported("Roadkill Rodney");
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let rodney = hand(&mut g, 0, "Roadkill Rodney");
        act(&mut g, Action::CastX(rodney, 2));
        settle(&mut g);
        let all = named(&g, 0, "Roadkill Rodney");
        assert_eq!(all.len(), 3, "squad paid twice");
        assert!(all.iter().all(|&x| g.keywords(x).has(Keywords::DEATHTOUCH)));
        for &x in &all {
            g.objects[x.0 as usize].since_turn = 0;
        }
        attack_with(&mut g, &all, q, first);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 34);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 3, "{seats} seats");
        for p in 1..seats {
            assert!(tokens(&g, p, "Mutagen").is_empty());
        }
    }
}

// ---- The cards whose token this lane grew ----

#[test]
fn wriggling_grub_leaves_two_worms() {
    supported("Wriggling Grub");
    let mut g = game2();
    let grub = put(&mut g, 0, "Wriggling Grub");
    murder(&mut g, grub, first);
    let worms = tokens(&g, 0, "Worm");
    assert_eq!(worms.len(), 2);
    for w in worms {
        assert_eq!(g.obj(w).def, grown("worm_1_1_black_green"));
        assert_eq!(g.colors_of(w), BG);
        assert_eq!((g.power(w), g.toughness(w)), (1, 1));
    }
    assert!(tokens(&g, 1, "Worm").is_empty());
}

#[test]
fn sengir_autocrat_takes_every_serf_with_it() {
    supported("Sengir Autocrat");
    let mut g = game2();
    let theirs = token(&mut g, 1, "serf_0_1_black");
    let c = hand(&mut g, 0, "Sengir Autocrat");
    cast_with(&mut g, c, first);
    let serfs = tokens(&g, 0, "Serf");
    assert_eq!(serfs.len(), 3);
    assert!(serfs
        .iter()
        .all(|&x| g.colors_of(x) == B && (g.power(x), g.toughness(x)) == (0, 1)));
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, c, first);
    assert!(tokens(&g, 0, "Serf").is_empty());
    assert_ne!(g.obj(theirs).zone, Zone::Battlefield, "an opponent's Serf too");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn robotics_mastery_makes_two_robots_and_pumps() {
    supported("Robotics Mastery");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Robotics Mastery");
    assert!(g.def_of(aura).keywords.has(Keywords::FLASH));
    act(&mut g, Action::Cast(aura));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    let robots = tokens(&g, 0, "Robot");
    assert_eq!(robots.len(), 2);
    for r in robots {
        assert_eq!(g.obj(r).def, grown("robot_1_1_artifact_flying"));
        assert!(g.types_of(r).artifact && g.types_of(r).creature);
        assert_eq!((g.power(r), g.toughness(r)), (1, 1));
        assert!(g.keywords(r).has(Keywords::FLYING));
        assert_eq!(g.colors_of(r), C);
    }
}

#[test]
fn draconautics_engineer_exhausts_each_ability_once() {
    supported("Draconautics Engineer");
    let mut g = game2();
    let eng = put(&mut g, 0, "Draconautics Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(eng, 0));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.keywords(eng).has(Keywords::HASTE), "other creatures");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
    assert_eq!((g.power(eng), g.toughness(eng)), (3, 3));
    assert!(!g.legal_actions().contains(&Action::Activate(eng, 0)), "once");
    act(&mut g, Action::Activate(eng, 1));
    settle(&mut g);
    let dragon = tokens(&g, 0, "Dinosaur Dragon");
    assert_eq!(dragon.len(), 1);
    assert_eq!(g.obj(dragon[0]).def, grown("dinosaur_dragon_4_4_red_flying"));
    assert_eq!((g.power(dragon[0]), g.toughness(dragon[0])), (4, 4));
    assert!(g.keywords(dragon[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(dragon[0]), R);
    assert!(!g.legal_actions().contains(&Action::Activate(eng, 1)), "once");
    turn_of(&mut g, 5, 0);
    assert!(!g.keywords(bears).has(Keywords::HASTE), "until end of turn");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(eng, 0)) && !l.contains(&Action::Activate(eng, 1)));
}

/// Seat `p` activates its Mind Stone's draw ability (not a mana ability) and it resolves.
fn mind_stone(g: &mut Game, stone: ObjId) {
    let a = Action::Activate(stone, 0);
    assert!(g.legal_actions().contains(&a), "{:?}", g.legal_actions());
    act(g, a);
    settle(g);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
}

#[test]
fn wizened_mentor_answers_an_opponents_activation_once_each_turn() {
    supported("Wizened Mentor");
    let mut g = multi(4);
    put(&mut g, 0, "Wizened Mentor");
    let mine = put(&mut g, 0, "Mind Stone");
    mind_stone(&mut g, mine);
    assert!(tokens(&g, 0, "Zombie").is_empty(), "your own activation");
    // Seat 2, not next to seat 0, twice on its turn: one Zombie.
    let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Mind Stone")).collect();
    turn_of(&mut g, 5, 2);
    mind_stone(&mut g, stones[0]);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("zombie_1_1_white"));
    assert_eq!(g.colors_of(made[0]), W);
    mind_stone(&mut g, stones[1]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "once each turn");
    assert!((1..4).all(|q| tokens(&g, q, "Zombie").is_empty()));
    turn_of(&mut g, 9, 2);
    mind_stone(&mut g, stones[2]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2, "a new turn");
}

#[test]
fn namor_makes_merfolk_for_your_noncreature_spells() {
    supported("Namor, Atlantean King");
    let mut g = multi(4);
    put(&mut g, 0, "Namor, Atlantean King");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Merfolk").is_empty(), "a creature spell");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(2)]));
    let stone = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, stone, first);
    let made = tokens(&g, 0, "Merfolk");
    assert_eq!(made.len(), 2);
    for &m in &made {
        assert_eq!(g.obj(m).def, grown("merfolk_1_1_blue"));
        assert_eq!((g.power(m), g.toughness(m)), (1, 1));
        assert_eq!(g.colors_of(m), U);
    }
    assert!((1..4).all(|q| tokens(&g, q, "Merfolk").is_empty()));
}

#[test]
fn namor_helps_only_the_others_attacking_the_player_with_more_life() {
    // (the attacked player's life, whether the others get +2/+0); you have 40.
    for (theirs, pumped) in [(41, true), (40, false)] {
        let mut g = multi(4);
        let namor = put(&mut g, 0, "Namor, Atlantean King");
        let v: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        g.players[1].life = 50; // attacked too, but not by Namor
        g.players[2].life = theirs;
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        for (a, q) in [(namor, 2), (v[0], 2), (v[1], 1)] {
            act(&mut g, Action::AttackPlayer(a, q));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let of = |g: &Game| -> Vec<i32> { v.iter().map(|&x| g.power(x)).collect() };
        assert_eq!(of(&g), vec![if pumped { 4 } else { 2 }, 2], "{theirs}");
        assert_eq!(g.power(namor), 2, "other creatures");
        turn_of(&mut g, 4, 1);
        assert_eq!(of(&g), vec![2, 2], "until end of turn");
    }
}

#[test]
fn every_lane_w5_t_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_T_SCRIPTED {
        supported(name);
    }
}
