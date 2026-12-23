//! Cards push 3, token lane T4: the grown tokens, each against its print. The cards that make them
//! are tested in their own lanes' files. Helpers copied from tests/w3_tok.rs.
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

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Picks the first permanent offered while a named-tap or sacrifice cost is being paid.
fn pay_cost(g: &mut Game) {
    while matches!(
        g.decision,
        Some(Decision::TapNamedForCost { .. }) | Some(Decision::SacrificeCreaturesForCost { .. })
    ) {
        let pick = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
            .expect("a pick");
        act(g, pick);
    }
}

/// Multi-combat: `attackers` attack seat `q`, then on to the second main phase.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

fn untap_all(g: &mut Game, p: usize) {
    let mine: Vec<ObjId> = g.permanents(p).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLACK: [bool; 5] = [false, false, true, false, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

const ALL: [Keywords; 7] = [
    Keywords::FLYING,
    Keywords::VIGILANCE,
    Keywords::DEFENDER,
    Keywords::INDESTRUCTIBLE,
    Keywords::HASTE,
    Keywords::MENACE,
    Keywords::TRAMPLE,
];

/// The grown token `key` for `p`, there since before this turn. Its definition must be in the pool.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let want = bolt_cards::scripts::grown_token_def(key).unwrap_or_else(|| panic!("{key}"));
    let same = |d: &&bolt_core::CardDef| {
        d.token
            && (&d.name, &d.subtypes, d.colors) == (&want.name, &want.subtypes, want.colors)
            && (d.power, d.toughness, d.types) == (want.power, want.toughness, want.types)
            && d.keywords == want.keywords
            && (d.triggers.len(), d.activated.len()) == (want.triggers.len(), want.activated.len())
    };
    let defs = &set("CMD").unwrap().defs;
    let n = defs.iter().filter(same).count();
    assert_eq!(n, 1, "{key}: one such token in the pool");
    let at = defs.iter().position(|d| same(&d)).unwrap();
    let id = g.add_card(p, at, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn to_attackers(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
}

struct Print {
    key: &'static str,
    name: &'static str,
    /// "legendary", "artifact", "creature", "land", in that order.
    types: &'static str,
    subtypes: &'static str,
    /// WUBRG letters.
    colors: &'static str,
    pt: (i32, i32),
    keywords: &'static [Keywords],
    /// Triggered and activated abilities.
    abilities: (usize, usize),
}

#[rustfmt::skip]
const PRINTS: &[Print] = &[
    Print { key: "spirit_2_2_red_white", name: "Spirit", types: "creature", subtypes: "Spirit", colors: "WR", pt: (2, 2), keywords: &[], abilities: (0, 0) },
    Print { key: "illusion_3_3_artifact", name: "Illusion", types: "artifact creature", subtypes: "Illusion", colors: "", pt: (3, 3), keywords: &[], abilities: (0, 0) },
    Print { key: "stone_boulder", name: "Stone Boulder", types: "artifact creature", subtypes: "Wall", colors: "", pt: (3, 1), keywords: &[Keywords::DEFENDER], abilities: (0, 0) },
    Print { key: "wall_0_4_defender", name: "Wall", types: "creature", subtypes: "Wall", colors: "", pt: (0, 4), keywords: &[Keywords::DEFENDER], abilities: (0, 0) },
    Print { key: "moloid", name: "Moloid", types: "creature", subtypes: "Minion", colors: "G", pt: (1, 1), keywords: &[], abilities: (1, 0) },
    Print { key: "redwing", name: "Redwing", types: "legendary creature", subtypes: "Bird Scout", colors: "U", pt: (1, 1), keywords: &[Keywords::FLYING], abilities: (1, 0) },
    Print { key: "lotus", name: "Lotus", types: "artifact", subtypes: "", colors: "", pt: (0, 0), keywords: &[], abilities: (0, 1) },
    Print { key: "zabu", name: "Zabu", types: "legendary creature", subtypes: "Cat", colors: "G", pt: (2, 2), keywords: &[], abilities: (1, 0) },
    Print { key: "hero_3_2_white_vigilance", name: "Hero", types: "creature", subtypes: "Hero", colors: "W", pt: (3, 2), keywords: &[Keywords::VIGILANCE], abilities: (0, 0) },
    Print { key: "romulan_2_2_black", name: "Romulan", types: "creature", subtypes: "Romulan", colors: "B", pt: (2, 2), keywords: &[], abilities: (0, 0) },
    Print { key: "worm_2_2_red_green_cant_block", name: "Worm", types: "creature", subtypes: "Worm", colors: "RG", pt: (2, 2), keywords: &[], abilities: (0, 0) },
    Print { key: "the_void", name: "The Void", types: "legendary creature", subtypes: "Horror Villain", colors: "B", pt: (5, 5), keywords: &[Keywords::FLYING, Keywords::INDESTRUCTIBLE], abilities: (0, 0) },
    Print { key: "inkling_1_1_white_black_flying", name: "Inkling", types: "creature", subtypes: "Inkling", colors: "WB", pt: (1, 1), keywords: &[Keywords::FLYING], abilities: (0, 0) },
    Print { key: "elemental_3_3_blue_red_flying", name: "Elemental", types: "creature", subtypes: "Elemental", colors: "UR", pt: (3, 3), keywords: &[Keywords::FLYING], abilities: (0, 0) },
    Print { key: "mutavault", name: "Mutavault", types: "land", subtypes: "", colors: "", pt: (0, 0), keywords: &[], abilities: (0, 1) },
    Print { key: "goblin_1_1_black_red", name: "Goblin", types: "creature", subtypes: "Goblin", colors: "BR", pt: (1, 1), keywords: &[], abilities: (0, 0) },
];

#[test]
fn grown_tokens_match_their_print() {
    let mut g = game2();
    for p in PRINTS {
        let x = token(&mut g, 1, p.key);
        let d = g.def_of(x);
        assert_eq!(d.name, p.name);
        let t = d.types;
        let mut types = Vec::new();
        for (has, word) in [
            (t.legendary, "legendary"),
            (t.artifact, "artifact"),
            (t.creature, "creature"),
            (t.land, "land"),
        ] {
            if has {
                types.push(word);
            }
        }
        assert_eq!(types.join(" "), p.types, "{}", p.key);
        assert!(
            !t.enchantment && !t.planeswalker && !t.instant && !t.sorcery,
            "{}",
            p.key
        );
        assert_eq!(d.subtypes.join(" "), p.subtypes, "{}", p.key);
        let colors: String = "WUBRG"
            .chars()
            .zip(d.colors)
            .filter(|c| c.1)
            .map(|c| c.0)
            .collect();
        assert_eq!(colors, p.colors, "{}", p.key);
        assert_eq!((d.power, d.toughness), p.pt, "{}", p.key);
        let kw = p.keywords.iter().fold(Keywords::NONE, |a, &k| a.with(k));
        assert!(d.keywords == kw, "{}: keywords", p.key);
        for k in ALL {
            assert_eq!(g.keywords(x).has(k), p.keywords.contains(&k), "{}", p.key);
        }
        assert_eq!((d.triggers.len(), d.activated.len()), p.abilities, "{}", p.key);
        assert_eq!(d.cant_block, p.key == "worm_2_2_red_green_cant_block");
        assert_eq!(d.must_attack, p.key == "the_void");
        assert_eq!(d.mana.is_some(), p.key == "mutavault", "{}", p.key);
        assert!(g.is_token(x));
    }
}

#[test]
fn walls_and_stone_boulders_cant_attack() {
    let mut g = game2();
    let b = token(&mut g, 0, "stone_boulder");
    let w = token(&mut g, 0, "wall_0_4_defender");
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_attackers(&mut g, 0);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Attack(bears)));
    assert!(!l.contains(&Action::Attack(b)) && !l.contains(&Action::Attack(w)));
}

#[test]
fn moloid_may_mill_a_card_as_it_attacks() {
    for mill in [true, false] {
        let mut g = game2();
        let m = token(&mut g, 0, "moloid");
        let library = g.players[0].library.len();
        to_attackers(&mut g, 0);
        act(&mut g, Action::Attack(m));
        act(&mut g, Action::FinishAttacks);
        let mut asked = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Yes) && l.contains(&Action::No));
            asked += 1;
            if mill {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, 1);
        assert_eq!(g.players[0].graveyard.len(), usize::from(mill));
        assert_eq!(library - g.players[0].library.len(), usize::from(mill));
        assert!(g.players[1].graveyard.is_empty());
    }
}

