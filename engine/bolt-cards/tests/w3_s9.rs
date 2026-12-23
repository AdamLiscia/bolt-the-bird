//! Cards push 3, Standard lane S9. Scripts in src/scripts/w3_s9.rs. Helpers copied from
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Casts `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_at(g: &mut Game, name: &str, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, pick(want));
    c
}

/// Casts mode `m` of `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_mode(g: &mut Game, name: &str, m: u8, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastModal(c, m));
    run(g, pick(want));
    c
}

/// Whether `a` is legal now.
fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the next declare attackers step and attacks with `who`; attack triggers wait on the
/// stack.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Finishes combat unblocked.
fn after_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

#[test]
fn every_lane_w3_s9_card_is_supported() {
    // Already supported without a script (no rules text): Tyrox, Saurid Tyrant.
    supported("Tyrox, Saurid Tyrant");
    // Parked, one line per card in list order.
    // Nameless Inversion: needs lose creature types until end of turn — the +3/-3 exists, nothing removes all creature types
    // Barbed Bloodletter: needs wither until end of turn — wither is only a printed flag, it can't be granted
    // Brambleback Brute: needs choosing which counter to remove as a cost — the engine picks the kind for "Remove a counter from this creature"
    // Secret of Bloodbending: needs waterbend — no waterbend spell cost; also no control of a player during one combat phase
    // Avatar Aang // Aang, Master of Elements: needs waterbend — no "whenever you waterbend, earthbend, firebend, or airbend" trigger; also needs firebending
    // Spirit Water Revival: needs waterbend — no optional waterbend spell cost
    // Foggy Swamp Visions: needs waterbend — no waterbend {X} spell cost
    // Diligent Zookeeper: needs scale by creature types — nothing counts a creature's own types for a static
    // Benevolent River Spirit: needs waterbend — no waterbend spell cost
    for name in bolt_cards::scripts::W3_S9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn unwelcome_sprite_surveils_on_an_opponents_turn_only() {
    let mut g = game2();
    put(&mut g, 0, "Unwelcome Sprite");
    let face = Action::Target(Target::Player(1));
    let c = hand(&mut g, 0, "Lightning Bolt");
    let top = g.players[0].library.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| if legal(g, face) { face } else { first(g) });
    assert_eq!(g.players[0].library.len(), top);
    assert_eq!(g.players[0].graveyard.len(), 1, "no surveil on your own turn");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let c = hand(&mut g, 0, "Lightning Bolt");
    let before = g.players[0].library.len();
    act(&mut g, Action::Cast(c));
    let mut asked = 0;
    run(&mut g, |g: &Game| {
        if legal(g, face) {
            return face;
        }
        asked += 1;
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!(asked > 0, "surveil 2 asks");
    assert_eq!(
        g.players[0].library.len(),
        before - 2,
        "both cards were put into the graveyard"
    );
}

#[test]
fn giantfall_bites_or_destroys_an_artifact() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giantfall");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![mine], "your creature first");
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "it isn't a fight");
    let mut g = game2();
    let a = put(&mut g, 1, "Manalith");
    cast_mode(&mut g, "Giantfall", 1, vec![Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn warren_torchmaster_blights_to_give_haste() {
    for yes in [true, false] {
        let mut g = game2();
        let t = put(&mut g, 0, "Warren Torchmaster");
        let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
        advance(&mut g, |g| !g.items.is_empty());
        run(&mut g, |g: &Game| {
            for a in [Action::Pick(t), Action::Target(Target::Object(b))] {
                if legal(g, a) && (yes || a != Action::Pick(t)) {
                    return a;
                }
            }
            no_or_first(g)
        });
        assert_eq!(g.keywords(b).has(Keywords::HASTE), yes);
        assert_eq!(g.power(t), if yes { 1 } else { 2 });
    }
}

#[test]
fn boggart_cursecrafter_pings_for_other_goblins_only() {
    let mut g = game2();
    put(&mut g, 0, "Boggart Cursecrafter");
    let gob = put(&mut g, 0, "Skirk Prospector");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Skirk Prospector");
    let before = life(&g)[1];
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(bear)]);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(theirs)]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], before);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(gob)]);
    assert_eq!(life(&g)[1], before - 1);
}

