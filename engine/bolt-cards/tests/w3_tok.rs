//! Cards push 3, lane T (the token lane). Scripts in src/scripts/w3_tok.rs. Helpers copied from
//! tests/w2_l8.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

#[test]
fn every_lane_w3_tok_card_is_supported() {
    // PARKS
    for name in bolt_cards::scripts::W3_TOK_SCRIPTED {
        supported(name);
    }
}

/// The grown tokens of this lane are exactly as printed (name, colour, types, P/T, keywords).
#[test]
fn w3_tok_grown_tokens_match_their_print() {
    use bolt_cards::scripts::grown_token_def as def;
    let c = |k: &str| def(k).unwrap_or_else(|| panic!("{k}"));
    let demon = c("demon_5_5_black_flying");
    assert_eq!(
        (demon.power, demon.toughness, demon.colors),
        (5, 5, [false, false, true, false, false])
    );
    assert!(demon.keywords.has(Keywords::FLYING) && demon.token);
    let a = c("astartes_warrior_2_2_white_vigilance");
    assert_eq!(a.subtypes, vec!["Astartes".to_string(), "Warrior".to_string()]);
    assert!(a.keywords.has(Keywords::VIGILANCE) && a.colors[0]);
    let carnivore = c("carnivore");
    assert_eq!(
        (carnivore.name.as_str(), carnivore.power, carnivore.toughness),
        ("Carnivore", 3, 1)
    );
    assert_eq!(carnivore.subtypes, vec!["Beast".to_string()]);
    let ragavan = c("ragavan");
    assert!(ragavan.types.legendary && ragavan.colors[3] && ragavan.subtypes == vec!["Monkey".to_string()]);
    let tiny = c("tiny");
    assert!(tiny.types.legendary && tiny.keywords.has(Keywords::TRAMPLE) && tiny.colors[4]);
    let robot = c("robot_3_3_artifact");
    assert!(robot.types.artifact && robot.types.creature && robot.colors == [false; 5]);
    let scrap = c("scrap");
    assert!(
        scrap.types.artifact
            && !scrap.types.creature
            && scrap.subtypes.is_empty()
            && scrap.activated.is_empty()
    );
    let junk = c("junk");
    assert!(junk.activated.len() == 1 && junk.activated[0].sorcery && junk.activated[0].sacrifice_self);
    let map = c("map");
    assert!(map.activated.len() == 1 && map.activated[0].sorcery && map.activated[0].tap);
    let role = c("monster_role");
    assert!(role.aura && role.subtypes.contains(&"Role".to_string()));
    let s = c("settlement");
    assert!(s.aura && s.colors[4] && s.gr_pd.enchanted_land_any_color);
    let cd = c("cat_dragon_3_3_brg_flying");
    assert_eq!(cd.colors, [false, false, true, true, true]);
    // Every one of them has a pool row.
    let set = set("CMD").unwrap();
    for key in [
        "demon_5_5_black_flying",
        "soldier_1_1_white",
        "junk",
        "map",
        "monster_role",
        "tyranid_1_1_green",
    ] {
        assert!(set.defs.iter().any(|d| d.token && d.name == c(key).name), "{key}");
    }
}
