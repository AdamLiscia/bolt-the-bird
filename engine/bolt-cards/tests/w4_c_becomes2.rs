//! Cards push 4, core lane becomes2. Scripts in src/scripts/w4_c_becomes2.rs. Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cBecomes2Static;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj, resolve_all};
use std::sync::Arc;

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

fn game_defs(n: usize, change: impl Fn(&mut Vec<CardDef>)) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut defs: Vec<CardDef> = set("CMD").unwrap().defs.to_vec();
    change(&mut defs);
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// `name` owned by `owner` and controlled by `p`, there since before this turn.
fn borrowed(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let x = put(g, owner, name);
    g.objects[x.0 as usize].controller = p;
    x
}

/// Lets everyone pass once, so that state-based actions are checked.
fn tick(g: &mut Game) {
    act(g, Action::PassPriority);
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn to_attackers(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

/// Attacks with `x` alone and resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, x: ObjId, f: impl FnMut(&Game) -> Action) {
    to_attackers(g);
    act(g, Action::Attack(x));
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn at(x: ObjId) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Object(x)])
}

/// Every way `p` can crew `x` now.
fn crews(g: &Game, x: ObjId) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| matches!(a, Action::ActivateWith(y, _, _) if *y == x));
    v
}

fn makes(g: &Game, p: usize, land: ObjId) -> Vec<[bool; 5]> {
    let v = g.mana_sources(p).into_iter();
    v.filter(|e| e.0 == land).map(|e| e.1.colors).collect()
}

#[test]
fn every_lane_becomes2_card_is_supported() {
    for name in [
        "Tanazir Quandrix",
        "Hunting Wilds",
        "Duplicant",
        "Assimilation Assessor",
        "Don Andres, the Renegade",
        "Ghouls' Night Out",
        "Swift Reconfiguration",
        "Rukarumel, Biologist",
        "Death Is Irrelevant",
    ] {
        supported(name);
    }
}

#[test]
fn tanazir_doubles_counters_as_it_enters() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].counters = 3;
    let t = hand(&mut g, 0, "Tanazir Quandrix");
    cast_with(&mut g, t, at(elf));
    assert_eq!(obj(&g, elf).counters, 6);
}

#[test]
fn tanazir_gives_the_others_its_size_until_end_of_turn() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tanazir Quandrix");
    g.objects[t.0 as usize].counters = 1; // 5/5
    let elf = put(&mut g, 0, "Llanowar Elves");
    let wurm = put(&mut g, 0, "Wurmcoil Engine");
    g.objects[elf.0 as usize].counters = 2;
    let theirs = put(&mut g, 1, "Llanowar Elves");
    attack_with(&mut g, t, yes_or_first);
    // Base power and toughness: counters still count on top (CR 613.4b, 613.4c).
    assert_eq!((pt(&g, elf), pt(&g, wurm), pt(&g, t)), ((7, 7), (5, 5), (5, 5)));
    assert_eq!(pt(&g, theirs), (1, 1));
    // The size and the creatures were fixed as it resolved (CR 608.2h, 611.2c).
    g.objects[t.0 as usize].counters = 0;
    let late = put(&mut g, 0, "Llanowar Elves");
    assert_eq!((pt(&g, wurm), pt(&g, late)), ((5, 5), (1, 1)));
    turn_of(&mut g, 4, 1);
    assert_eq!((pt(&g, elf), pt(&g, wurm)), ((3, 3), (6, 6)));
}

#[test]
fn tanazirs_trigger_may_be_declined_and_a_later_size_wins() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tanazir Quandrix");
    let wurm = put(&mut g, 0, "Wurmcoil Engine");
    attack_with(&mut g, t, no_or_first);
    assert_eq!(pt(&g, wurm), (6, 6));

    let mut g = game2();
    let t = put(&mut g, 0, "Tanazir Quandrix");
    let wurm = put(&mut g, 0, "Wurmcoil Engine");
    let entity = put(&mut g, 0, "Mirror Entity");
    attack_with(&mut g, t, yes_or_first);
    assert_eq!((pt(&g, wurm), pt(&g, entity)), ((4, 4), (4, 4)));
    let two = g.legal_actions().into_iter();
    let two = two
        .filter(|a| matches!(a, Action::ActivateX(x, _, 2) if *x == entity))
        .last();
    act(&mut g, two.expect("Mirror Entity's {X}"));
    settle(&mut g);
    assert_eq!((pt(&g, wurm), pt(&g, t)), ((2, 2), (2, 2)));
}

