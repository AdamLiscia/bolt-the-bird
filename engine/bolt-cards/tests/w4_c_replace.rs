//! Cards push 4, engine lane replace: "instead" effects (CR 614). Scripts: src/scripts/w4_c_replace.rs.
//! Engine piece: bolt-core/src/game/w4c_replace.rs. Helpers copied from handoff/push4/test_helpers.rs.
//!
//! Parked:
// The Water Crystal: [needs:choice] replacement order on a mill amount (Bruvac the Grandiloquent on the same player)
// The Darkness Crystal: [needs:other] a target "creature card exiled with" the source, in exile
// Topography Tracker: [needs:token=Map]
// Twinning Staff: [needs:copy] one more copy of a spell, with new targets
// Donatello: [needs:token=Mutagen]
// Fear of Sleep Paralysis: [needs:counters] "can't be removed" for stun counters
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target,
    W4cReplaceAsk as Ask, Zone,
};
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

// ---------------------------------------------------------------- lane helpers

/// The lane question pending, and who answers it.
fn asked(g: &Game) -> Option<(usize, Ask)> {
    match (&g.pending, &g.decision) {
        (
            Pending::Decide(q),
            Some(Decision::LpPbAsk {
                player,
                why: LpPbWhy::W4cReplacePick(k),
                ..
            }),
        ) => {
            assert_eq!(q, player);
            Some((*q, *k))
        }
        _ => None,
    }
}

/// Passes priority until something is asked or nothing is left to resolve.
fn go(g: &mut Game) {
    let mut guard = 0;
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        guard += 1;
        assert!(guard < 200);
        act(g, Action::PassPriority);
    }
}

fn cast_at(g: &mut Game, card: ObjId, at: Target) {
    act(g, Action::Cast(card));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(at));
    }
    go(g);
}

/// Seat 0 casts a new `name` without targets, up to its first question.
fn cast_name(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    go(g);
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

#[test]
fn every_scripted_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_REPLACE_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- other cards are unchanged

/// Plays a game past the lane's hooks on tokens, surveil, draws, counters, deaths and lost games, and
/// records each stop's legal actions. `short_traces` has the rest.
fn trace(lane: bool) -> Vec<String> {
    let mut g = game2();
    // The same objects either way; only the lane's card turns its hooks on.
    g.add_card(
        1,
        cid(if lane { "Syncopate" } else { "Counterspell" }),
        Zone::Exile,
    );
    let mut v = Vec::new();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    put(&mut g, 0, "Chatterfang, Squirrel General");
    put(&mut g, 0, "Hardened Scales");
    put(&mut g, 0, "Alhammarret's Archive");
    put(&mut g, 0, "The Golden Throne");
    put(&mut g, 1, "Blood Artist");
    put(&mut g, 1, "Dauthi Voidwalker");
    put(&mut g, 1, "Llanowar Elves");
    graveyard(&mut g, 0, "Life from the Loam");
    let hands: Vec<ObjId> = [
        "Dragon Fodder",
        "Consider",
        "Walking Ballista",
        "Divination",
        "Wrath of God",
        "Lightning Bolt",
    ]
    .iter()
    .map(|n| hand(&mut g, 0, n))
    .collect();
    let mut step = 0usize;
    let mut answer = |g: &Game, v: &mut Vec<String>| {
        let l = g.legal_actions();
        v.push(format!("{:?} {:?} {:?}", g.pending, g.decision, l));
        step += 1;
        l[step % l.len()] // a different answer each time, the same in both games
    };
    for (i, &c) in hands.iter().enumerate() {
        for p in 0..2 {
            for x in g.permanents(p).collect::<Vec<_>>() {
                g.objects[x.0 as usize].tapped = false;
            }
        }
        if i == 5 {
            g.players[1].life = 3;
            g.players[0].life = 0; // The Golden Throne
        }
        let a = if i == 2 {
            Action::CastX(c, 2)
        } else {
            Action::Cast(c)
        };
        if !g.legal_actions().contains(&a) {
            v.push(format!("{c:?} can't be cast"));
            continue;
        }
        act(&mut g, a);
        let mut guard = 0;
        while !g.is_over()
            && (!g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)))
        {
            guard += 1;
            assert!(guard < 500);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => answer(&g, &mut v),
            };
            act(&mut g, a);
        }
        let counters: Vec<i32> = g.battlefield.iter().map(|&x| g.obj(x).counters).collect();
        v.push(format!(
            "{:?} {:?} {:?} {counters:?}",
            life(&g),
            g.battlefield,
            g.exiled_with
        ));
        if g.is_over() {
            break;
        }
    }
    v
}

/// Short games past the other hooks: a "sacrifice a Goblin" cost, a draw step's dredge, a pact not
/// paid for, and Out of the Tombs with and without a creature card.
fn short_traces(lane: bool) -> Vec<String> {
    let marked = || {
        let mut g = game2();
        g.add_card(
            1,
            cid(if lane { "Syncopate" } else { "Counterspell" }),
            Zone::Exile,
        );
        g
    };
    let mut v = Vec::new();
    let note = |g: &Game, v: &mut Vec<String>| {
        v.push(format!(
            "{:?} {} {:?} {:?} {:?} {:?}",
            life(g),
            g.turn,
            g.step,
            g.pending,
            g.decision,
            g.legal_actions()
        ));
    };
    let play_on = |g: &mut Game, v: &mut Vec<String>, turn: u32| {
        let mut guard = 0;
        while !g.is_over() && !(g.turn == turn && g.step == Step::Main1) {
            guard += 1;
            assert!(guard < 500);
            note(g, v);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => no_or_first(g),
            };
            act(g, a);
        }
        v.push(format!("{} {:?} {:?}", g.is_over(), life(g), g.players[0].hand));
    };

    let mut g = marked();
    let gang = put(&mut g, 0, "Siege-Gang Commander");
    settle(&mut g);
    note(&g, &mut v);
    assert!(v[0].contains(&format!("ActivateWith({gang:?}")), "{v:?}");
    graveyard(&mut g, 0, "Life from the Loam");
    play_on(&mut g, &mut v, 5);
    assert!(v.iter().any(|x| x.contains("Dredge")), "a draw step's dredge");

    let mut g = marked();
    let draw = hand(&mut g, 0, "Divination");
    let pact = hand(&mut g, 0, "Pact of Negation");
    act(&mut g, Action::Cast(draw));
    act(&mut g, Action::Cast(pact));
    run(&mut g, pick(vec![Target::Object(draw)]));
    play_on(&mut g, &mut v, 6);
    assert!(g.is_over(), "the pact wasn't paid for");

    let mut g = marked();
    let lives = put(&mut g, 0, "Nine Lives");
    let within = hand(&mut g, 0, "Beast Within");
    act(&mut g, Action::Cast(within));
    run(&mut g, pick(vec![Target::Object(lives)]));
    v.push(format!("{} {:?}", g.is_over(), g.battlefield));
    assert!(g.is_over(), "Nine Lives: you lose the game");

    for creature in [true, false] {
        let mut g = marked();
        put(&mut g, 0, "Out of the Tombs");
        if creature {
            graveyard(&mut g, 0, "Llanowar Elves");
        }
        for c in std::mem::take(&mut g.players[0].library) {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        let think = hand(&mut g, 0, "Think Twice");
        act(&mut g, Action::Cast(think));
        go(&mut g);
        if !g.is_over() {
            note(&g, &mut v);
        }
        v.push(format!("{} {:?}", g.is_over(), g.battlefield));
    }
    v
}

