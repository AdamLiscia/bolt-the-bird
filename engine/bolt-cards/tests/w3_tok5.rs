//! Cards push 3, token lane T5: the tokens it grew, against their printed text. The cards that make
//! them are other lanes', but for the three scripted in src/scripts/w3_tok5.rs. Helpers copied from tests/w3_tok3.rs.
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

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// A token as the card that makes it prints it.
struct Print {
    key: &'static str,
    /// A card in the pool that makes it, and the words of that card's text that describe it.
    maker: (&'static str, &'static str),
    name: &'static str,
    subtypes: &'static [&'static str],
    legendary: bool,
    artifact: bool,
    /// The letters of its colors.
    colors: &'static str,
    pt: (i32, i32),
    keywords: Keywords,
}

/// Taken from the cards' text.
fn prints() -> Vec<Print> {
    vec![
        Print {
            key: "angelo",
            maker: (
                "Rinoa Heartilly",
                "create Angelo, a legendary 1/1 green and white Dog creature token.",
            ),
            name: "Angelo",
            subtypes: &["Dog"],
            legendary: true,
            artifact: false,
            colors: "GW",
            pt: (1, 1),
            keywords: Keywords::NONE,
        },
        Print {
            key: "ninja_1_1_black",
            maker: ("Foot Mystic", "create a 1/1 black Ninja creature token."),
            name: "Ninja",
            subtypes: &["Ninja"],
            legendary: false,
            artifact: false,
            colors: "B",
            pt: (1, 1),
            keywords: Keywords::NONE,
        },
        Print {
            key: "insect_warrior_1_1_black_flying",
            maker: (
                "Lord Dregg, Insect Invader",
                "create a 1/1 black Insect Warrior creature token with flying.",
            ),
            name: "Insect Warrior",
            subtypes: &["Insect", "Warrior"],
            legendary: false,
            artifact: false,
            colors: "B",
            pt: (1, 1),
            keywords: Keywords::FLYING,
        },
        Print {
            key: "the_tiger_god",
            maker: ("White Tiger, Ava Ayala", "create The Tiger God, a legendary 4/4 green Cat God creature token with \"The Tiger God can't be blocked by more than one creature.\""),
            name: "The Tiger God",
            subtypes: &["Cat", "God"],
            legendary: true,
            artifact: false,
            colors: "G",
            pt: (4, 4),
            keywords: Keywords::NONE,
        },
        Print {
            key: "robot_villain_2_2_artifact",
            maker: ("Ultron Drone", "create a 2/2 colorless Robot Villain artifact creature token."),
            name: "Robot Villain",
            subtypes: &["Robot", "Villain"],
            legendary: false,
            artifact: true,
            colors: "",
            pt: (2, 2),
            keywords: Keywords::NONE,
        },
        Print {
            key: "leviathan_6_5_blue_hexproof",
            maker: ("Atlantis Attacks", "creates a 6/5 blue Leviathan creature token with hexproof."),
            name: "Leviathan",
            subtypes: &["Leviathan"],
            legendary: false,
            artifact: false,
            colors: "U",
            pt: (6, 5),
            keywords: Keywords::HEXPROOF,
        },
        Print {
            key: "ninja_turtle_spirit_1_1_white",
            maker: ("The Last Ronin's Technique", "Create three 1/1 white Ninja Turtle Spirit creature tokens."),
            name: "Ninja Turtle Spirit",
            subtypes: &["Ninja", "Turtle", "Spirit"],
            legendary: false,
            artifact: false,
            colors: "W",
            pt: (1, 1),
            keywords: Keywords::NONE,
        },
        Print {
            key: "ox_2_4_white",
            maker: ("Transmogrifying Wand", "creates a 2/4 white Ox creature token."),
            name: "Ox",
            subtypes: &["Ox"],
            legendary: false,
            artifact: false,
            colors: "W",
            pt: (2, 4),
            keywords: Keywords::NONE,
        },
    ]
}