/// Hunting Wilds cast (kicked or not) with two Forests and a Bayou in the library; the two found.
fn wilds(kicked: bool) -> (Game, Vec<ObjId>) {
    let mut g = game_with(2, 4);
    let new: Vec<ObjId> = ["Forest", "Bayou"]
        .iter()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    let w = hand(&mut g, 0, "Hunting Wilds");
    let a = if kicked {
        Action::CastKicked(w)
    } else {
        Action::Cast(w)
    };
    act(&mut g, a);
    let want = new.clone();
    run(&mut g, |g| {
        let l = g.legal_actions();
        let found = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
        found.unwrap_or(l[0])
    });
    assert!(new.iter().all(|&x| obj(&g, x).zone == Zone::Battlefield));
    (g, new)
}

#[test]
fn hunting_wilds_unkicked_only_finds_the_lands() {
    let (g, new) = wilds(false);
    for x in new {
        assert!(obj(&g, x).tapped && !g.types_of(x).creature);
    }
}

#[test]
fn hunting_wilds_kicked_makes_the_new_forests_creatures_for_good() {
    let (mut g, new) = wilds(true);
    for &x in &new {
        let t = g.types_of(x);
        assert!(t.land && t.creature && !obj(&g, x).tapped);
        assert!(g.has_subtype(x, "Forest") && g.keywords(x).has(Keywords::HASTE));
        assert_eq!(
            (pt(&g, x), g.colors_of(x)),
            ((3, 3), [false, false, false, false, true])
        );
        assert!(makes(&g, 0, x)[0][4]);
    }
    assert!(g.has_subtype(new[1], "Swamp")); // Bayou keeps its other type
    let old = named(&g, 0, "Forest").into_iter().filter(|x| !new.contains(x));
    assert!(old.into_iter().all(|x| !g.types_of(x).creature));
    to_attackers(&mut g);
    assert!(g.legal_actions().contains(&Action::Attack(new[0])));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, new[0]), (3, 3));
    // Losing its abilities later takes the haste; the later size counts.
    let m = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, m, at(new[0]));
    assert!(!g.keywords(new[0]).has(Keywords::HASTE) && g.keywords(new[1]).has(Keywords::HASTE));
    assert_eq!(pt(&g, new[0]), (0, 1));
}

#[test]
fn hunting_wilds_forest_keeps_its_haste_under_blood_moon() {
    // CR 305.7: Blood Moon takes a land's own abilities, not one an effect gave it.
    let (mut g, new) = wilds(true);
    put(&mut g, 1, "Blood Moon");
    tick(&mut g);
    assert!(g.has_subtype(new[1], "Mountain") && !g.has_subtype(new[1], "Forest"));
    assert!(g.types_of(new[1]).creature && g.keywords(new[1]).has(Keywords::HASTE));
}

/// Duplicant cast, exiling `what` of the opponent's.
fn duplicant(g: &mut Game, what: &str) -> (ObjId, ObjId) {
    let x = put(g, 1, what);
    let d = hand(g, 0, "Duplicant");
    cast_with(g, d, |g| {
        let l = g.legal_actions();
        let a = Action::Target(Target::Object(x));
        if l.contains(&a) {
            a
        } else {
            yes_or_first(g)
        }
    });
    (d, x)
}

#[test]
fn duplicant_is_the_size_and_types_of_what_it_exiled() {
    let mut g = game2();
    let (d, x) = duplicant(&mut g, "Wurmcoil Engine");
    assert_eq!(obj(&g, x).zone, Zone::Exile);
    assert_eq!(pt(&g, d), (6, 6));
    for s in ["Shapeshifter", "Phyrexian", "Wurm"] {
        assert!(g.has_subtype(d, s), "{s}");
    }
    assert!(!g.has_subtype(d, "Elf"));
    assert!(g.types_of(d).artifact && g.types_of(d).creature);
    assert!(!g.keywords(d).has(Keywords::DEATHTOUCH)); // not its abilities
                                                       // Out of exile, it's no longer a card exiled with it.
    g.objects[x.0 as usize].zcc += 1;
    assert_eq!(pt(&g, d), (2, 4));
    assert!(!g.has_subtype(d, "Wurm"));
}

#[test]
fn duplicant_counts_a_star_and_may_decline() {
    let mut g = game2();
    graveyard(&mut g, 1, "Llanowar Elves");
    graveyard(&mut g, 0, "Llanowar Elves");
    let (d, _) = duplicant(&mut g, "Mortivore"); // creature cards in all graveyards
    assert_eq!(pt(&g, d), (2, 2));
    graveyard(&mut g, 0, "Wurmcoil Engine");
    assert_eq!(pt(&g, d), (3, 3));

    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let d = hand(&mut g, 0, "Duplicant");
    cast_with(&mut g, d, no_or_first);
    assert_eq!((obj(&g, elf).zone, pt(&g, d)), (Zone::Battlefield, (2, 4)));
}