#[test]
fn games_without_a_replacement_of_the_lanes_play_as_before() {
    let mut g = game2();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    assert!(!g.w4r.on, "off without one of the lane's cards");
    hand(&mut g, 1, "Syncopate");
    assert!(g.w4r.on);
    let (off, on) = (trace(false), trace(true));
    assert!(off.len() >= 12, "{off:?}");
    for (a, b) in off.iter().zip(&on) {
        assert_eq!(a, b);
    }
    assert_eq!(off.len(), on.len());
    let (off, on) = (short_traces(false), short_traces(true));
    for (a, b) in off.iter().zip(&on) {
        assert_eq!(a, b);
    }
    assert_eq!(off.len(), on.len());
}

#[test]
fn jinnie_fay_alone_is_unchanged_with_the_hooks_on() {
    for (mode, name) in [(0, "Goblin"), (1, "Cat"), (2, "Dog")] {
        let mut g = game2();
        put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
        hand(&mut g, 1, "Syncopate");
        cast_name(&mut g, "Dragon Fodder");
        assert!(matches!(g.decision, Some(Decision::LpJnTokensInstead { .. })));
        act(&mut g, Action::Mode(mode));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, name).len(), 2);
    }
}

// ---------------------------------------------------------------- Divine Visitation

#[test]
fn divine_visitation_makes_creature_tokens_angels() {
    let mut g = multi(4);
    put(&mut g, 0, "Divine Visitation");
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), None);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 2);
    assert!(tokens(&g, 0, "Goblin").is_empty());
    for a in angels {
        assert_eq!((g.power(a), g.toughness(a)), (4, 4));
        assert_eq!(g.colors_of(a), [true, false, false, false, false]);
        assert!(g.keywords(a).has(Keywords::FLYING) && g.keywords(a).has(Keywords::VIGILANCE));
        assert!(!g.has_subtype(a, "Goblin"));
    }
    // Treasures aren't creatures.
    let score = hand(&mut g, 0, "Big Score");
    let plains = hand(&mut g, 0, "Plains");
    act(&mut g, Action::CastWith(score, plains));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    // Another player's tokens stay as they are.
    let elf = put(&mut g, 2, "Llanowar Elves");
    let within = hand(&mut g, 0, "Beast Within");
    cast_at(&mut g, within, Target::Object(elf));
    settle(&mut g);
    assert_eq!(tokens(&g, 2, "Beast").len(), 1, "seat 2's token");
    assert_eq!(tokens(&g, 0, "Angel").len(), 2);
}

/// An X/X token is a 4/4 Angel too: X was the size of the token it would have been.
#[test]
fn divine_visitation_with_an_x_x_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Divine Visitation");
        put(&mut g, 0, "Metallurgic Summonings");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, bolt, Target::Player(n - 1));
        settle(&mut g);
        assert!(tokens(&g, 0, "Construct").is_empty());
        let angels = tokens(&g, 0, "Angel");
        assert_eq!(angels.len(), 1, "{n} seats");
        assert_eq!((g.power(angels[0]), g.toughness(angels[0])), (4, 4), "{n} seats");
        // With X 0 it lives.
        let typhoon = hand(&mut g, 0, "Shark Typhoon");
        act(
            &mut g,
            Action::ActivateX {
                id: typhoon,
                n: 0,
                victim: None,
                x: 0,
            },
        );
        settle(&mut g);
        assert!(tokens(&g, 0, "Shark").is_empty());
        let angels = tokens(&g, 0, "Angel");
        assert_eq!(angels.len(), 2, "{n} seats");
        for a in angels {
            assert_eq!((g.power(a), g.toughness(a)), (4, 4), "{n} seats");
        }
    }
}

#[test]
fn divine_visitation_and_added_tokens() {
    for (answer, angels, squirrels) in [(Action::Yes, 4, 0), (Action::No, 2, 2)] {
        let mut g = game2();
        put(&mut g, 0, "Divine Visitation");
        put(&mut g, 0, "Chatterfang, Squirrel General");
        cast_name(&mut g, "Dragon Fodder");
        assert_eq!(asked(&g), Some((0, Ask::TokenScope)));
        act(&mut g, answer);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Angel").len(), angels);
        assert_eq!(tokens(&g, 0, "Squirrel").len(), squirrels);
    }
    // Next to Treasures the Squirrels are the only creature tokens: nothing to ask.
    let mut g = game2();
    put(&mut g, 0, "Divine Visitation");
    put(&mut g, 0, "Chatterfang, Squirrel General");
    let score = hand(&mut g, 0, "Big Score");
    let plains = hand(&mut g, 0, "Plains");
    act(&mut g, Action::CastWith(score, plains));
    go(&mut g);
    assert_eq!(asked(&g), None);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(tokens(&g, 0, "Angel").len(), 2);
}

#[test]
fn divine_visitation_with_jinnie_fay() {
    // Creature tokens: the Angels first, then Jinnie Fay's Cats if her controller wants them.
    for (mode, name) in [(0, "Angel"), (1, "Cat")] {
        let mut g = game2();
        put(&mut g, 0, "Divine Visitation");
        put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
        cast_name(&mut g, "Dragon Fodder");
        assert!(matches!(g.decision, Some(Decision::LpJnTokensInstead { .. })));
        act(&mut g, Action::Mode(mode));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, name).len(), 2);
    }
    // Treasures: Divine Visitation applies only once they're Cats (CR 616.1f), and then it must.
    for (mode, name) in [(0, "Treasure"), (1, "Angel"), (2, "Angel")] {
        let mut g = game2();
        put(&mut g, 0, "Divine Visitation");
        put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
        let score = hand(&mut g, 0, "Big Score");
        let plains = hand(&mut g, 0, "Plains");
        act(&mut g, Action::CastWith(score, plains));
        go(&mut g);
        act(&mut g, Action::Mode(mode));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, name).len(), 2);
    }
}