/// The grown token `key` is exactly as printed (name, colors, types, P/T, keywords, no other
/// abilities), has its pool row, and no other token is the same. The quoted text is the maker's own.
fn matches_its_print(key: &str) {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let base = include_str!("../../../assets/CMD_oracle.json");
    let rows: Vec<serde_json::Value> = [base, ext]
        .iter()
        .flat_map(|j| serde_json::from_str::<Vec<serde_json::Value>>(j).unwrap())
        .collect();
    let mut found = 0;
    for p in prints().into_iter().filter(|p| p.key == key) {
        found += 1;
        let k = p.key;
        let (maker, words) = p.maker;
        let card = rows.iter().find(|r| r["name"] == maker);
        let text = card.unwrap_or_else(|| panic!("{maker}"))["oracle_text"].as_str();
        assert!(text.unwrap().contains(words), "{maker}: {words}");
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), &d.subtypes[..].join(" ")),
            (p.name, &p.subtypes.join(" ")),
            "{k}"
        );
        for (i, c) in "WUBRG".chars().enumerate() {
            assert_eq!(d.colors[i], p.colors.contains(c), "{k}: {c}");
        }
        assert_eq!((d.power, d.toughness), p.pt, "{k}");
        assert_eq!(d.keywords, p.keywords, "{k}");
        let t = d.types;
        assert!(t.creature && t.legendary == p.legendary, "{k}");
        assert_eq!(t.artifact, p.artifact, "{k}");
        assert!(!t.enchantment && !t.land && !t.planeswalker, "{k}");
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
        assert_eq!(d.zones.lph_max_one_blocker, k == "the_tiger_god", "{k}");
        let same = |x: &&bolt_core::CardDef| {
            x.token
                && (&x.name, &x.subtypes, x.colors) == (&d.name, &d.subtypes, d.colors)
                && (x.power, x.toughness, x.types, x.keywords) == (d.power, d.toughness, d.types, d.keywords)
        };
        assert_eq!(set.defs.iter().filter(same).count(), 1, "{k}: grown once");
    }
    assert_eq!(found, 1, "{key}");
}

/// The first push's three.
#[test]
fn w3_tok5_grown_tokens_match_their_print() {
    for key in ["angelo", "ninja_1_1_black", "insect_warrior_1_1_black_flying"] {
        matches_its_print(key);
    }
}

#[test]
fn the_tiger_god_matches_its_print() {
    matches_its_print("the_tiger_god");
}

#[test]
fn robot_villain_2_2_artifact_matches_its_print() {
    matches_its_print("robot_villain_2_2_artifact");
}

#[test]
fn leviathan_6_5_blue_hexproof_matches_its_print() {
    matches_its_print("leviathan_6_5_blue_hexproof");
}

#[test]
fn ninja_turtle_spirit_1_1_white_matches_its_print() {
    matches_its_print("ninja_turtle_spirit_1_1_white");
}

#[test]
fn ox_2_4_white_matches_its_print() {
    matches_its_print("ox_2_4_white");
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// CR 704.5j: a second Angelo under the same player leaves that player with one. The other player's
/// Angelo isn't counted, and neither is a second token that isn't legendary.
#[test]
fn a_second_angelo_triggers_the_legend_rule() {
    let mut g = game2();
    let mine = token(&mut g, 0, "angelo");
    let theirs = token(&mut g, 1, "angelo");
    let ninja = token(&mut g, 0, "ninja_1_1_black");
    let bear = put(&mut g, 0, "Grizzly Bears");
    for (what, name, want) in [(ninja, "Ninja", 2), (mine, "Angelo", 1)] {
        let c = hand(&mut g, 0, "Cackling Counterpart");
        cast_with(&mut g, c, pick(vec![obj(what)]));
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "resolved");
        assert_eq!(tokens(&g, 0, name).len(), want, "{name}");
        if name == "Ninja" {
            assert_eq!(tokens(&g, 0, "Angelo"), [mine], "one each is fine");
        }
    }
    assert!(!g.permanents(0).any(|x| x == mine), "the engine keeps the newest");
    assert_eq!(tokens(&g, 1, "Angelo"), [theirs], "the other player's stays");
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn insect_warriors_are_blocked_only_by_flyers() {
    let mut g = game2();
    let w = token(&mut g, 0, "insect_warrior_1_1_black_flying");
    let n = token(&mut g, 0, "ninja_1_1_black");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let flyer = token(&mut g, 1, "insect_warrior_1_1_black_flying");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(w));
    act(&mut g, Action::Attack(n));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    let block = |blocker, attacker| l.contains(&Action::Block { blocker, attacker });
    assert!(!block(bear, w) && block(flyer, w));
    assert!(block(bear, n) && block(flyer, n));
}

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
fn the_tiger_god_is_blocked_by_one_creature_but_not_two() {
    let mut g = game2();
    let tiger = token(&mut g, 0, "the_tiger_god");
    let ninja = token(&mut g, 0, "ninja_1_1_black");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(tiger));
    act(&mut g, Action::Attack(ninja));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let can = |g: &Game, blocker, attacker| g.legal_actions().contains(&Action::Block { blocker, attacker });
    assert!(can(&g, a, tiger) && can(&g, b, tiger), "either one may");
    act(
        &mut g,
        Action::Block {
            blocker: a,
            attacker: tiger,
        },
    );
    assert!(!can(&g, b, tiger), "not a second");
    assert!(can(&g, b, ninja), "it can still block something else");
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "the block happened");
    assert_eq!(life(&g), [40, 39], "only the Ninja got through");
}

// Parked: what's missing in the engine.
// Transmogrifying Wand: [needs:multiplayer] "Its controller creates" after Destroy must read the creature's last controller: Who::ControllerOf(0) gives a stolen creature's Ox to its owner (the ox_2_4_white token, the charge counters and the sorcery-timed ability exist)