#[test]
fn redwing_surveils_as_it_attacks() {
    for bin in [true, false] {
        let mut g = game2();
        let r = token(&mut g, 0, "redwing");
        let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        to_attackers(&mut g, 0);
        act(&mut g, Action::Attack(r));
        act(&mut g, Action::FinishAttacks);
        let mut seen = 0;
        run(&mut g, |g| {
            assert!(format!("{:?}", g.decision).contains("Surveil"));
            seen += 1;
            if bin {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(seen, 1);
        assert_eq!(g.obj(top).zone, if bin { Zone::Graveyard } else { Zone::Library });
    }
}

#[test]
fn lotus_sacrifices_for_three_mana_of_one_color() {
    for color in 0..5u8 {
        let mut g = game2();
        let l = token(&mut g, 0, "lotus");
        act(&mut g, Action::Activate(l, 0));
        assert!(g.items.is_empty(), "a mana ability doesn't use the stack");
        act(&mut g, Action::Mode(color));
        let pool = &g.players[0].pool;
        assert_eq!(pool.len(), 3);
        for m in pool {
            for c in 0..5 {
                assert_eq!(m.colors[c], c == color as usize);
            }
        }
        assert!(tokens(&g, 0, "Lotus").is_empty(), "sacrificed");
    }
}

#[test]
fn lotus_needs_to_be_untapped() {
    let mut g = game2();
    let l = token(&mut g, 0, "lotus");
    g.objects[l.0 as usize].tapped = true;
    assert!(!g.legal_actions().contains(&Action::Activate(l, 0)));
}

#[test]
fn zabu_grows_when_your_lands_enter() {
    let mut g = game2();
    let z = token(&mut g, 0, "zabu");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!((g.power(z), g.toughness(z)), (3, 3));
    assert_eq!(g.obj(z).counters, 1);
    turn_of(&mut g, 4, 1);
    let l = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.obj(z).counters, 1, "not an opponent's land");
}

#[test]
fn worm_cant_block() {
    let mut g = game2();
    let w = token(&mut g, 1, "worm_2_2_red_green_cant_block");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let a = put(&mut g, 0, "Grizzly Bears");
    to_attackers(&mut g, 0);
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = |blocker| Action::Block { blocker, attacker: a };
    let l = g.legal_actions();
    assert!(l.contains(&block(bears)) && !l.contains(&block(w)));
}

#[test]
fn the_void_has_to_attack() {
    let mut g = game2();
    let v = token(&mut g, 0, "the_void");
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_attackers(&mut g, 0);
    let l = g.legal_actions();
    assert!(!l.contains(&Action::FinishAttacks), "it attacks if able");
    assert!(l.contains(&Action::Attack(bears)));
    act(&mut g, Action::Attack(v));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn mutavault_token_taps_and_animates_until_end_of_turn() {
    let mut g = game2();
    let m = token(&mut g, 0, "mutavault");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    let t = g.types_of(m);
    assert!(t.creature && t.land && !t.artifact);
    assert_eq!((g.power(m), g.toughness(m)), (2, 2));
    assert_eq!(g.colors_of(m), [false; 5]);
    assert!(g.has_subtype(m, "Goblin") && g.has_subtype(m, "Merfolk"));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!g.types_of(m).creature && g.types_of(m).land);
    assert!(!g.has_subtype(m, "Goblin"));
    let mut g = game2();
    let m = token(&mut g, 0, "mutavault");
    g.manual_mana[0] = true;
    let tap = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::TapForMana(x, _) if *x == m))
        .collect::<Vec<_>>();
    assert_eq!(tap.len(), 1, "colorless only: {tap:?}");
    act(&mut g, tap[0]);
    assert_eq!(g.players[0].pool.len(), 1);
    assert_eq!(g.players[0].pool[0].colors, [false; 5]);
}