// ---------------------------------------------------------------- Esix, Moonlit Meditation

#[test]
fn esix_copies_a_creature_with_the_first_tokens() {
    let mut g = multi(4);
    let esix = put(&mut g, 0, "Esix, Fractal Bloom");
    let titan = put(&mut g, 2, "Grave Titan");
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(titan)) && l.contains(&Action::No));
    assert!(!l.contains(&Action::Pick(esix)), "other than Esix");
    assert_eq!(l.len(), 2, "not the tokens themselves: {l:?}");
    act(&mut g, Action::Pick(titan));
    settle(&mut g);
    let titans = tokens(&g, 0, "Grave Titan");
    assert_eq!(titans.len(), 2);
    assert_eq!(g.power(titans[0]), 6);
    // Each one entered: two Zombies each, which weren't the first tokens of the turn.
    assert_eq!(tokens(&g, 0, "Zombie").len(), 4);
    assert!(tokens(&g, 0, "Goblin").is_empty());
}

#[test]
fn esix_only_the_first_time_and_only_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Esix, Fractal Bloom");
    put(&mut g, 1, "Grave Titan");
    cast_name(&mut g, "Dragon Fodder");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), None, "the second time this turn");
    assert_eq!(tokens(&g, 0, "Goblin").len(), 4);
    turn_of(&mut g, 4, 1);
    let warriors = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::CastX(warriors, 2));
    go(&mut g);
    assert_eq!(asked(&g), None, "not Esix's controller's turn");
    assert_eq!(tokens(&g, 0, "Warrior").len(), 2);
}

#[test]
fn esix_and_divine_visitation_in_the_order_chosen() {
    for esix_first in [true, false] {
        let mut g = game2();
        let esix = put(&mut g, 0, "Esix, Fractal Bloom");
        let visitation = put(&mut g, 0, "Divine Visitation");
        let titan = put(&mut g, 1, "Grave Titan");
        cast_name(&mut g, "Dragon Fodder");
        assert_eq!(asked(&g), Some((0, Ask::TokenOrder)));
        act(&mut g, Action::Pick(if esix_first { esix } else { visitation }));
        assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
        act(&mut g, Action::Pick(titan));
        settle(&mut g);
        let (titans, angels) = if esix_first { (0, 2) } else { (2, 4) };
        assert_eq!(tokens(&g, 0, "Grave Titan").len(), titans);
        assert_eq!(
            tokens(&g, 0, "Angel").len(),
            angels,
            "the Titans' own Zombies are Angels too"
        );
    }
}

#[test]
fn moonlit_meditation_copies_the_enchanted_permanent() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let aura = hand(&mut g, 0, "Moonlit Meditation");
    act(&mut g, Action::Cast(aura));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert!(!object_targets(&g).contains(&theirs), "you control");
        act(&mut g, Action::Target(Target::Object(ring)));
    }
    settle(&mut g);
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
    assert_eq!(g.legal_actions(), vec![Action::No, Action::Pick(ring)]);
    act(&mut g, Action::Pick(ring));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 2);
    assert!(tokens(&g, 0, "Goblin").is_empty());
    // On another player's turn too.
    turn_of(&mut g, 4, 1);
    let warriors = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::CastX(warriors, 1));
    go(&mut g);
    assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
    act(&mut g, Action::Pick(ring));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 3);
}

/// `t` is a copy of a face-down creature: a face-up 2/2 with no name or text (CR 708.2). Nothing about it
/// tells which card is hidden.
fn is_a_blank(g: &Game, t: ObjId, hidden: &str) {
    assert_eq!((g.power(t), g.toughness(t)), (2, 2));
    assert_eq!(g.def_of(t).name, "");
    assert_eq!(g.colors_of(t), [false; 5]);
    assert!(g.types_of(t).creature && g.def_of(t).triggers.is_empty());
    assert!(g.is_token(t) && !g.obj(t).face_down);
    assert_ne!(g.obj(t).def, cid(hidden));
}

#[test]
fn esix_copying_a_face_down_creature_doesnt_show_the_card() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Esix, Fractal Bloom");
        let titan = put(&mut g, q, "Grave Titan");
        g.objects[titan.0 as usize].face_down = true;
        cast_name(&mut g, "Dragon Fodder");
        assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
        act(&mut g, Action::Pick(titan));
        settle(&mut g);
        let made = tokens(&g, 0, "");
        assert_eq!(made.len(), 2, "{n} seats");
        for t in made {
            is_a_blank(&g, t, "Grave Titan");
        }
        assert!(tokens(&g, 0, "Zombie").is_empty(), "no Grave Titan entered");
        assert!(tokens(&g, 0, "Goblin").is_empty());
        assert!(g.obj(titan).face_down && g.obj(titan).def == cid("Grave Titan"));
    }
}

#[test]
fn moonlit_meditation_copying_a_face_down_creature_doesnt_show_the_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let titan = put(&mut g, 0, "Grave Titan");
        g.objects[titan.0 as usize].face_down = true;
        let aura = hand(&mut g, 0, "Moonlit Meditation");
        cast_at(&mut g, aura, Target::Object(titan));
        settle(&mut g);
        assert_eq!(zone(&g, aura), Zone::Battlefield);
        cast_name(&mut g, "Dragon Fodder");
        assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
        act(&mut g, Action::Pick(titan));
        settle(&mut g);
        let made = tokens(&g, 0, "");
        assert_eq!(made.len(), 2, "{n} seats");
        for t in made {
            is_a_blank(&g, t, "Grave Titan");
        }
        assert!(tokens(&g, 0, "Zombie").is_empty());
    }
}

/// CR 707.8a: a token copying a permanent with its back face up has its back face up.
#[test]
fn esix_and_moonlit_meditation_copy_a_transformed_permanent_as_it_is() {
    const FRONT: &str = "Polukranos Reborn // Polukranos, Engine of Ruin";
    const BACK: &str = "Polukranos, Engine of Ruin";
    for (n, q) in [(2, 1), (4, 2)] {
        for esix in [true, false] {
            for transformed in [true, false] {
                let mut g = multi(n);
                let pk = put(&mut g, if esix { q } else { 0 }, FRONT);
                g.objects[pk.0 as usize].transformed = transformed;
                if esix {
                    put(&mut g, 0, "Esix, Fractal Bloom");
                } else {
                    let aura = hand(&mut g, 0, "Moonlit Meditation");
                    cast_at(&mut g, aura, Target::Object(pk));
                    settle(&mut g);
                }
                let warriors = hand(&mut g, 0, "Secure the Wastes");
                act(&mut g, Action::CastX(warriors, 1));
                go(&mut g);
                assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
                act(&mut g, Action::Pick(pk));
                // The legend rule keeps the newer one, the token, if you control the other one too.
                let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
                assert_eq!(made.len(), 1, "{n} seats");
                let t = made[0];
                assert_eq!(g.obj(t).transformed, transformed);
                assert_eq!(g.def_of(t).name == BACK, transformed);
                assert!(g.has_subtype(t, "Hydra"));
                let size = if transformed { (6, 6) } else { (4, 5) };
                assert_eq!((g.power(t), g.toughness(t)), size);
                assert_eq!(g.keywords(t).has(Keywords::LIFELINK), transformed);
            }
        }
    }
}