#[test]
fn thoughtweft_lieutenant_pumps_for_itself_and_kithkin() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, "Thoughtweft Lieutenant", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    cast_at(&mut g, "Grizzly Bears", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 3, "not a Kithkin");
    cast_at(&mut g, "Surly Farrier", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 4);
}

#[test]
fn liminal_hold_exiles_until_it_leaves_and_gains_life() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g)[0];
    let c = cast_at(&mut g, "Liminal Hold", vec![Target::Object(b)]);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(life(&g)[0], before + 2);
    cast_at(&mut g, "Disenchant", vec![Target::Object(c)]);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
    // No target: the life still comes.
    let mut g = game2();
    let before = life(&g)[0];
    cast_at(&mut g, "Liminal Hold", vec![]);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn glamermite_taps_or_untaps() {
    for m in 0..2u8 {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = m == 1;
        let c = hand(&mut g, 0, "Glamermite");
        cast_with(&mut g, c, |g: &Game| {
            [Action::Mode(m), Action::Target(Target::Object(b))]
                .into_iter()
                .find(|&a| legal(g, a))
                .unwrap_or_else(|| first(g))
        });
        assert_eq!(g.obj(b).tapped, m == 0);
    }
}

#[test]
fn kulrath_zealot_exiles_to_play_and_landcycles() {
    let mut g = game2();
    let x = *g.players[0].library.last().unwrap();
    cast_at(&mut g, "Kulrath Zealot", vec![]);
    assert_eq!(g.obj(x).zone, Zone::Exile);
    assert!(legal(&g, Action::PlayLand(x)));
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert!(legal(&g, Action::PlayLand(x)), "until the end of your next turn");
    turn_of(&mut g, 6, 1);
    turn_of(&mut g, 7, 0);
    assert!(!legal(&g, Action::PlayLand(x)));
    let z = hand(&mut g, 0, "Kulrath Zealot");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(z, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "a basic land for the Zealot");
}

#[test]
fn surly_farrier_pumps_as_a_sorcery() {
    let mut g = game2();
    let f = put(&mut g, 0, "Surly Farrier");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    assert!(g.obj(f).tapped);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    g.objects[f.0 as usize].tapped = false;
    assert!(!legal(&g, Action::Activate(f, 0)), "sorcery timing");
}

#[test]
fn mischievous_sneakling_is_every_creature_type_at_instant_speed() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let c = cast_at(&mut g, "Mischievous Sneakling", vec![]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Elf"));
}

#[test]
fn earth_kings_lieutenant_grows_allies_and_itself() {
    let mut g = game2();
    let ally = put(&mut g, 0, "Avatar Enthusiasts");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Zulaport Cutthroat");
    let c = cast_at(&mut g, "Earth King's Lieutenant", vec![]);
    assert!(counters(&g, ally) >= 1);
    assert_eq!(
        (counters(&g, bear), counters(&g, theirs), counters(&g, c)),
        (0, 0, 0)
    );
    cast_at(&mut g, "Zulaport Cutthroat", vec![]);
    assert_eq!(counters(&g, c), 1);
    cast_at(&mut g, "Grizzly Bears", vec![]);
    assert_eq!(counters(&g, c), 1, "not an Ally");
}

#[test]
fn sandbender_scavengers_grow_and_return_a_creature_within_their_power() {
    for yes in [true, false] {
        let mut g = game2();
        let sc = put(&mut g, 0, "Sandbender Scavengers");
        let seer = put(&mut g, 0, "Viscera Seer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let big = graveyard(&mut g, 0, "Serra Angel");
        act(&mut g, Action::ActivateWith(seer, 0, bear));
        settle(&mut g);
        assert_eq!(counters(&g, sc), 1);
        act(&mut g, Action::ActivateWith(seer, 0, sc));
        let mut offered = vec![];
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
                return Action::Target(Target::Object(bear));
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(big).zone, Zone::Graveyard);
        if yes {
            assert_eq!(g.obj(sc).zone, Zone::Exile);
            assert_eq!(offered, vec![bear], "power 2: not the Angel");
            assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        } else {
            assert_eq!(g.obj(sc).zone, Zone::Graveyard);
            assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        }
    }
}