#[test]
fn duplicant_without_abilities_keeps_its_size_but_a_later_size_wins() {
    let mut g = game2();
    let (d, _) = duplicant(&mut g, "Wurmcoil Engine");
    // CR 613.6: it began to apply in the type layer, so losing the ability in layer 6 is too late.
    put(&mut g, 1, "Dress Down");
    assert_eq!(pt(&g, d), (6, 6));
    assert!(g.has_subtype(d, "Wurm"));

    let mut g = game2();
    let (d, _) = duplicant(&mut g, "Wurmcoil Engine");
    let m = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, m, at(d));
    assert_eq!(pt(&g, d), (0, 1));
    assert!(g.has_subtype(d, "Insect") && !g.has_subtype(d, "Wurm") && !g.has_subtype(d, "Shapeshifter"));
}

/// Assimilation Assessor cast against a graveyard of these cards.
fn assessor(g: &mut Game, cards: &[&str]) -> (ObjId, Vec<ObjId>) {
    let v: Vec<ObjId> = cards.iter().map(|c| graveyard(g, 1, c)).collect();
    let a = hand(g, 0, "Assimilation Assessor");
    cast_with(g, a, pick(vec![Target::Player(1)]));
    assert!(v.iter().all(|&c| obj(g, c).zone == Zone::Exile));
    g.objects[a.0 as usize].since_turn = 0;
    (a, v)
}

#[test]
fn assessor_assimilates_the_creature_card_you_choose() {
    let mut g = game2();
    let mine = graveyard(&mut g, 0, "Llanowar Elves");
    let (a, v) = assessor(&mut g, &["Llanowar Elves", "Lightning Bolt", "Goblin Chieftain"]);
    assert_eq!(obj(&g, mine).zone, Zone::Graveyard);
    let mut asked = Vec::new();
    attack_with(&mut g, a, |g| {
        asked.push(g.legal_actions());
        Action::Pick(v[2])
    });
    assert_eq!(asked, vec![vec![Action::Pick(v[0]), Action::Pick(v[2])]]); // creature cards only
    let x = v[2];
    assert_eq!(
        (obj(&g, x).controller, obj(&g, x).owner, pt(&g, x)),
        (0, 1, (3, 3))
    );
    let t = g.types_of(x);
    assert!(t.artifact && t.creature && g.has_subtype(x, "Borg") && !g.has_subtype(x, "Goblin"));
    assert!(g.colors_of(x)[3] && g.keywords(x).has(Keywords::HASTE)); // the rest of it stays
                                                                      // One left: nothing to choose. The others stay in exile.
    turn_of(&mut g, 5, 0);
    attack_with(&mut g, a, |g| panic!("asked {:?}", g.decision));
    assert!(g.has_subtype(v[0], "Borg") && !g.has_subtype(v[0], "Elf"));
    assert_eq!(obj(&g, v[1]).zone, Zone::Exile);
    turn_of(&mut g, 7, 0);
    attack_with(&mut g, a, |g| panic!("asked {:?}", g.decision)); // none left
}

#[test]
fn death_is_irrelevant_assimilates_from_any_graveyard() {
    let mut g = multi(4);
    put(&mut g, 0, "Death Is Irrelevant");
    let mine = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 3, "Goblin Chieftain");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let l = object_targets(&g);
    assert!(l.contains(&mine) && l.contains(&theirs) && !l.contains(&bolt));
    act(&mut g, Action::Target(Target::Object(theirs)));
    settle(&mut g);
    assert_eq!((obj(&g, theirs).controller, pt(&g, theirs)), (0, (3, 3)));
    assert!(g.has_subtype(theirs, "Borg") && !g.has_subtype(theirs, "Goblin"));
    // An artifact creature now, so it's indestructible too.
    assert!(g.types_of(theirs).artifact && g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
}

/// Rukarumel put onto the battlefield with `t` chosen.
fn rukarumel(g: &mut Game, p: usize, t: &str) -> ObjId {
    let r = put(g, p, "Rukarumel, Biologist");
    g.objects[r.0 as usize].chosen_type = Some(t.into());
    r
}

#[test]
fn an_assimilated_creature_loses_older_types_and_takes_later_ones() {
    let mut g = game2();
    rukarumel(&mut g, 0, "Sphinx");
    let (a, v) = assessor(&mut g, &["Llanowar Elves"]);
    assert!(g.has_subtype(a, "Sphinx"));
    attack_with(&mut g, a, first);
    assert!(g.has_subtype(v[0], "Borg") && !g.has_subtype(v[0], "Sphinx"));
    rukarumel(&mut g, 0, "Merfolk"); // its effect is later than the assimilation
    assert!(g.has_subtype(v[0], "Merfolk") && g.has_subtype(v[0], "Borg"));
    let m = hand(&mut g, 0, "Darksteel Mutation");
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    cast_with(&mut g, m, at(v[0]));
    assert!(g.has_subtype(v[0], "Insect") && !g.has_subtype(v[0], "Borg"));
}