#[test]
fn esix_copies_with_jinnie_fay_in_play() {
    let mut g = game2();
    put(&mut g, 0, "Esix, Fractal Bloom");
    let jinnie = put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    let titan = put(&mut g, 1, "Grave Titan");
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), Some((0, Ask::TokenCopy)));
    assert!(g.legal_actions().contains(&Action::Pick(jinnie)));
    act(&mut g, Action::Pick(titan));
    assert!(
        matches!(g.decision, Some(Decision::LpJnTokensInstead { .. })),
        "hers comes last"
    );
    assert!(
        g.triggered.is_empty() && g.items.len() <= 1,
        "nothing has entered yet"
    );
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Cat").len(), 2);
    assert!(tokens(&g, 0, "Zombie").is_empty(), "no Grave Titan ever entered");
}

// ---------------------------------------------------------------- Kalitas

#[test]
fn kalitas_exiles_an_opponents_creature_and_makes_a_zombie() {
    let mut g = multi(4);
    put(&mut g, 0, "Kalitas, Traitor of Ghet");
    put(&mut g, 1, "Blood Artist");
    let elf = put(&mut g, 2, "Llanowar Elves");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let before = life(&g);
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(elf));
    assert_eq!(asked(&g), None);
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Exile);
    let zombies = tokens(&g, 0, "Zombie");
    assert_eq!(zombies.len(), 1);
    assert_eq!(g.colors_of(zombies[0]), [false, false, true, false, false]);
    assert_eq!(life(&g), before, "it didn't die");
    // Your own creature dies as usual.
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(mine));
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    // And an opponent's token isn't replaced.
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
    let within = hand(&mut g, 0, "Beast Within");
    let land = named(&g, 2, "Plains")[0];
    cast_at(&mut g, within, Target::Object(land));
    settle(&mut g);
    let beast = tokens(&g, 2, "Beast")[0];
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(beast));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn kalitas_sees_what_dies_with_it() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let kalitas = put(&mut g, 0, "Kalitas, Traitor of Ghet");
    let elf2 = put(&mut g, 1, "Llanowar Elves");
    cast_name(&mut g, "Wrath of God");
    settle(&mut g);
    assert_eq!(zone(&g, kalitas), Zone::Graveyard);
    assert_eq!((zone(&g, elf), zone(&g, elf2)), (Zone::Exile, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
    // But not what dies later.
    let elf3 = put(&mut g, 1, "Llanowar Elves");
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(elf3));
    settle(&mut g);
    assert_eq!(zone(&g, elf3), Zone::Graveyard);
}

#[test]
fn kalitas_by_lethal_damage() {
    let mut g = game2();
    put(&mut g, 0, "Kalitas, Traitor of Ghet");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Object(elf));
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn kalitas_or_rest_in_peace_is_the_creatures_controllers_choice() {
    for zombie in [true, false] {
        let mut g = game2();
        let kalitas = put(&mut g, 0, "Kalitas, Traitor of Ghet");
        put(&mut g, 0, "Rest in Peace");
        let elf = put(&mut g, 1, "Llanowar Elves");
        let murder = hand(&mut g, 0, "Murder");
        cast_at(&mut g, murder, Target::Object(elf));
        assert_eq!(asked(&g), Some((1, Ask::WhoseExile)));
        assert_eq!(zone(&g, elf), Zone::Exile);
        assert!(tokens(&g, 0, "Zombie").is_empty(), "nothing before the answer");
        assert_eq!(g.legal_actions(), vec![Action::Pick(kalitas), Action::No]);
        act(&mut g, if zombie { Action::Pick(kalitas) } else { Action::No });
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Zombie").len(), usize::from(zombie));
        assert!(matches!(g.pending, Pending::Priority(0)));
    }
}

#[test]
fn kalitas_or_dauthi_voidwalkers_void_counter() {
    for zombie in [true, false] {
        let mut g = game2();
        let kalitas = put(&mut g, 0, "Kalitas, Traitor of Ghet");
        put(&mut g, 0, "Dauthi Voidwalker");
        let elf = put(&mut g, 1, "Llanowar Elves");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, bolt, Target::Object(elf));
        assert_eq!(asked(&g), Some((1, Ask::WhoseExile)));
        act(&mut g, if zombie { Action::Pick(kalitas) } else { Action::No });
        settle(&mut g);
        assert_eq!(g.obj(elf).void_counter, !zombie);
        assert_eq!(tokens(&g, 0, "Zombie").len(), usize::from(zombie));
    }
}

#[test]
fn kalitas_of_two_opponents() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Kalitas, Traitor of Ghet");
    let b = put(&mut g, 1, "Kalitas, Traitor of Ghet");
    let elf = put(&mut g, 2, "Llanowar Elves");
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(elf));
    assert_eq!(
        asked(&g),
        Some((2, Ask::WhoseExile)),
        "its controller chooses (CR 616.1)"
    );
    assert_eq!(g.legal_actions(), vec![Action::Pick(a), Action::Pick(b)]);
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!(tokens(&g, 1, "Zombie").len(), 1);
    assert!(tokens(&g, 0, "Zombie").is_empty());
}

#[test]
fn kalitas_sacrifices_another_vampire_or_zombie() {
    let mut g = game2();
    let kalitas = put(&mut g, 0, "Kalitas, Traitor of Ghet");
    let vampire = put(&mut g, 0, "Vampire of the Dire Moon");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, murder, Target::Object(theirs));
    settle(&mut g);
    let zombie = tokens(&g, 0, "Zombie")[0];
    let with: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(x, _, c) if x == kalitas => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(with.len(), 2, "{with:?}");
    assert!(with.contains(&vampire) && with.contains(&zombie) && !with.contains(&elf));
    act(&mut g, Action::ActivateWith(kalitas, 0, zombie));
    settle(&mut g);
    assert!(tokens(&g, 0, "Zombie").is_empty());
    assert_eq!((g.power(kalitas), g.toughness(kalitas)), (5, 6));
}

