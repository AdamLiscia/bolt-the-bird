//! Cards push 4, engine lane "ruxa". Scripts in src/scripts/w4_c_ruxa.rs; the engine's part is
//! bolt-core game/w4c_ruxa.rs. Helpers copied from tests/w4_c_blockedby.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

/// `n` players without lands (few permanents, so no city's blessing), each with a card in hand.
fn empty(n: usize) -> Game {
    let mut g = bare(n, &[]);
    g.multi_combat = n > 2;
    for p in 0..n {
        hand(&mut g, p, "Plains");
    }
    g
}

/// The seat attacked: 1 of 2, or 2 of 4 (not next to seat 0).
fn attacked(n: usize) -> usize {
    n / 2
}

fn at(g: &Game, c: ObjId, q: usize) -> Action {
    if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    }
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
}

/// The card's rules text without reminder text, which is no rules text (CR 207.2a).
fn rules_text(text: Option<&str>) -> String {
    let mut depth = 0;
    let mut out = String::new();
    for ch in text.unwrap_or("").chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// The own-text check against the text of every supported creature, front and back faces.
#[test]
fn a_creature_has_no_abilities_exactly_when_its_card_has_no_rules_text() {
    // Its only text is reminder text, but Forest gives it "{T}: Add {G}" (CR 305.6).
    const LAND_TYPE: &[&str] = &["Dryad Arbor"];
    let (mut wrong, mut without) = (Vec::new(), 0);
    let s = set("CMD").unwrap();
    for (c, d) in s.defs.iter().enumerate() {
        let Some(o) = s.oracle_of(c).filter(|_| s.supported[c]) else {
            continue;
        };
        let mut faces = vec![(d, o.oracle_text.as_deref())];
        if let (Some(b), Some(t)) = (&d.back, &o.back) {
            faces.push((&**b, t.oracle_text.as_deref()));
        }
        for (d, text) in faces {
            if !d.types.creature {
                continue;
            }
            let none = rules_text(text).is_empty() && !LAND_TYPE.contains(&d.name.as_str());
            without += usize::from(none);
            if d.w4c_ruxa_no_abilities() != none {
                wrong.push(format!("{}: text {:?}", d.name, text));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert!(without >= 20, "only {without} creatures without abilities");
}

/// Tokens have no card text here: their definition alone tells.
#[test]
fn tokens_are_judged_by_their_definition() {
    let s = set("CMD").unwrap();
    let any = |name: &str, none: bool| {
        (0..s.defs.len())
            .any(|c| s.is_token(c) && s.defs[c].name == name && s.defs[c].w4c_ruxa_no_abilities() == none)
    };
    assert!(any("Saproling", true) && any("Zombie", true));
    assert!(any("Thopter", false) && !any("Thopter", true)); // flying
    assert!(any("Food", false) && !any("Food", true)); // an activated ability
    for (c, d) in s.defs.iter().enumerate() {
        if s.is_token(c) && (d.keywords != Keywords::NONE || !d.triggers.is_empty()) {
            assert!(!d.w4c_ruxa_no_abilities(), "{}", d.name);
        }
    }
    // A face-down creature is a 2/2 without abilities (CR 708.2a).
    assert!(bolt_core::CardDef::creature("", "", 2, 2, Keywords::NONE).w4c_ruxa_no_abilities());
}

/// Seat 0's graveyard, and one creature in seat 2's: the cards Ruxa may return.
fn graveyards(g: &mut Game) -> [ObjId; 2] {
    let fine = [
        graveyard(g, 0, "Grizzly Bears"),
        // The Adventure isn't the creature's ability (CR 715.4).
        graveyard(g, 0, "Embereth Shieldbreaker // Battle Display"),
    ];
    for name in ["Serra Angel", "Llanowar Elves", "Dryad Arbor", "Forest", "Murder"] {
        graveyard(g, 0, name);
    }
    graveyard(g, 2, "Savannah Lions");
    fine
}

#[test]
fn ruxa_returns_a_creature_card_without_abilities_as_it_enters_and_attacks() {
    let mut g = multi(4);
    let fine = graveyards(&mut g);
    let ruxa = hand(&mut g, 0, "Ruxa, Patient Professor");
    act(&mut g, Action::Cast(ruxa));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    let mut offered = object_targets(&g);
    offered.sort_unstable_by_key(|x| x.0);
    assert_eq!(offered, fine);
    act(&mut g, Action::Target(Target::Object(fine[1])));
    run(&mut g, first);
    assert_eq!(g.obj(fine[1]).zone, Zone::Hand);
    assert_eq!(g.obj(fine[0]).zone, Zone::Graveyard);
    // It attacks seat 2: the other one.
    g.objects[ruxa.0 as usize].since_turn = 0;
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(ruxa, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.obj(fine[0]).zone == Zone::Hand
    });
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), [fine[0]]);
        act(&mut g, Action::Target(Target::Object(fine[0])));
        run(&mut g, first);
    }
    assert_eq!(g.obj(fine[0]).zone, Zone::Hand);
}

#[test]
fn ruxas_trigger_does_nothing_without_such_a_card() {
    let mut g = multi(4);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let ruxa = hand(&mut g, 0, "Ruxa, Patient Professor");
    cast_with(&mut g, ruxa, first);
    assert_eq!(g.obj(ruxa).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}