#[test]
fn don_andres_counts_what_you_control_but_dont_own() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let from1 = borrowed(&mut g, 1, 0, "Llanowar Elves");
    let from3 = borrowed(&mut g, 3, 0, "Wurmcoil Engine");
    let lent = borrowed(&mut g, 0, 2, "Llanowar Elves");
    let theirs = borrowed(&mut g, 3, 2, "Llanowar Elves");
    let don = put(&mut g, 0, "Don Andres, the Renegade");
    tick(&mut g);
    let pirate = |g: &Game, x: ObjId| {
        let k = g.keywords(x);
        g.has_subtype(x, "Pirate") && k.has(Keywords::MENACE) && k.has(Keywords::DEATHTOUCH)
    };
    assert_eq!((pt(&g, from1), pt(&g, from3)), ((3, 3), (8, 8)));
    assert!(pirate(&g, from1) && pirate(&g, from3) && g.has_subtype(from1, "Elf"));
    for x in [mine, lent, theirs] {
        assert_eq!(pt(&g, x), (1, 1));
        assert!(!g.has_subtype(x, "Pirate") && !g.keywords(x).has(Keywords::MENACE));
    }
    assert_eq!(pt(&g, don), (4, 3));
    // Its owner gets it back: no longer.
    g.objects[from1.0 as usize].controller = 1;
    assert_eq!(pt(&g, from1), (1, 1));
}

#[test]
fn don_andres_against_losing_abilities() {
    // The creature loses them later: the keywords go, the type and the size stay (CR 613.7).
    let mut g = game2();
    let x = borrowed(&mut g, 1, 0, "Llanowar Elves");
    let don = put(&mut g, 0, "Don Andres, the Renegade");
    tick(&mut g);
    put(&mut g, 1, "Dress Down");
    assert_eq!(pt(&g, x), (3, 3));
    assert!(g.has_subtype(x, "Pirate") && !g.keywords(x).has(Keywords::MENACE));

    // Don Andres loses his: the effect started in the type layer, so all of it goes on (CR 613.6).
    let mut g = game2();
    let x = borrowed(&mut g, 1, 0, "Llanowar Elves");
    let don2 = put(&mut g, 0, "Don Andres, the Renegade");
    let m = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, m, at(don2));
    assert_eq!((pt(&g, don2), pt(&g, x)), ((0, 1), (3, 3)));
    assert!(g.has_subtype(x, "Pirate") && g.keywords(x).has(Keywords::DEATHTOUCH));

    // An older Aura took the creature's abilities and types: Don Andres's are given after it.
    let mut g = game2();
    let x = borrowed(&mut g, 1, 0, "Llanowar Elves");
    let m = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, m, at(x));
    put(&mut g, 0, "Don Andres, the Renegade");
    tick(&mut g);
    assert_eq!(pt(&g, x), (2, 3));
    assert!(g.has_subtype(x, "Pirate") && g.has_subtype(x, "Insect"));
    assert!(g.keywords(x).has(Keywords::MENACE));
    let _ = don;
}

#[test]
fn don_andres_makes_treasures_for_a_noncreature_spell_you_dont_own() {
    let mut g = multi(4);
    put(&mut g, 0, "Don Andres, the Renegade");
    let mut cast = |g: &mut Game, owner: usize, name: &str| {
        let c = g.add_card(owner, cid(name), Zone::Exile);
        g.objects[c.0 as usize].playable = Some((0, u32::MAX));
        cast_with(g, c, pick(vec![Target::Player(1)]));
        tokens(g, 0, "Treasure").len()
    };
    assert_eq!(cast(&mut g, 0, "Lightning Bolt"), 0);
    assert_eq!(cast(&mut g, 2, "Llanowar Elves"), 0);
    assert_eq!(cast(&mut g, 2, "Lightning Bolt"), 2);
    assert!(tokens(&g, 0, "Treasure").iter().all(|&t| obj(&g, t).tapped));
}

#[test]
fn ghouls_night_out_takes_one_creature_card_from_each_graveyard() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Llanowar Elves");
    let b = graveyard(&mut g, 0, "Wurmcoil Engine");
    let c = graveyard(&mut g, 1, "Goblin Chieftain");
    graveyard(&mut g, 1, "Lightning Bolt");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt"); // no creature card there
    let d = graveyard(&mut g, 3, "Llanowar Elves");
    let e = graveyard(&mut g, 3, "Goblin Chieftain");
    let n = hand(&mut g, 0, "Ghouls' Night Out");
    let mut asked = Vec::new();
    cast_with(&mut g, n, |g| {
        assert_eq!(g.pending, Pending::Decide(0)); // the caster chooses, for every graveyard
        let l = g.legal_actions();
        asked.push(l.clone());
        l[1]
    });
    let two = |x, y| vec![Action::Pick(x), Action::Pick(y)];
    assert_eq!(asked, vec![two(a, b), two(d, e)]); // with one card there's nothing to choose
    for (x, owner) in [(b, 0), (c, 1), (e, 3)] {
        assert_eq!((obj(&g, x).zone, obj(&g, x).controller), (Zone::Battlefield, 0));
        assert_eq!(obj(&g, x).owner, owner);
        assert!(g.has_subtype(x, "Zombie") && g.colors_of(x)[2]);
        assert!(!g.has_counter(x)); // decayed is an ability here, not a counter
    }
    assert!(g.has_subtype(c, "Goblin") && g.colors_of(c)[3] && g.has_subtype(b, "Wurm"));
    for x in [a, d, bolt] {
        assert_eq!(obj(&g, x).zone, Zone::Graveyard);
    }
}