// ---------------------------------------------------------------- Dryad Militant, Syncopate

#[test]
fn dryad_militant_exiles_every_instant_and_sorcery() {
    let mut g = game2();
    put(&mut g, 0, "Dryad Militant");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Object(elf));
    settle(&mut g);
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(zone(&g, elf), Zone::Graveyard, "a creature card isn't one");
    // From anywhere, any player's: here from seat 1's hand, countered on the stack.
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(0)));
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(counter));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(theirs)));
    }
    settle(&mut g);
    assert_eq!((zone(&g, theirs), zone(&g, counter)), (Zone::Exile, Zone::Exile));
}

#[test]
fn dryad_militant_with_rest_in_peace_asks_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Dryad Militant");
    put(&mut g, 1, "Rest in Peace");
    let draw = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(draw));
    go(&mut g);
    assert_eq!(asked(&g), None);
    assert!(matches!(g.pending, Pending::Priority(0)));
    assert_eq!(zone(&g, draw), Zone::Exile);
}

#[test]
fn syncopate_exiles_the_spell_unless_x_is_paid() {
    for pays in [false, true] {
        let mut g = game2();
        let draw = hand(&mut g, 0, "Divination");
        let sync = hand(&mut g, 1, "Syncopate");
        let cards = g.players[0].hand.len() - 1;
        act(&mut g, Action::Cast(draw));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::CastX(sync, 2));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(Target::Object(draw)));
        }
        go(&mut g);
        assert!(matches!(g.decision, Some(Decision::PayOrCountered { .. })));
        assert!(matches!(g.pending, Pending::Decide(0)));
        act(&mut g, if pays { Action::Yes } else { Action::No });
        settle(&mut g);
        assert_eq!(zone(&g, draw), if pays { Zone::Graveyard } else { Zone::Exile });
        assert_eq!(zone(&g, sync), Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), cards + if pays { 2 } else { 0 });
    }
}

// ---------------------------------------------------------------- Benevolent Hydra

#[test]
fn benevolent_hydra_adds_one_to_another_creature() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let hydra = hand(&mut g, 0, "Benevolent Hydra");
    act(&mut g, Action::CastX(hydra, 3));
    settle(&mut g);
    assert_eq!(g.obj(hydra).counters, 3, "it doesn't add to itself");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(hydra, 0));
    let l = object_targets(&g);
    if !l.is_empty() {
        assert!(!l.contains(&hydra) && !l.contains(&theirs));
        act(&mut g, Action::Target(Target::Object(elf)));
    }
    settle(&mut g);
    assert_eq!(g.obj(hydra).counters, 2);
    assert_eq!(g.obj(elf).counters, 2, "one plus one");
    assert!(g.obj(hydra).tapped);
}

/// One event: X counters of its own and Grumgully's additional one, plus one in all (CR 614.5).
#[test]
fn benevolent_hydra_adds_one_in_all_to_a_creature_entering_with_counters_from_two_sources() {
    let mut g = game2();
    put(&mut g, 0, "Benevolent Hydra");
    put(&mut g, 0, "Grumgully, the Generous");
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 2));
    settle(&mut g);
    assert_eq!(g.obj(ballista).counters, 2 + 1 + 1);
}

// ---------------------------------------------------------------- Enhanced Surveillance

#[test]
fn enhanced_surveillance_looks_two_deeper() {
    for more in [true, false] {
        let mut g = game2();
        let ench = put(&mut g, 0, "Enhanced Surveillance");
        let c3 = on_top(&mut g, 0, "Mountain");
        let c2 = on_top(&mut g, 0, "Island");
        let c1 = on_top(&mut g, 0, "Swamp");
        let consider = hand(&mut g, 0, "Consider");
        act(&mut g, Action::Cast(consider));
        go(&mut g);
        assert_eq!(asked(&g), Some((0, Ask::SurveilMore)));
        act(&mut g, if more { Action::Yes } else { Action::No });
        let Some(Decision::Surveil { cards }) = &g.decision else {
            panic!("{:?}", g.decision)
        };
        assert_eq!(*cards, if more { vec![c1, c2, c3] } else { vec![c1] });
        act(&mut g, Action::Yes); // the Swamp to the graveyard
        assert_eq!(zone(&g, c1), Zone::Graveyard);
        if more {
            act(&mut g, Action::No);
            act(&mut g, Action::No);
            // The rest on top in any order (CR 701.25a): the Mountain first.
            assert!(
                matches!(g.decision, Some(Decision::ScryOrder { .. })),
                "{:?}",
                g.decision
            );
            act(&mut g, Action::Pick(c3));
        }
        settle(&mut g);
        assert_eq!(zone(&g, c3) == Zone::Hand, more, "Consider's draw");
        assert_eq!(zone(&g, c2) == Zone::Hand, !more);
        // Exile it: your graveyard goes into your library.
        let theirs = graveyard(&mut g, 1, "Mountain");
        act(&mut g, Action::Activate(ench, 0));
        settle(&mut g);
        assert_eq!(zone(&g, ench), Zone::Exile);
        assert!(g.players[0].graveyard.is_empty());
        assert_eq!((zone(&g, c1), zone(&g, consider)), (Zone::Library, Zone::Library));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

// ---------------------------------------------------------------- Abundance, Eruth

#[test]
fn abundance_finds_a_land_or_a_nonland_card() {
    let mut g = game2();
    put(&mut g, 0, "Abundance");
    let forest = on_top(&mut g, 0, "Forest");
    let ring = on_top(&mut g, 0, "Sol Ring");
    let elf = on_top(&mut g, 0, "Llanowar Elves");
    let drawn = g.draws_this_turn[0];
    cast_name(&mut g, "Divination");
    assert_eq!(asked(&g), Some((0, Ask::Draw)));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)]
    );
    act(&mut g, Action::Mode(1)); // land: past the Elves and the Ring
    assert_eq!(zone(&g, forest), Zone::Hand);
    assert_eq!(asked(&g), Some((0, Ask::Bottom)));
    act(&mut g, Action::Pick(ring)); // the Ring goes above the Elves at the bottom
    assert_eq!(&g.players[0].library[..2], &[elf, ring]);
    assert_eq!(asked(&g), Some((0, Ask::Draw)), "the second draw");
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    assert_eq!(g.draws_this_turn[0], drawn + 1, "a replaced draw isn't one");
    // Nonland, straight from the top.
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    cast_name(&mut g, "Think Twice");
    act(&mut g, Action::Mode(2));
    settle(&mut g);
    assert_eq!(zone(&g, bolt), Zone::Hand);
}

