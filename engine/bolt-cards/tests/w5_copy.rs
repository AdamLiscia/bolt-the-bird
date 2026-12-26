//! Cards push 5, core lane copy: the cards its pieces unlock and the copy cards lane C already
//! covers (src/scripts/w5_copy.rs). Helpers copied from tests/w5_cond.rs.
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

fn game2() -> Game {
    game_with(2, 3)
}

/// Player 0 with exactly these lands (no others); the other seats with three of each basic.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 1..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..3 {
                put(&mut g, p, land);
            }
        }
    }
    for l in lands {
        put(&mut g, 0, l);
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.objects[x.0 as usize].tapped)
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` with `action`, answering targets with `want` in order, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority around until seat `q` has it (the stack and step unchanged by the passes, as
/// long as nothing resolves).
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

// ---- more helpers ----

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (s.card_count()..s.defs.len())
        .find(|&i| s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Answers target prompts with `want` in order, `Pick` decisions with `picks` in order (each only
/// when offered), anything else with the first legal action.
fn seq(want: Vec<Target>, picks: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let (mut t, mut p) = (0, 0);
    move |g: &Game| {
        let l = g.legal_actions();
        if let Pending::ChooseTarget(_) = g.pending {
            if t < want.len() && l.contains(&Action::Target(want[t])) {
                t += 1;
                return Action::Target(want[t - 1]);
            }
        }
        if p < picks.len() && l.contains(&Action::Pick(picks[p])) {
            p += 1;
            return Action::Pick(picks[p - 1]);
        }
        l[0]
    }
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Casts `card` (a creature with an enters trigger) and passes until that trigger is on the stack
/// with seat 0 to act.
fn cast_to_trigger(g: &mut Game, card: ObjId) {
    act(g, Action::Cast(card));
    pass_until(g, |g| {
        zone(g, card) == Zone::Battlefield && g.items.len() == 1 && g.pending == Pending::Priority(0)
    });
}

/// Kills `victim` with seat 0's Murder and resolves everything.
fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_at(g, Action::Cast(m), vec![obj(victim)]);
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// The activated ability of `card` that sacrifices it (Mind Stone's draw).
fn sacrifice_ability(g: &Game, card: ObjId) -> usize {
    g.def_of(card)
        .activated
        .iter()
        .position(|a| a.sacrifice_self)
        .expect("a sacrifice ability")
}

// ---- enters as a copy ----

#[test]
fn machine_gods_effigy_enters_as_a_noncreature_artifact_copy_that_taps_for_blue() {
    supported("Machine God's Effigy");
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let e = hand(&mut g, 0, "Machine God's Effigy");
    act(&mut g, Action::Cast(e));
    run(&mut g, seq(vec![], vec![angel]));
    assert_eq!(g.def_of(e).name, "Serra Angel");
    let t = g.types_of(e);
    assert!(t.artifact && !t.creature, "an artifact, not a creature");
    assert!(!g.has_subtype(e, "Angel"), "no creature types");
    assert!(g.def_of(e).mana.is_some_and(|m| m.colors[1]), "{{T}}: Add {{U}}");
    // A creature with its own mana ability keeps it and gets "{T}: Add {U}." besides.
    let elves = put(&mut g, 1, "Llanowar Elves");
    let e2 = hand(&mut g, 0, "Machine God's Effigy");
    act(&mut g, Action::Cast(e2));
    run(&mut g, seq(vec![], vec![elves]));
    assert_eq!(g.def_of(e2).name, "Llanowar Elves");
    assert!(g.def_of(e2).mana.is_some_and(|m| m.colors[4]));
    let blue = g
        .def_of(e2)
        .activated
        .iter()
        .any(|a| a.tap && format!("{:?}", a.ability.effects).contains("AddMana { color: Blue, n: 1 }"));
    assert!(blue, "and {{T}}: Add {{U}}");
    assert!(!g.types_of(e2).creature);
    // Not copying anything: it's itself, tapping for {U}.
    let e3 = hand(&mut g, 0, "Machine God's Effigy");
    act(&mut g, Action::Cast(e3));
    run(&mut g, |g| if can(g, Action::No) { Action::No } else { first(g) });
    assert_eq!(g.def_of(e3).name, "Machine God's Effigy");
}

#[test]
fn colossal_clone_master_copies_without_legendary_and_counts_land_names() {
    supported("Colossal Clone Master");
    let mut g = game2();
    let legend = put(&mut g, 1, "Ms. Bumbleflower");
    assert!(g.types_of(legend).legendary);
    let c = hand(&mut g, 0, "Colossal Clone Master");
    act(&mut g, Action::Cast(c));
    run(&mut g, seq(vec![], vec![legend]));
    assert_eq!(g.def_of(c).name, "Ms. Bumbleflower");
    assert!(!g.types_of(c).legendary, "it isn't legendary");
    // Plains, Island, Swamp, Mountain and Forest: five differently named lands.
    assert_eq!((g.power(c), g.toughness(c)), (5, 5));
    put(&mut g, 0, "Plains");
    assert_eq!(g.power(c), 5, "another Plains is no new name");
    put(&mut g, 0, "Mind Stone");
    assert_eq!(g.power(c), 5);
}

// ---- token copies with an exception ----

#[test]
fn adagia_makes_a_legendary_token_copy_at_twelve_charge_counters() {
    supported("Adagia, Windswept Bastion");
    let mut g = game2();
    let a = put(&mut g, 0, "Adagia, Windswept Bastion");
    let ring = put(&mut g, 0, "Sol Ring");
    g.objects[a.0 as usize].kind_counters = 11;
    assert!(!can(&g, Action::Activate(a, 1)), "not before 12");
    g.objects[a.0 as usize].kind_counters = 12;
    cast_at(&mut g, Action::Activate(a, 1), vec![obj(ring)]);
    let copies: Vec<ObjId> = named(&g, 0, "Sol Ring")
        .into_iter()
        .filter(|&x| g.is_token(x))
        .collect();
    assert_eq!(copies.len(), 1);
    assert!(g.types_of(copies[0]).legendary, "except it's legendary");
    assert!(!g.types_of(ring).legendary);
}

#[test]
fn gruff_triplets_makes_two_copies_and_shares_its_power_when_it_dies() {
    supported("Gruff Triplets");
    let mut g = game2();
    let c = hand(&mut g, 0, "Gruff Triplets");
    cast_at(&mut g, Action::Cast(c), vec![]);
    let all = named(&g, 0, "Gruff Triplets");
    assert_eq!(
        all.len(),
        3,
        "the card and two token copies (the copies don't copy again)"
    );
    let toks: Vec<ObjId> = all.iter().copied().filter(|&x| g.is_token(x)).collect();
    assert_eq!(toks.len(), 2);
    murder(&mut g, c);
    for t in toks {
        assert_eq!(g.power(t), 6, "three +1/+1 counters from the 3-power Triplets");
    }
}

#[test]
fn life_of_the_party_gives_each_opponent_a_goaded_copy_four_players() {
    supported("Life of the Party");
    let mut g = game_with(4, 3);
    let c = hand(&mut g, 0, "Life of the Party");
    cast_at(&mut g, Action::Cast(c), vec![]);
    for q in 1..4 {
        let t = named(&g, q, "Life of the Party");
        assert_eq!(t.len(), 1, "seat {q} has a copy");
        assert!(g.is_token(t[0]));
        let goaded = g
            .goaded
            .iter()
            .any(|&(x, _, until, by)| x == t[0] && until == u32::MAX && by == 0);
        assert!(goaded, "goaded by seat 0 for the rest of the game");
    }
    assert_eq!(named(&g, 0, "Life of the Party").len(), 1, "none for you");
}

#[test]
fn life_of_the_party_attacks_for_the_creatures_you_control() {
    let mut g = game2();
    let c = put(&mut g, 0, "Life of the Party");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(g.power(c), 2, "+2/+0: two creatures");
}

#[test]
fn ran_and_shaw_copies_itself_only_when_cast_with_three_dragons_or_lessons() {
    supported("Ran and Shaw");
    let mut g = game2();
    for _ in 0..2 {
        graveyard(&mut g, 0, "Firebending Lesson");
    }
    let r = hand(&mut g, 0, "Ran and Shaw");
    cast_at(&mut g, Action::Cast(r), vec![]);
    assert_eq!(named(&g, 0, "Ran and Shaw").len(), 1, "two isn't three");
    let mut g = game2();
    for _ in 0..2 {
        graveyard(&mut g, 0, "Firebending Lesson");
    }
    graveyard(&mut g, 0, "Shivan Dragon");
    let r = hand(&mut g, 0, "Ran and Shaw");
    cast_at(&mut g, Action::Cast(r), vec![]);
    let all = named(&g, 0, "Ran and Shaw");
    assert_eq!(all.len(), 2, "a Dragon and two Lessons");
    let t = all.into_iter().find(|&x| g.is_token(x)).unwrap();
    assert!(!g.types_of(t).legendary && g.types_of(r).legendary);
    // Not cast: no copy.
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Shivan Dragon");
    }
    put(&mut g, 0, "Ran and Shaw");
    settle(&mut g);
    assert_eq!(named(&g, 0, "Ran and Shaw").len(), 1);
}

#[test]
fn god_pharaohs_gift_makes_a_hasty_four_four_black_zombie_copy() {
    supported("God-Pharaoh's Gift");
    let mut g = game2();
    put(&mut g, 0, "God-Pharaoh's Gift");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.step, Step::BeginCombat);
    run(&mut g, seq(vec![], vec![angel]));
    assert_eq!(zone(&g, angel), Zone::Exile);
    let t = tokens(&g, 0, "Serra Angel");
    assert_eq!(t.len(), 1);
    let t = t[0];
    assert_eq!((g.power(t), g.toughness(t)), (4, 4));
    assert_eq!(g.colors_of(t), [false, false, true, false, false]);
    assert!(g.has_subtype(t, "Zombie") && !g.has_subtype(t, "Angel"));
    assert!(g.keywords(t).has(Keywords::FLYING) && g.keywords(t).has(Keywords::HASTE));
}

#[test]
fn god_pharaohs_gift_may_decline() {
    let mut g = game2();
    put(&mut g, 0, "God-Pharaoh's Gift");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    run(&mut g, |g| if can(g, Action::No) { Action::No } else { first(g) });
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert!(tokens(&g, 0, "Serra Angel").is_empty());
}

#[test]
fn heart_piercer_manticore_flings_a_sacrificed_creature_and_embalms() {
    supported("Heart-Piercer Manticore");
    let mut g = game2();
    let ogre = put(&mut g, 0, "Serra Angel");
    let m = hand(&mut g, 0, "Heart-Piercer Manticore");
    act(&mut g, Action::Cast(m));
    run(&mut g, seq(vec![Target::Player(1)], vec![ogre]));
    assert_eq!(zone(&g, ogre), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 36], "the sacrificed creature's power");
    // Embalm, from the graveyard, as a sorcery.
    let card = graveyard(&mut g, 0, "Heart-Piercer Manticore");
    let n = g
        .def_of(card)
        .activated
        .iter()
        .position(|a| a.from_graveyard)
        .unwrap();
    act(&mut g, Action::Activate(card, n));
    run(&mut g, |g| if can(g, Action::No) { Action::No } else { first(g) });
    assert_eq!(zone(&g, card), Zone::Exile);
    let t = tokens(&g, 0, "Heart-Piercer Manticore");
    assert_eq!(t.len(), 1);
    let t = t[0];
    assert_eq!(g.colors_of(t), [true, false, false, false, false], "white");
    assert!(g.has_subtype(t, "Zombie") && g.has_subtype(t, "Manticore"));
    assert_eq!(g.def_of(t).cost.mana_value(), 0, "no mana cost");
    assert_eq!((g.power(t), g.toughness(t)), (4, 3));
}

// ---- copies of spells ----

#[test]
fn tempest_technique_storm_copies_become_token_auras_on_new_targets() {
    supported("Tempest Technique");
    let mut g = game2();
    let (bear, angel) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    let opt = hand(&mut g, 0, "Opt");
    cast_at(&mut g, Action::Cast(opt), vec![]);
    let tt = hand(&mut g, 0, "Tempest Technique");
    act(&mut g, Action::Cast(tt));
    run(&mut g, seq(vec![obj(bear), obj(angel)], vec![]));
    let auras = named(&g, 0, "Tempest Technique");
    assert_eq!(auras.len(), 2, "the card and one storm copy");
    let tok = auras
        .into_iter()
        .find(|&x| g.is_token(x))
        .expect("the copy became a token");
    assert_eq!(g.objects[tok.0 as usize].attached_to.map(|a| a.0), Some(angel));
    assert_eq!(g.objects[tt.0 as usize].attached_to.map(|a| a.0), Some(bear));
    // Two enchantments: +2/+2 each.
    assert_eq!(g.power(bear), 4);
    assert_eq!(g.power(angel), 6);
}

#[test]
fn follow_the_bodies_copies_for_each_permanent_put_into_a_graveyard_this_turn() {
    supported("Follow the Bodies");
    let mut g = game_with(2, 5);
    // In the game from the start, as every card of a real game is.
    let f = hand(&mut g, 0, "Follow the Bodies");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    murder(&mut g, a);
    murder(&mut g, b);
    cast_at(&mut g, Action::Cast(f), vec![]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 3, "the spell and two copies");
}

#[test]
fn ominous_harvest_gravestorm_aims_at_a_far_opponent_four_players() {
    supported("Ominous Harvest");
    let mut g = game_with(4, 3);
    let o = hand(&mut g, 0, "Ominous Harvest");
    let a = put(&mut g, 3, "Grizzly Bears");
    murder(&mut g, a);
    let before = hand_len(&g, 2);
    cast_at(
        &mut g,
        Action::Cast(o),
        vec![Target::Player(2), Target::Player(2)],
    );
    assert_eq!(hand_len(&g, 2), before + 2, "the spell and one copy");
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    // Nothing went to a graveyard on the next turn of seat 0: no copies.
    let mut g = game_with(4, 3);
    let o = hand(&mut g, 0, "Ominous Harvest");
    let before = hand_len(&g, 2);
    cast_at(&mut g, Action::Cast(o), vec![Target::Player(2)]);
    assert_eq!(hand_len(&g, 2), before + 1);
}

// ---- copies of abilities ----

#[test]
fn echo_copies_a_creature_sources_ability_but_not_an_artifacts() {
    supported("Echo, Perceptive Prodigy");
    let mut g = game2();
    let echo = put(&mut g, 0, "Echo, Perceptive Prodigy");
    let wall = hand(&mut g, 0, "Wall of Omens");
    cast_to_trigger(&mut g, wall);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(echo, 0));
    assert!(object_targets(&g).contains(&wall));
    run(&mut g, pick(vec![obj(wall)]));
    assert_eq!(hand_len(&g, 0), before + 2, "Wall of Omens' trigger and its copy");
    // Mind Stone is an artifact: its ability isn't a creature source's.
    let mut g = game2();
    let echo = put(&mut g, 0, "Echo, Perceptive Prodigy");
    let stone = put(&mut g, 0, "Mind Stone");
    let n = sacrifice_ability(&g, stone);
    act(&mut g, Action::Activate(stone, n));
    assert!(
        !can(&g, Action::Activate(echo, 0)),
        "no ability from a creature source to target"
    );
}

#[test]
fn abstruse_archaic_copies_a_colorless_sources_ability_only() {
    supported("Abstruse Archaic");
    let mut g = game2();
    let arch = put(&mut g, 0, "Abstruse Archaic");
    let stone = put(&mut g, 0, "Mind Stone");
    let n = sacrifice_ability(&g, stone);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(stone, n));
    act(&mut g, Action::Activate(arch, 0));
    run(&mut g, pick(vec![obj(stone)]));
    assert_eq!(hand_len(&g, 0), before + 2, "Mind Stone's draw and its copy");
    // Wall of Omens is white.
    let mut g = game2();
    let arch = put(&mut g, 0, "Abstruse Archaic");
    let wall = hand(&mut g, 0, "Wall of Omens");
    cast_to_trigger(&mut g, wall);
    assert!(!can(&g, Action::Activate(arch, 0)));
}

#[test]
fn mister_fantastic_copies_a_triggered_ability_twice() {
    supported("Mister Fantastic");
    let mut g = game2();
    let mf = put(&mut g, 0, "Mister Fantastic");
    let wall = hand(&mut g, 0, "Wall of Omens");
    cast_to_trigger(&mut g, wall);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(mf, 0));
    run(&mut g, pick(vec![obj(wall)]));
    assert_eq!(hand_len(&g, 0), before + 3, "the trigger and two copies");
    // An activated ability isn't a triggered one.
    let mut g = game2();
    let mf = put(&mut g, 0, "Mister Fantastic");
    let stone = put(&mut g, 0, "Mind Stone");
    let n = sacrifice_ability(&g, stone);
    act(&mut g, Action::Activate(stone, n));
    assert!(!can(&g, Action::Activate(mf, 0)));
}

#[test]
fn mister_fantastic_draws_at_combat_after_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Mister Fantastic");
    let before = hand_len(&g, 0);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before, "no noncreature spell yet");
    let mut g = game2();
    put(&mut g, 0, "Mister Fantastic");
    let opt = hand(&mut g, 0, "Opt");
    cast_at(&mut g, Action::Cast(opt), vec![]);
    let before = hand_len(&g, 0);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 1);
}

// ---- populate with a rider ----

#[test]
fn determined_iteration_populates_a_hasty_token_sacrificed_at_end_step() {
    supported("Determined Iteration");
    let mut g = game2();
    put(&mut g, 0, "Determined Iteration");
    let soldier = token(&mut g, 0, "Soldier");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    let all = tokens(&g, 0, "Soldier");
    assert_eq!(all.len(), 2);
    let new = all.into_iter().find(|&x| x != soldier).unwrap();
    assert!(g.keywords(new).has(Keywords::HASTE));
    assert!(!g.keywords(soldier).has(Keywords::HASTE));
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(
        tokens(&g, 0, "Soldier"),
        vec![soldier],
        "sacrificed at the end step"
    );
}

#[test]
fn determined_iteration_lets_you_pick_the_token() {
    let mut g = game2();
    put(&mut g, 0, "Determined Iteration");
    token(&mut g, 0, "Soldier");
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Battlefield);
    g.objects[angel.0 as usize].copy_token = true;
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    run(&mut g, seq(vec![], vec![angel]));
    let angels = named(&g, 0, "Serra Angel");
    assert_eq!(angels.len(), 2, "a copy of the token picked");
    let new = angels.into_iter().find(|&x| x != angel).unwrap();
    assert!(g.keywords(new).has(Keywords::HASTE));
    assert!(g.objects[new.0 as usize].sacrifice_at_end);
}

// ---- batch 2 ----

/// The cycling ability of `card` in hand.
fn cycling(g: &Game, card: ObjId) -> usize {
    g.def_of(card)
        .activated
        .iter()
        .position(|a| a.from_hand_discard)
        .expect("cycling")
}

#[test]
fn crystalline_resonance_becomes_a_copy_until_your_next_turn_when_you_cycle() {
    supported("Crystalline Resonance");
    let mut g = game2();
    let r = put(&mut g, 0, "Crystalline Resonance");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Lonely Sandbar");
    let n = cycling(&g, c);
    act(&mut g, Action::Activate(c, n));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(angel))) {
            Action::Target(obj(angel))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(r).name, "Serra Angel");
    assert!(g.types_of(r).creature);
    let keeps = g
        .def_of(r)
        .triggers
        .iter()
        .any(|t| format!("{:?}", t.when).contains("YouCycle"));
    assert!(keeps, "except it has this ability");
    // Until your next turn.
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(r).name, "Serra Angel");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.def_of(r).name, "Crystalline Resonance");
}

#[test]
fn crystalline_resonance_ignores_an_opponents_cycling() {
    let mut g = game2();
    let r = put(&mut g, 0, "Crystalline Resonance");
    put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 1, "Lonely Sandbar");
    act(&mut g, Action::PassPriority);
    let n = cycling(&g, c);
    act(&mut g, Action::Activate(c, n));
    assert!(g.triggered.is_empty() && g.items.len() <= 1);
    settle(&mut g);
    assert_eq!(g.def_of(r).name, "Crystalline Resonance");
}

#[test]
fn taskmaster_copies_a_graveyard_creature_keeping_his_name_and_types() {
    supported("Taskmaster, Mercenary Mimic");
    let mut g = game2();
    let t = put(&mut g, 0, "Taskmaster, Mercenary Mimic");
    let angel = graveyard(&mut g, 1, "Serra Angel");
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        if g.turn == 5 && matches!(g.pending, Pending::ChooseTarget(_)) {
            break;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert!(
        object_targets(&g).contains(&angel),
        "a creature card in a graveyard"
    );
    run(&mut g, pick(vec![obj(angel)]));
    let d = g.def_of(t);
    assert_eq!(d.name, "Taskmaster, Mercenary Mimic");
    assert_eq!((g.power(t), g.toughness(t)), (4, 4));
    assert!(g.keywords(t).has(Keywords::FLYING));
    assert!(g.types_of(t).legendary);
    assert!(g.has_subtype(t, "Villain") && !g.has_subtype(t, "Angel"));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn watchful_radstag_copies_itself_when_it_evolves() {
    supported("Watchful Radstag");
    let mut g = game2();
    let r = put(&mut g, 0, "Watchful Radstag");
    let a = hand(&mut g, 0, "Serra Angel");
    cast_at(&mut g, Action::Cast(a), vec![]);
    assert_eq!(g.power(r), 3, "evolved");
    let all = named(&g, 0, "Watchful Radstag");
    assert_eq!(all.len(), 2, "and a token copy of it");
    let t = all.into_iter().find(|&x| x != r).unwrap();
    assert!(g.is_token(t));
    assert_eq!(g.power(t), 2, "counters aren't copied");
    // A smaller creature: no evolve, no copy.
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(b), vec![]);
    assert_eq!(named(&g, 0, "Watchful Radstag").len(), 2);
}

#[test]
fn watchful_radstag_makes_no_copy_when_the_counter_is_prevented() {
    let mut g = game2();
    let r = put(&mut g, 0, "Watchful Radstag");
    let aura = put(&mut g, 0, "Blossombind");
    g.objects[aura.0 as usize].attached_to = Some((r, g.obj(r).zcc));
    let a = hand(&mut g, 0, "Serra Angel");
    cast_at(&mut g, Action::Cast(a), vec![]);
    assert_eq!(g.power(r), 2, "can't have counters put on it");
    assert_eq!(
        named(&g, 0, "Watchful Radstag").len(),
        1,
        "it didn't evolve: no copy"
    );
}

#[test]
fn nascent_metamorph_copies_a_far_opponents_revealed_creature_four_players() {
    supported("Nascent Metamorph");
    let mut g = game_with(4, 3);
    let m = put(&mut g, 0, "Nascent Metamorph");
    let angel = g.add_card(2, cid("Serra Angel"), Zone::Library);
    g.add_card(2, cid("Plains"), Zone::Library);
    g.add_card(2, cid("Island"), Zone::Library);
    let size = g.players[2].library.len();
    act(&mut g, Action::PassPriority);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(m, 1));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.def_of(m).name, "Serra Angel");
    assert_eq!(g.players[2].library.len(), size);
    assert!(
        g.players[2].library[..3].contains(&angel),
        "the revealed cards go to the bottom"
    );
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.def_of(m).name, "Nascent Metamorph", "until end of turn");
}

#[test]
fn gyrus_enters_with_the_mana_spent_and_attacks_with_a_copy() {
    supported("Gyrus, Waker of Corpses");
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Gyrus, Waker of Corpses");
    cast_at(&mut g, Action::CastX(c, 1), vec![]);
    assert_eq!(g.power(c), 4, "four mana spent");
    g.objects[c.0 as usize].since_turn = 0;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    assert!(
        !object_targets(&g).contains(&angel),
        "4 power isn't lesser than 4"
    );
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, bears), Zone::Exile);
    let t = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(t.len(), 1);
    assert!(g.objects[t[0].0 as usize].tapped);
    assert!(
        g.combat.as_ref().unwrap().attackers.contains(&t[0]),
        "tapped and attacking"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(
        tokens(&g, 0, "Grizzly Bears").is_empty(),
        "exiled at end of combat"
    );
    assert_eq!(life(&g)[1], 40 - 4 - 2);
}

#[test]
fn mirror_match_blocks_each_attacker_with_a_copy_of_it() {
    supported("Mirror Match");
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let mm = hand(&mut g, 0, "Mirror Match");
    assert!(
        !can(&g, Action::Cast(mm)),
        "only during the declare blockers step"
    );
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(angel));
    act(&mut g, Action::FinishAttacks);
    // No creatures to block with: priority in the declare blockers step.
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(mm));
    run(&mut g, first);
    let copy = tokens(&g, 0, "Serra Angel");
    assert_eq!(copy.len(), 1);
    assert!(
        g.combat.as_ref().unwrap().blocks.contains(&(copy[0], angel)),
        "blocking the attacker"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[0], 40, "blocked");
    assert_eq!(zone(&g, angel), Zone::Graveyard, "the copy dealt it 4");
    assert!(tokens(&g, 0, "Serra Angel").is_empty());
}

#[test]
fn crackling_spellslinger_gives_the_next_instant_or_sorcery_storm() {
    supported("Crackling Spellslinger");
    let mut g = game_with(2, 4);
    let opt = hand(&mut g, 0, "Opt");
    cast_at(&mut g, Action::Cast(opt), vec![]);
    let c = hand(&mut g, 0, "Crackling Spellslinger");
    cast_at(&mut g, Action::Cast(c), vec![]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let p1 = Target::Player(1);
    cast_at(&mut g, Action::Cast(bolt), vec![p1, p1, p1]);
    assert_eq!(
        life(&g)[1],
        40 - 9,
        "the Bolt and two storm copies (Opt and the Spellslinger)"
    );
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![p1]);
    assert_eq!(life(&g)[1], 40 - 12, "only the next one");
}

#[test]
fn crackling_spellslinger_needs_to_be_cast() {
    let mut g = game2();
    put(&mut g, 0, "Crackling Spellslinger");
    settle(&mut g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(1)]);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn case_of_the_shifting_visage_copies_nonlegendary_creature_spells_once_solved() {
    supported("Case of the Shifting Visage");
    let mut g = game_with(2, 4);
    let case = put(&mut g, 0, "Case of the Shifting Visage");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(b), vec![]);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "unsolved");
    // Solved at the end step with fifteen cards in the graveyard.
    for _ in 0..15 {
        graveyard(&mut g, 0, "Plains");
    }
    advance(&mut g, |g| g.turn == 4);
    assert!(g.objects[case.0 as usize].class_level >= 2, "solved");
    turn_of(&mut g, 5, 0);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(b), vec![]);
    let bears = named(&g, 0, "Grizzly Bears");
    assert_eq!(bears.len(), 3, "the new one and its token copy");
    assert_eq!(bears.iter().filter(|&&x| g.is_token(x)).count(), 1);
    let legend = hand(&mut g, 0, "Ms. Bumbleflower");
    cast_at(&mut g, Action::Cast(legend), vec![]);
    assert_eq!(named(&g, 0, "Ms. Bumbleflower").len(), 1, "not a legendary one");
}

// ---- the lane ----

#[test]
fn every_lane_w5_copy_card_is_supported() {
    for name in bolt_cards::scripts::W5_COPY_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // - Gwyndala, the Progeny: the Neuroflux Heirloom Equipment token isn't in the token assets.
    // - Lwaxana Troi, Charming Guest: "may not untap" with doubled triggers of another creature.
    // - Twinning Staff: a copy-a-spell replacement ("one more copy") on every copy effect.
    // - Combadge, Starfleet Communicator: "copy this permanent spell" on cast, plus the
    //   Communicator-attached count.
    // - Dominion Saboteur: enter as a copy that keeps the copied permanent's counters.
    // - Aboleth Spawn: copying another player's creature's enters trigger as yours.
    // - Codie, Ravenous Codex: prepared spells (another lane's mechanic).
    // - Magus Lucea Kane: "copy the next spell or ability with {X}" delayed watcher on abilities.
    // - Vizier of Many Faces: the embalm rider only when the copy is embalmed (a choice on entering).
    // - Exterminator Magmarch: copy aimed at another opponent's permanent per opponent.
    // - Way of the Cryomancer: a granted planeswalker ability with a delayed copy trigger.
    // - Vesuvan Shapeshifter: copy as it's turned face up, and the face-down upkeep trigger.
    // - Secret Invasion: becomes a copy for as long as an Aura remains attached.
    // - Battlemage's Bracers, Ashnod the Uncaring, Leori, Unbound Flourishing: copying an
    //   activated ability as it's activated (no activation-copy hook yet).
    // - Pyromancer's Goggles: mana that copies the spell it paid for.
    // - Radiant Performer: a copy for each other legal target.
    // - Shadow Kin: become a copy of a milled card keeping the ability (mill-then-pick).
    // - Wondrous Crucible, Mysterious Stranger: random choice of the copied card.
    // - The Cloning of Shredder, The Master, Formed Anew, The Eleventh Hour, Curie, Changing
    //   Loyalty, Spinerock Tyrant, Moonlit Meditation, Spider-Verse, Mimeoplasm, Terra, Pit
    //   Automaton: each a bespoke copy rule (Saga exile links, takeover counters, Prisoner Zero
    //   naming, replicate on an Aura, wither on both, first-token replacement, outside-the-hand
    //   cast copy, X-card exile at entry, Saga lore counters, exhaust-only mana).
    // - Leitmotif Composer: "creatures named ... can't be blocked" needs a named-group static.
    // - Gogo, Master of Mimicry: "can't be copied" isn't honoured by the other copy effects.
    // - Multiplayer ([needs:multiplayer]) cards: not reached this round (left on their park lines).
}

/// Only this lane's cards use core lane copy's pieces (`Filter::w5c_copy`, `Effect::LaneW5cCopy`,
/// `W5cCopyExt`).
#[test]
fn only_lane_w5_copy_cards_use_the_copy_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_COPY_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_copy != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.omen
                );
                s.contains("LaneW5cCopy")
                    || s.matches("w5c_copy: ").count() != s.matches("w5c_copy: None").count()
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane copy's pieces",
                d.name
            );
        }
    }
}