#[test]
fn a_ghoul_cant_block_and_is_sacrificed_after_it_attacks() {
    let mut g = game2();
    let c = graveyard(&mut g, 1, "Goblin Chieftain");
    let n = hand(&mut g, 0, "Ghouls' Night Out");
    cast_with(&mut g, n, first);
    let attacker = put(&mut g, 1, "Llanowar Elves");
    turn_of(&mut g, 4, 1);
    to_attackers(&mut g);
    act(&mut g, Action::Attack(attacker));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block(b, _) if *b == c)));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    turn_of(&mut g, 5, 0);
    assert_eq!(obj(&g, c).zone, Zone::Battlefield);
    attack_with(&mut g, c, first);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    // Sacrificed: in its owner's graveyard, and no Zombie there.
    assert_eq!(obj(&g, c).zone, Zone::Graveyard);
    assert!(g.players[1].graveyard.contains(&c));
    assert!(!g.has_subtype(c, "Zombie") && !g.colors_of(c)[2]);
}

#[test]
fn swift_reconfiguration_on_an_opponents_creature() {
    let mut g = multi(4);
    let wurm = put(&mut g, 1, "Wurmcoil Engine");
    let pilot = put(&mut g, 1, "Tanazir Quandrix"); // power 4
    let elf = put(&mut g, 1, "Llanowar Elves");
    put(&mut g, 0, "Wurmcoil Engine");
    let s = hand(&mut g, 0, "Swift Reconfiguration");
    cast_with(&mut g, s, at(wurm));
    let t = g.types_of(wurm);
    assert!(t.artifact && !t.creature && g.has_subtype(wurm, "Vehicle"));
    assert!(!g.has_subtype(wurm, "Wurm") && !g.has_subtype(wurm, "Phyrexian"));
    assert!(crews(&g, wurm).is_empty()); // the Aura's controller doesn't have the ability
    turn_of(&mut g, 4, 1);
    g.objects[elf.0 as usize].tapped = true;
    assert!(crews(&g, wurm).is_empty()); // power 4 isn't enough
    g.objects[elf.0 as usize].tapped = false;
    let crew = crews(&g, wurm);
    assert_eq!(crew.len(), 2); // either creature first
    act(&mut g, crew[0]);
    settle(&mut g);
    assert!(obj(&g, pilot).tapped && obj(&g, elf).tapped);
    let t = g.types_of(wurm);
    assert!(t.artifact && t.creature && g.has_subtype(wurm, "Vehicle"));
    assert_eq!(pt(&g, wurm), (6, 6));
    assert!(!g.has_subtype(wurm, "Wurm")); // CR 205.1a: they're gone, not waiting
    assert!(g.keywords(wurm).has(Keywords::DEATHTOUCH)); // it keeps its abilities
    turn_of(&mut g, 5, 2);
    assert!(!g.types_of(wurm).creature);
    assert_eq!(obj(&g, s).zone, Zone::Battlefield); // it's a Vehicle, so the Aura stays
}

#[test]
fn swift_reconfiguration_takes_an_attacker_out_of_combat() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let s = hand(&mut g, 0, "Swift Reconfiguration");
    attack_with(&mut g, elf, first);
    assert_eq!(g.combat.as_ref().map(|c| c.attackers.len()), Some(1));
    cast_with(&mut g, s, at(elf));
    assert!(!g.types_of(elf).creature);
    assert_eq!(g.combat.as_ref().map_or(0, |c| c.attackers.len()), 0); // CR 506.4
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn swift_reconfiguration_on_a_crewed_vehicle() {
    let mut g = game2();
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let wurm = put(&mut g, 0, "Wurmcoil Engine");
    let by = |g: &Game, c: ObjId| {
        let v = crews(g, copter).into_iter();
        v.filter(|a| matches!(a, Action::ActivateWith(_, _, x) if *x == c))
            .collect::<Vec<_>>()
    };
    let a = by(&g, elf)[0];
    act(&mut g, a);
    settle(&mut g);
    assert!(g.types_of(copter).creature);
    // The Aura's effect is later than the crewing: it stops being a creature.
    let s = hand(&mut g, 0, "Swift Reconfiguration");
    cast_with(&mut g, s, at(copter));
    assert!(!g.types_of(copter).creature);
    // Its own crew 1 and the new crew 5; crewed again the same turn, that's later than the Aura.
    let both = by(&g, wurm);
    assert_eq!(both.len(), 2);
    act(&mut g, both[1]);
    settle(&mut g);
    assert!(g.types_of(copter).creature);
    assert_eq!(pt(&g, copter), (3, 3));
}