#[test]
fn abundance_in_the_draw_step_and_not_for_others() {
    let mut g = multi(4);
    put(&mut g, 0, "Abundance");
    let mut asks = Vec::new();
    let mut guard = 0;
    while g.turn < 7 || g.step != Step::Main1 {
        guard += 1;
        assert!(guard < 2000);
        if let Some(q) = asked(&g) {
            asks.push((g.turn, g.step, q));
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(asks, vec![(7, Step::Draw, (0, Ask::Draw))]);
}

#[test]
fn eruth_exiles_two_cards_to_play_this_turn() {
    let mut g = game2();
    put(&mut g, 0, "Eruth, Tormented Prophet");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let land = on_top(&mut g, 0, "Mountain");
    let drawn = g.draws_this_turn[0];
    let cards = g.players[0].hand.len();
    let library = g.players[0].library.len();
    cast_name(&mut g, "Think Twice");
    assert_eq!(asked(&g), None, "nothing to choose");
    settle(&mut g);
    assert_eq!((zone(&g, bolt), zone(&g, land)), (Zone::Exile, Zone::Exile));
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(g.players[0].library.len(), library - 2);
    assert_eq!(g.draws_this_turn[0], drawn);
    act(&mut g, Action::PlayLand(land));
    assert_eq!(zone(&g, land), Zone::Battlefield);
    cast_at(&mut g, bolt, Target::Player(1));
    settle(&mut g);
    assert_eq!(g.players[1].life, 37);
    // Only this turn.
    let late = on_top(&mut g, 0, "Lightning Bolt");
    cast_name(&mut g, "Think Twice");
    settle(&mut g);
    assert_eq!(zone(&g, late), Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(late)));
}

#[test]
fn eruth_with_an_empty_library_loses_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Eruth, Tormented Prophet");
    for c in std::mem::take(&mut g.players[0].library) {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    cast_name(&mut g, "Think Twice");
    settle(&mut g);
    assert!(!g.is_over() && !g.players[0].lost, "no card was drawn");
}

#[test]
fn eruth_abundance_and_the_archive() {
    let mut g = game2();
    put(&mut g, 0, "Eruth, Tormented Prophet");
    put(&mut g, 0, "Abundance");
    cast_name(&mut g, "Think Twice");
    assert_eq!(asked(&g), Some((0, Ask::Draw)));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(1), Action::Mode(2), Action::Mode(3)],
        "Eruth's isn't optional"
    );
    act(&mut g, Action::Mode(3));
    settle(&mut g);

    // The Archive doubles once; each of its two draws is Eruth's or a card.
    let mut g = game2();
    put(&mut g, 0, "Eruth, Tormented Prophet");
    put(&mut g, 0, "Alhammarret's Archive");
    let library = g.players[0].library.len();
    cast_name(&mut g, "Think Twice");
    assert_eq!(asked(&g), Some((0, Ask::Draw)));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(3)]);
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    assert_eq!(asked(&g), None);
    assert_eq!(
        g.players[0].library.len(),
        library - 4,
        "two draws, each two exiled"
    );
}

#[test]
fn abundance_with_the_archive_and_dredge() {
    let mut g = game2();
    put(&mut g, 0, "Abundance");
    put(&mut g, 0, "Alhammarret's Archive");
    let library = g.players[0].library.len();
    let cards = g.players[0].hand.len();
    cast_name(&mut g, "Think Twice");
    let mut asks = 0;
    while asked(&g).is_some() {
        asks += 1;
        assert!(asks < 10, "doubled forever");
        act(&mut g, Action::Mode(0));
        go(&mut g);
    }
    assert_eq!(asks, 3, "the draw, then each of the two");
    assert_eq!(g.players[0].hand.len(), cards + 2);
    assert_eq!(g.players[0].library.len(), library - 2);

    let mut g = game2();
    put(&mut g, 0, "Abundance");
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    cast_name(&mut g, "Think Twice");
    assert_eq!(asked(&g), Some((0, Ask::Draw)));
    act(&mut g, Action::Mode(0));
    assert!(
        matches!(g.decision, Some(Decision::Dredge { .. })),
        "{:?}",
        g.decision
    );
    let dredge = g.legal_actions().into_iter().find(|&a| a != Action::No).unwrap();
    act(&mut g, dredge);
    settle(&mut g);
    assert_eq!(zone(&g, loam), Zone::Hand);
}

// ---------------------------------------------------------------- Exquisite Archangel

#[test]
fn exquisite_archangel_resets_your_life() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Exquisite Archangel");
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(2));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Exile);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
    assert!(!g.players[2].lost);
    // It's gone: the next time is the last.
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(2));
    assert!(g.players[2].lost);
    assert!(!g.is_over());
}

#[test]
fn exquisite_archangel_on_an_empty_library_and_a_pact() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Exquisite Archangel");
    for c in std::mem::take(&mut g.players[0].library) {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    g.players[0].life = 55;
    cast_name(&mut g, "Think Twice");
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Exile);
    assert_eq!(g.players[0].life, 40);
    assert!(!g.is_over());

    // "You lose the game" (Pact of Negation unpaid).
    let mut g = game2();
    let draw = hand(&mut g, 0, "Divination");
    let pact = hand(&mut g, 0, "Pact of Negation");
    act(&mut g, Action::Cast(draw));
    act(&mut g, Action::Cast(pact));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(draw)));
    }
    settle(&mut g);
    let angel = put(&mut g, 0, "Exquisite Archangel");
    g.players[0].life = 10;
    advance(&mut g, |g| g.turn == 5 && matches!(g.pending, Pending::Decide(0)));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, angel), Zone::Exile);
    assert_eq!(g.players[0].life, 40);
    assert!(!g.is_over() && !g.players[0].lost);
}

#[test]
fn exquisite_archangel_answers_nine_lives() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Exquisite Archangel");
    let lives = put(&mut g, 0, "Nine Lives");
    g.players[0].life = 7;
    let within = hand(&mut g, 0, "Beast Within");
    cast_at(&mut g, within, Target::Object(lives));
    settle(&mut g);
    assert!(!g.is_over());
    assert_eq!((zone(&g, angel), g.players[0].life), (Zone::Exile, 40));
}

/// CR 616.1: seat 2 would lose with both, and chooses which is exiled. Here it's seat 0's spell.
#[test]
fn exquisite_archangel_or_the_golden_throne_is_that_players_choice() {
    for archangel_first in [true, false] {
        let mut g = multi(4);
        let throne = put(&mut g, 2, "The Golden Throne");
        let angel = put(&mut g, 2, "Exquisite Archangel");
        g.players[2].life = 3;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, bolt, Target::Player(2));
        assert_eq!(asked(&g), Some((2, Ask::LoseInstead)));
        assert_eq!(g.legal_actions(), vec![Action::Pick(angel), Action::Pick(throne)]);
        assert_eq!(
            (zone(&g, angel), zone(&g, throne)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        let (first, second) = if archangel_first {
            (angel, throne)
        } else {
            (throne, angel)
        };
        act(&mut g, Action::Pick(first));
        settle(&mut g);
        assert_eq!(
            (zone(&g, first), zone(&g, second)),
            (Zone::Exile, Zone::Battlefield)
        );
        assert_eq!(g.players[2].life, if archangel_first { 40 } else { 1 });
        assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.pending);
        // The other one is alone now: nothing to choose.
        g.players[2].life = 1;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, bolt, Target::Player(2));
        settle(&mut g);
        assert_eq!(zone(&g, second), Zone::Exile);
        assert_eq!(g.players[2].life, if archangel_first { 1 } else { 40 });
        assert!(!g.players[2].lost && !g.is_over());
        assert_eq!([0, 1, 3].map(|p| g.players[p].life), [40, 40, 40]);
    }
}

/// The same when an effect says "you lose the game" (Nine Lives leaving).
#[test]
fn exquisite_archangel_or_the_golden_throne_when_an_effect_makes_you_lose() {
    for archangel in [true, false] {
        let mut g = game2();
        let throne = put(&mut g, 0, "The Golden Throne");
        let angel = put(&mut g, 0, "Exquisite Archangel");
        let lives = put(&mut g, 0, "Nine Lives");
        g.players[0].life = 7;
        let within = hand(&mut g, 0, "Beast Within");
        cast_at(&mut g, within, Target::Object(lives));
        assert_eq!(asked(&g), Some((0, Ask::LoseInstead)));
        act(&mut g, Action::Pick(if archangel { angel } else { throne }));
        settle(&mut g);
        assert!(!g.is_over() && !g.players[0].lost);
        assert_eq!(g.players[0].life, if archangel { 40 } else { 1 });
        assert_eq!(zone(&g, angel) == Zone::Exile, archangel);
        assert_eq!(zone(&g, throne) == Zone::Exile, !archangel);
    }
}

// ---- Holo-Engineer ----

#[test]
fn holo_engineer_makes_every_token_of_yours_an_illusion() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        g.multi_combat = n > 2;
        let far = n / 2;
        let engineer = hand(&mut g, 0, "Holo-Engineer");
        cast_with(&mut g, engineer, first);
        let made = tokens(&g, 0, "Illusion");
        assert_eq!(made.len(), 1);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (3, 3));
        assert_eq!(g.colors_of(made[0]), [false; 5]);
        assert!(g.types_of(made[0]).artifact && g.types_of(made[0]).creature);
        // Creature tokens and others, as many as there would be.
        cast_name(&mut g, "Dragon Fodder");
        assert_eq!(
            (tokens(&g, 0, "Goblin").len(), tokens(&g, 0, "Illusion").len()),
            (0, 3)
        );
        let score = hand(&mut g, 0, "Big Score");
        let plains = hand(&mut g, 0, "Plains");
        act(&mut g, Action::CastWith(score, plains));
        settle(&mut g);
        assert_eq!(
            (tokens(&g, 0, "Treasure").len(), tokens(&g, 0, "Illusion").len()),
            (0, 5)
        );
        // Another player's token stays what it is, though your spell makes it.
        let elf = put(&mut g, far, "Llanowar Elves");
        let within = hand(&mut g, 0, "Beast Within");
        cast_at(&mut g, within, Target::Object(elf));
        settle(&mut g);
        assert_eq!(
            (tokens(&g, far, "Beast").len(), tokens(&g, far, "Illusion").len()),
            (1, 0)
        );
    }
}

// ---- Loading Zone ----

/// `x`'s +1/+1 counters less its -1/-1 counters.
fn plus(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// A creature of `p`'s with 20 +1/+1 counters, put there by hand.
fn sturdy(g: &mut Game, p: usize, name: &str) -> ObjId {
    let x = put(g, p, name);
    g.objects[x.0 as usize].counters = 20;
    x
}

#[test]
fn loading_zone_doubles_every_kind_of_counter_on_your_creatures() {
    for n in [2, 4] {
        for (zones, times) in [(0, 1), (1, 2), (2, 4)] {
            let mut g = game_with(n, 9);
            g.multi_combat = n > 2;
            for _ in 0..zones {
                put(&mut g, 0, "Loading Zone");
            }
            // +1/+1 counters, by an effect and as it enters.
            let ballista = hand(&mut g, 0, "Walking Ballista");
            act(&mut g, Action::CastX(ballista, 1));
            settle(&mut g);
            assert_eq!(plus(&g, ballista), times);
            act(&mut g, Action::Activate(ballista, 0));
            settle(&mut g);
            assert_eq!(plus(&g, ballista), 2 * times);
            // -1/-1 counters, though an opponent might put them: whose creature it is counts.
            for (p, puts) in [(0, 3 * times), (n / 2, 3)] {
                let bears = sturdy(&mut g, p, "Grizzly Bears");
                let skinrender = hand(&mut g, 0, "Skinrender");
                cast_with(&mut g, skinrender, pick(vec![Target::Object(bears)]));
                assert_eq!(plus(&g, bears), 20 - puts);
            }
            // "Would be put", so a cost too, which Doubling Season doesn't see.
            let druid = sturdy(&mut g, 0, "Devoted Druid");
            g.objects[druid.0 as usize].tapped = true;
            act(&mut g, Action::Activate(druid, 0));
            settle(&mut g);
            assert_eq!(plus(&g, druid), 20 - times);
        }
    }
}

#[test]
fn loading_zone_of_an_opponent_doubles_what_you_put_on_theirs() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, n / 2, "Loading Zone");
        let bears = sturdy(&mut g, n / 2, "Grizzly Bears");
        let skinrender = hand(&mut g, 0, "Skinrender");
        cast_with(&mut g, skinrender, pick(vec![Target::Object(bears)]));
        assert_eq!(plus(&g, bears), 14);
    }
}