#[test]
fn rukarumel_adds_the_chosen_type_everywhere_it_says() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    let r = rukarumel(&mut g, 0, "Goblin");
    for zone in [Zone::Hand, Zone::Graveyard, Zone::Library, Zone::Exile] {
        let c = g.add_card(0, cid("Wurmcoil Engine"), zone);
        assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Wurm"), "{zone:?}");
        let c = g.add_card(2, cid("Wurmcoil Engine"), zone);
        assert!(!g.has_subtype(c, "Goblin"), "{zone:?}");
        let c = g.add_card(0, cid("Lightning Bolt"), zone);
        assert!(!g.has_subtype(c, "Goblin"), "{zone:?}");
    }
    assert!(g.has_subtype(mine, "Goblin") && g.has_subtype(mine, "Elf") && g.has_subtype(r, "Goblin"));
    assert!(!g.has_subtype(theirs, "Goblin"));
    // A Goblin lord sees it.
    put(&mut g, 0, "Goblin Chieftain");
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((2, 2), (1, 1)));
    assert!(g.keywords(mine).has(Keywords::HASTE));
    // As a spell too.
    let c = hand(&mut g, 0, "Wurmcoil Engine");
    act(&mut g, Action::Cast(c));
    assert_eq!(obj(&g, c).zone, Zone::Stack);
    assert!(g.has_subtype(c, "Goblin"));
}

#[test]
fn rukarumels_tokens_are_the_type_only_if_theyre_slivers() {
    let mut g = game2();
    let r = rukarumel(&mut g, 0, "Goblin");
    let treasure_like = graveyard(&mut g, 0, "Wurmcoil Engine");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    let sliver = tokens(&g, 0, "Sliver");
    assert_eq!(sliver.len(), 1);
    assert!(g.has_subtype(sliver[0], "Sliver") && g.has_subtype(sliver[0], "Goblin"));
    // Any other creature token isn't.
    let other = put(&mut g, 0, "Llanowar Elves");
    g.objects[other.0 as usize].copy_token = true;
    assert!(g.is_token(other) && !g.has_subtype(other, "Goblin"));
    let _ = treasure_like;
}

#[test]
fn rukarumels_type_is_chosen_as_it_enters_and_shared() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Rukarumel, Biologist");
    cast_with(&mut g, r, first);
    let t = obj(&g, r).chosen_type.clone().expect("a type was chosen");
    assert!(g.has_subtype(r, &t));
    // Coat of Arms: Llanowar Elves and Wurmcoil Engine share only the chosen type.
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Wurmcoil Engine");
    put(&mut g, 0, "Coat of Arms");
    assert_eq!(pt(&g, elf), (1, 1));
    rukarumel(&mut g, 0, "Sphinx");
    assert_eq!(pt(&g, elf), (3, 3));
}

#[test]
fn a_later_aura_takes_rukarumels_type_and_an_older_one_doesnt() {
    let mut g = game2();
    let x = put(&mut g, 0, "Llanowar Elves");
    let y = put(&mut g, 0, "Llanowar Elves");
    let m = hand(&mut g, 0, "Darksteel Mutation");
    cast_with(&mut g, m, at(x));
    rukarumel(&mut g, 0, "Goblin");
    tick(&mut g);
    assert!(g.has_subtype(x, "Goblin") && g.has_subtype(x, "Insect") && !g.has_subtype(x, "Elf"));
    let mut g2 = game2();
    let z = put(&mut g2, 0, "Llanowar Elves");
    rukarumel(&mut g2, 0, "Goblin");
    let m = hand(&mut g2, 0, "Darksteel Mutation");
    cast_with(&mut g2, m, at(z));
    assert!(g2.has_subtype(z, "Insect") && !g2.has_subtype(z, "Goblin"));
    assert!(g.has_subtype(y, "Goblin"));
}

/// Stormtide Leviathan waits for lane restrict2's attack rule; its lands are tested on its own card
/// with only this lane's ability.
fn tides(n: usize) -> Game {
    game_defs(n, |defs| {
        defs[cid("Stormtide Leviathan")].zones.w4c_becomes2.static_ =
            Some(W4cBecomes2Static::LandsAreIslands);
    })
}

const BLUE: usize = 1;