#[test]
fn loading_zone_doubles_a_station_but_not_another_artifact() {
    for n in [2, 4] {
        for (zone, times) in [(false, 1), (true, 2)] {
            let mut g = multi(n);
            if zone {
                put(&mut g, 0, "Loading Zone");
            }
            // A Spacecraft and a Planet, neither of them a creature.
            for name in ["Uthros Scanship", "Susur Secundi, Void Altar"] {
                let craft = put(&mut g, 0, name);
                let crew = put(&mut g, 0, "Grizzly Bears");
                assert!(!g.types_of(craft).creature);
                act(&mut g, Action::ActivateWith(craft, 0, crew));
                settle(&mut g);
                assert_eq!(g.obj(craft).kind_counters, 2 * times, "{name}");
            }
            let relic = put(&mut g, 0, "Coalition Relic");
            let tapper = put(&mut g, 0, "Coretapper");
            act(&mut g, Action::Activate(tapper, 1));
            run(&mut g, pick(vec![Target::Object(relic)]));
            assert_eq!(g.obj(relic).kind_counters, 2);
        }
    }
}

#[test]
fn loading_zone_doubles_counters_that_damage_puts() {
    for n in [2, 4] {
        for (zone, lost) in [(false, 1), (true, 2)] {
            let mut g = multi(n);
            let q = n / 2;
            if zone {
                put(&mut g, 0, "Loading Zone");
            }
            let bears = sturdy(&mut g, 0, "Grizzly Bears");
            let skitter = put(&mut g, q, "Necroskitter"); // wither, power 1
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                act(&mut g, Action::PassPriority);
            }
            let attack = if n == 2 {
                Action::Attack(bears)
            } else {
                Action::AttackPlayer(bears, q)
            };
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
            act(
                &mut g,
                Action::Block {
                    blocker: skitter,
                    attacker: bears,
                },
            );
            act(&mut g, Action::FinishBlocks);
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(plus(&g, bears), 20 - lost);
        }
    }
}

#[test]
fn loading_zone_warps() {
    for n in [2, 4] {
        let mut g = multi(n);
        let zone = hand(&mut g, 0, "Loading Zone");
        act(&mut g, Action::CastAlternative(zone));
        settle(&mut g);
        assert_eq!(g.obj(zone).zone, Zone::Battlefield);
        advance(&mut g, |g| g.obj(zone).zone != Zone::Battlefield);
        assert_eq!((g.step, g.obj(zone).zone), (Step::End, Zone::Exile));
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        act(&mut g, Action::Cast(zone));
        settle(&mut g);
        assert_eq!(g.obj(zone).zone, Zone::Battlefield);
        // Cast from exile it stays.
        advance(&mut g, |g| g.turn > next);
        assert_eq!(g.obj(zone).zone, Zone::Battlefield);
    }
}

/// Seat 2 would lose, is asked which card is exiled, and concedes instead. The next question of this lane
/// comes up while a spell resolves: the rest of that spell still happens before anyone has priority.
#[test]
fn conceding_at_the_archangels_question_leaves_nothing_behind() {
    let mut g = multi(4);
    put(&mut g, 0, "Enhanced Surveillance");
    put(&mut g, 2, "The Golden Throne");
    put(&mut g, 2, "Exquisite Archangel");
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(2));
    assert_eq!(asked(&g), Some((2, Ask::LoseInstead)));
    g.concede(2);
    assert_eq!(asked(&g), None);
    assert!(g.players[2].lost && !g.is_over());
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let island = on_top(&mut g, 0, "Island");
    let consider = hand(&mut g, 0, "Consider");
    act(&mut g, Action::Cast(consider));
    go(&mut g);
    assert_eq!(asked(&g), Some((0, Ask::SurveilMore)));
    act(&mut g, Action::No);
    assert!(
        matches!(g.decision, Some(Decision::Surveil { .. })),
        "the surveil goes on: {:?} {:?}",
        g.pending,
        g.decision
    );
    act(&mut g, Action::No);
    assert_eq!(zone(&g, island), Zone::Hand, "Consider's draw, still resolving");
    assert!(g.items.is_empty());
    assert_eq!(zone(&g, consider), Zone::Graveyard);
}

/// With two players that concession ends the game.
#[test]
fn conceding_at_the_archangels_question_with_two_players() {
    let mut g = game2();
    put(&mut g, 1, "The Golden Throne");
    put(&mut g, 1, "Exquisite Archangel");
    g.players[1].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(1));
    assert_eq!(asked(&g), Some((1, Ask::LoseInstead)));
    g.concede(1);
    assert!(g.is_over() && g.players[1].lost && !g.players[0].lost);
}

/// The Archangel and the Throne are both seat 3's, and seat 3 concedes while seat 2 is choosing: neither is
/// left, so seat 2 loses and the others play on.
#[test]
fn the_archangel_and_the_throne_leave_while_the_question_is_open() {
    let mut g = multi(4);
    for name in ["The Golden Throne", "Exquisite Archangel"] {
        let x = put(&mut g, 3, name);
        g.objects[x.0 as usize].controller = 2;
    }
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(2));
    assert_eq!(asked(&g), Some((2, Ask::LoseInstead)));
    g.concede(3);
    assert_eq!(asked(&g), Some((2, Ask::LoseInstead)));
    assert_eq!(g.legal_actions(), vec![Action::No]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(g.players[2].lost && !g.is_over());
    assert!(matches!(g.pending, Pending::Priority(0 | 1)), "{:?}", g.pending);
}

/// Esix and Moonlit Meditation could both only copy seat 3's creature, which leaves with seat 3 while their
/// order is being chosen: the tokens are what they were.
#[test]
fn the_only_creature_to_copy_leaves_while_the_question_is_open() {
    let mut g = multi(4);
    put(&mut g, 0, "Esix, Fractal Bloom");
    let titan = put(&mut g, 3, "Grave Titan");
    g.objects[titan.0 as usize].controller = 0;
    let aura = hand(&mut g, 0, "Moonlit Meditation");
    cast_at(&mut g, aura, Target::Object(titan));
    settle(&mut g);
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    cast_name(&mut g, "Dragon Fodder");
    assert_eq!(asked(&g), Some((0, Ask::TokenOrder)));
    assert_eq!(g.legal_actions().len(), 2, "Esix or the Meditation");
    g.concede(3);
    assert_eq!(asked(&g), Some((0, Ask::TokenOrder)));
    assert_eq!(g.legal_actions(), vec![Action::No]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
    assert!(!g.is_over());
}

/// With two players there is always something to pick: the only other player can't leave a game that goes on.
#[test]
fn the_choice_with_two_players_has_no_way_out() {
    let mut g = game2();
    let throne = put(&mut g, 1, "The Golden Throne");
    let angel = put(&mut g, 1, "Exquisite Archangel");
    g.players[1].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, Target::Player(1));
    assert_eq!(g.legal_actions(), vec![Action::Pick(angel), Action::Pick(throne)]);
    g.concede(0);
    assert!(g.is_over() && !g.players[1].lost);
}