#[test]
fn all_lands_are_islands_as_well() {
    let mut g = tides(4);
    let forest = put(&mut g, 0, "Forest");
    let tomb = put(&mut g, 0, "Ancient Tomb");
    let theirs = put(&mut g, 3, "Bayou");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert!(!g.has_subtype(forest, "Island") && !makes(&g, 0, forest)[0][BLUE]);
    let l = put(&mut g, 2, "Stormtide Leviathan");
    for x in [forest, tomb, theirs] {
        assert!(g.has_subtype(x, "Island"));
    }
    assert!(!g.has_subtype(elf, "Island"));
    assert!(g.has_subtype(forest, "Forest") && g.has_subtype(theirs, "Swamp"));
    let m = makes(&g, 0, forest);
    assert_eq!(m, vec![[false, true, false, false, true]]); // one mana, blue or green
    assert!(makes(&g, 3, theirs)[0][BLUE]);
    assert!(makes(&g, 0, tomb).iter().all(|c| !c[BLUE])); // {C}{C} isn't {U}{U}
                                                          // Without its abilities the Leviathan still does it: that's layer 4 (CR 613.1d, 613.6).
    put(&mut g, 0, "Dress Down");
    assert!(g.has_subtype(forest, "Island") && makes(&g, 0, forest)[0][BLUE]);
    g.objects[l.0 as usize].controller = 0;
    assert!(g.has_subtype(theirs, "Island"));
}

#[test]
fn islands_and_effects_that_set_land_types() {
    // Blood Moon first: a nonbasic land is a Mountain, then an Island too.
    let mut g = tides(2);
    let bayou = put(&mut g, 0, "Bayou");
    put(&mut g, 1, "Blood Moon");
    put(&mut g, 1, "Stormtide Leviathan");
    assert!(g.has_subtype(bayou, "Mountain") && g.has_subtype(bayou, "Island"));
    assert!(!g.has_subtype(bayou, "Swamp"));
    assert_eq!(makes(&g, 0, bayou), vec![[false, true, false, true, false]]);
    // Blood Moon later: only a Mountain (CR 613.7).
    let mut g = tides(2);
    let bayou = put(&mut g, 0, "Bayou");
    let plains = put(&mut g, 0, "Plains");
    put(&mut g, 1, "Stormtide Leviathan");
    put(&mut g, 1, "Blood Moon");
    assert!(g.has_subtype(bayou, "Mountain") && !g.has_subtype(bayou, "Island"));
    assert_eq!(makes(&g, 0, bayou), vec![[false, false, false, true, false]]);
    assert!(g.has_subtype(plains, "Island"));
}

/// Everything this lane's hooks answer, for each permanent.
fn characteristics(g: &Game) -> Vec<String> {
    let types = [
        "Elf", "Goblin", "Wurm", "Insect", "Vehicle", "Pirate", "Zombie", "Island", "Swamp", "Forest",
    ];
    g.battlefield
        .iter()
        .filter(|&&x| g.def_of(x).name != "Duplicant")
        .map(|&x| {
            let subtypes = types.map(|s| g.has_subtype(x, s));
            let mana = makes(g, obj(g, x).controller, x);
            let (t, k, c) = (g.types_of(x), g.keywords(x), g.colors_of(x));
            format!(
                "{} {t:?} {subtypes:?} {k:?} {c:?} {:?} {mana:?}",
                g.def_of(x).name,
                pt(g, x)
            )
        })
        .collect()
}

#[test]
fn older_cards_are_the_same_with_the_lane_on() {
    let build = |lane: bool| {
        let mut g = game2();
        let elf = put(&mut g, 0, "Llanowar Elves");
        for c in [
            "Goblin Chieftain",
            "Bayou",
            "Ancient Tomb",
            "Mirror Entity",
            "Coat of Arms",
        ] {
            put(&mut g, 0, c);
        }
        for c in ["Wurmcoil Engine", "Mortivore", "Bayou"] {
            put(&mut g, 1, c);
        }
        let copter = put(&mut g, 0, "Smuggler's Copter");
        let m = hand(&mut g, 0, "Darksteel Mutation");
        let wurm = named(&g, 1, "Wurmcoil Engine")[0];
        if lane {
            put(&mut g, 0, "Duplicant"); // turns the hooks on; nothing is exiled with it
        }
        cast_with(&mut g, m, at(wurm));
        let crew = crews(&g, copter);
        let by_elf = crew
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(_, _, c) if *c == elf));
        act(&mut g, by_elf.expect("crew 1"));
        settle(&mut g);
        assert_eq!(g.w4c_becomes2.on, lane);
        g
    };
    // Coat of Arms counts Duplicant (a Shapeshifter) with nobody but the changeling.
    let (off, on) = (build(false), build(true));
    let without = |v: Vec<String>| {
        v.into_iter()
            .filter(|s| !s.starts_with("Mirror Entity"))
            .collect::<Vec<_>>()
    };
    assert_eq!(without(characteristics(&off)), without(characteristics(&on)));
}

// ----- Swift Reconfiguration in combat and crewed, Duplicant's size, Rukarumel's cards -----

#[test]
fn swift_reconfiguration_on_a_blocker_keeps_the_attacker_blocked() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let s = hand(&mut g, 0, "Swift Reconfiguration");
    to_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = Action::Block {
        blocker: angel,
        attacker: bears,
    };
    act(&mut g, block);
    act(&mut g, Action::FinishBlocks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let before = life(&g);
    cast_with(&mut g, s, at(angel));
    assert!(!g.types_of(angel).creature);
    let c = g.combat.as_ref().expect("in combat");
    assert!(c.is_blocked(bears), "CR 509.1h");
    assert!(
        !c.is_blocking(angel) && c.blockers_of(bears).next().is_none(),
        "CR 506.4"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), before, "still blocked");
    assert_eq!(
        (obj(&g, bears).zone, obj(&g, bears).damage),
        (Zone::Battlefield, 0)
    );
    assert_eq!(obj(&g, angel).damage, 0);
}

/// `x` gets Swift Reconfiguration and is crewed by Wurmcoil Engine.
fn swift_and_crewed(g: &mut Game, x: ObjId) {
    put(g, 0, "Wurmcoil Engine");
    let s = hand(g, 0, "Swift Reconfiguration");
    cast_with(g, s, at(x));
    assert!(!g.types_of(x).creature);
    let a = crews(g, x)[0];
    act(g, a);
    settle(g);
    let t = g.types_of(x);
    assert!(t.creature && t.artifact && g.has_subtype(x, "Vehicle"));
}

#[test]
fn a_crewed_star_creature_keeps_counting() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Llanowar Elves");
    }
    let x = put(&mut g, 0, "Splinterfright");
    assert_eq!(pt(&g, x), (3, 3));
    swift_and_crewed(&mut g, x);
    assert_eq!(pt(&g, x), (3, 3));
    graveyard(&mut g, 0, "Llanowar Elves");
    assert_eq!(pt(&g, x), (4, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(x).creature, "until end of turn");
}

#[test]
fn a_crewed_duplicant_keeps_its_size() {
    let mut g = game2();
    let (d, _) = duplicant(&mut g, "Wurmcoil Engine");
    swift_and_crewed(&mut g, d);
    assert_eq!(pt(&g, d), (6, 6));
}

#[test]
fn duplicant_counts_only_what_the_card_itself_defines() {
    // Jarad and the Wight only get bigger on the battlefield; Molimo's size is its owner's lands.
    for (name, size) in [
        ("Jarad, Golgari Lich Lord", Some((2, 2))),
        ("Wight of the Reliquary", Some((2, 2))),
        ("Molimo, Maro-Sorcerer", None),
    ] {
        let mut g = game2();
        for _ in 0..4 {
            graveyard(&mut g, 1, "Llanowar Elves");
        }
        let (d, x) = duplicant(&mut g, name);
        assert_eq!(obj(&g, x).zone, Zone::Exile);
        let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count() as i32;
        assert_eq!(pt(&g, d), size.unwrap_or((lands, lands)), "{name}");
    }
}

#[test]
fn rukarumels_type_counts_for_searches_and_costs() {
    let mut g = game2();
    let wurm = g.add_card(0, cid("Wurmcoil Engine"), Zone::Library);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    rukarumel(&mut g, 0, "Goblin");
    let m = hand(&mut g, 0, "Goblin Matron");
    let mut seen = Vec::new();
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(wurm)) {
            seen = l;
            return Action::Pick(wurm);
        }
        yes_or_first(g)
    });
    assert_eq!(obj(&g, wurm).zone, Zone::Hand, "a Goblin card");
    assert!(!seen.contains(&Action::Pick(bolt)));

    let paid = |chosen: &str| {
        let mut g = game2();
        put(&mut g, 0, "Goblin Warchief");
        rukarumel(&mut g, 0, chosen);
        let c = hand(&mut g, 0, "Wurmcoil Engine");
        act(&mut g, Action::Cast(c));
        assert_eq!(obj(&g, c).zone, Zone::Stack);
        g.permanents(0).filter(|&x| obj(&g, x).tapped).count()
    };
    assert_eq!((paid("Sphinx"), paid("Goblin")), (6, 5));
}

#[test]
fn an_opponents_rukarumel_doesnt_change_your_cards() {
    let mut g = multi(4);
    let wurm = g.add_card(0, cid("Wurmcoil Engine"), Zone::Library);
    rukarumel(&mut g, 2, "Goblin");
    let m = hand(&mut g, 0, "Goblin Matron");
    cast_with(&mut g, m, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(wurm)));
        yes_or_first(g)
    });
    assert_eq!(obj(&g, wurm).zone, Zone::Library);
}
