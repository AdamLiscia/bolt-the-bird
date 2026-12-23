//! Push 4 core, lane facedown. Scripts in src/scripts/w4_c_facedown.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

// Parked: cards of the lane's theme that need something it doesn't have.
// Cloudform: [needs:other] an enchantment that becomes an Aura as it enters, attached to what it manifests.
// Lightform: [needs:other] the same as Cloudform.
// Ugin's Mastery: [needs:keyword-trigger] an attack trigger on the attackers' total power; its spell trigger is for colorless creature spells.
// Primordial Mist: [needs:cost] exiling a face-down permanent you control face up as a cost, then playing that card.
// Bayek of Siwa: [needs:other] a static ability for historic permanents.

mod common;

use bolt_cards::set;
use bolt_core::game::{FaceDownSlot, MAX_SEATS};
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
/// turn 3, every player with ten of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 10)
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

/// Player `p`'s hand size.
fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn obj_target(x: ObjId) -> Vec<Target> {
    vec![Target::Object(x)]
}

/// Adds a card to the top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` that's legal, else yes, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// The special action (its triggers are left on the stack).
fn turn_up(g: &mut Game, id: ObjId) {
    act(g, Action::Activate(id, 0));
    assert!(!g.obj(id).face_down);
}

/// Turned up for its mana cost, with this X.
fn for_mana(id: ObjId, x: u8) -> Action {
    Action::ActivateX {
        id,
        n: 0,
        victim: None,
        x,
    }
}

/// Seat `p` (with priority) casts `name` face down and it resolves.
fn face_down(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::CastAlternative(c));
    settle(g);
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield, "{name}");
    c
}

/// Player 0 manifests `name` from hand with a new Scroll of Fate.
fn scroll(g: &mut Game, name: &str) -> ObjId {
    let s = put(g, 0, "Scroll of Fate");
    let c = hand(g, 0, name);
    act(g, Action::Activate(s, 0));
    run(g, choose(vec![Action::Pick(c)]));
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield, "{name}");
    c
}

/// Player 0 casts Murder on `id`.
fn murder(g: &mut Game, id: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, choose(vec![Action::Target(obj(id))]));
    assert_eq!(g.obj(id).zone, Zone::Graveyard);
}

/// The active player attacks (creature, player) and passes to the second main phase, answering with `f`.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let p = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &(a, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn face_downs(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.obj(x).face_down).collect()
}

#[test]
fn every_lane_facedown_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FACEDOWN_SCRIPTED {
        supported(name);
        assert!(
            set("CMD").unwrap().defs[cid(name)].mana_ext.w4c_facedown.card,
            "{name} doesn't turn the lane's hooks on"
        );
    }
}

// ---------------------------------------------------------------- the cards

#[test]
fn hooded_hydra_cast_for_x_and_dying() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hooded Hydra");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    assert_eq!(pt(&g, h), (2, 2));
    murder(&mut g, h);
    let snakes = tokens(&g, 0, "Snake");
    assert_eq!(snakes.len(), 2);
    assert_eq!(pt(&g, snakes[0]), (1, 1));
    assert_eq!(g.colors_of(snakes[0]), [false, false, false, false, true]);
}

#[test]
fn hooded_hydra_gets_five_counters_as_it_turns_up() {
    let mut g = game2();
    // From hand: for any X, or face down.
    let offered = hand(&mut g, 0, "Hooded Hydra");
    assert!(can(&g, Action::CastX(offered, 0)) && can(&g, Action::CastX(offered, 3)));
    assert!(can(&g, Action::CastAlternative(offered)));
    let h = face_down(&mut g, 0, "Hooded Hydra");
    assert_eq!((pt(&g, h), g.obj(h).counters), ((2, 2), 0));
    assert!(!can(&g, for_mana(h, 0)), "cast face down: only its morph cost");
    turn_up(&mut g, h);
    // Not a trigger: the counters are there and nothing is on the stack.
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!((g.obj(h).counters, pt(&g, h)), (5, (5, 5)));
    murder(&mut g, h);
    assert_eq!(tokens(&g, 0, "Snake").len(), 5);
}

#[test]
fn a_face_down_hydra_that_dies_leaves_no_snakes() {
    let mut g = game2();
    let h = face_down(&mut g, 0, "Hooded Hydra");
    murder(&mut g, h);
    assert!(tokens(&g, 0, "Snake").is_empty());
    assert_eq!(g.def_of(h).name, "Hooded Hydra", "revealed as it leaves");
}

#[test]
fn a_manifested_hydra_turns_up_for_either_cost() {
    for how in ["morph", "mana"] {
        let mut g = game2();
        let h = scroll(&mut g, "Hooded Hydra");
        assert!(can(&g, Action::Activate(h, 0)), "{{3}}{{G}}{{G}}");
        assert!(
            can(&g, for_mana(h, 0)) && can(&g, for_mana(h, 3)),
            "{{X}}{{G}}{{G}}"
        );
        let untapped = |g: &Game| {
            g.permanents(0)
                .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
                .count()
        };
        let before = untapped(&g);
        let paid = if how == "morph" {
            act(&mut g, Action::Activate(h, 0));
            5
        } else {
            act(&mut g, for_mana(h, 1));
            3
        };
        assert_eq!(before - untapped(&g), paid, "{how}");
        assert!(g.items.is_empty() && !g.obj(h).face_down);
        assert_eq!(g.obj(h).counters, 5, "{how}: not X as well");
    }
}

#[test]
fn a_manifested_hydra_needs_its_green_mana() {
    let mut g = game2();
    let h = scroll(&mut g, "Hooded Hydra");
    for f in named(&g, 0, "Forest").into_iter().skip(1) {
        g.objects[f.0 as usize].tapped = true;
    }
    assert!(!can(&g, for_mana(h, 0)) && !can(&g, Action::Activate(h, 0)));
}

#[test]
fn scroll_of_fate_manifests_the_card_you_pick() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scroll of Fate");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.decision, Some(Decision::W4cFacedownFromHand));
    // Every card in hand, and no way out of it.
    let hand = g.players[0].hand.clone();
    assert_eq!(
        g.legal_actions(),
        hand.iter().map(|&c| Action::Pick(c)).collect::<Vec<_>>()
    );
    act(&mut g, Action::Pick(bolt));
    settle(&mut g);
    assert_eq!(pt(&g, bolt), (2, 2));
    let d = g.def_of(bolt);
    assert!(d.name.is_empty() && d.types.creature && !d.types.instant);
    assert_eq!(cards(&g, 0), hand.len() - 1);
    // An instant can't be turned up.
    assert!(!can(&g, Action::Activate(bolt, 0)) && !can(&g, for_mana(bolt, 0)));
}

#[test]
fn scroll_of_fate_with_no_hand_does_nothing() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scroll of Fate");
    for c in g.players[0].hand.clone() {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    g.players[0].hand.clear();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(face_downs(&g, 0).is_empty());
}

#[test]
fn trail_of_mystery() {
    let mut g = game2();
    put(&mut g, 0, "Trail of Mystery");
    let before = cards(&g, 0);
    let c = hand(&mut g, 0, "Sagu Mauler");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Yes | Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(cards(&g, 0), before + 1, "a Plains");
    // You may.
    let c2 = hand(&mut g, 0, "Sagu Mauler");
    act(&mut g, Action::CastAlternative(c2));
    run(&mut g, no_or_first);
    assert_eq!(cards(&g, 0), before + 1);
    // A face-up creature doesn't count.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    while !g.items.is_empty() {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.decision);
        act(&mut g, Action::PassPriority);
    }
    // +2/+2 until end of turn.
    turn_up(&mut g, c);
    assert_eq!(g.items.len(), 1);
    settle(&mut g);
    assert_eq!((pt(&g, c), pt(&g, c2)), ((8, 8), (2, 2)));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, c), (6, 6));
    // Nor do an opponent's.
    let before = cards(&g, 0);
    let theirs = face_down(&mut g, 1, "Sagu Mauler");
    turn_up(&mut g, theirs);
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!(cards(&g, 0), before);
}

#[test]
fn trail_of_mystery_pumps_only_a_creature() {
    let mut g = game2();
    put(&mut g, 0, "Trail of Mystery");
    let c = face_down(&mut g, 0, "True Identity");
    turn_up(&mut g, c);
    assert_eq!(g.items.len(), 1, "True Identity's own trigger alone");
}

#[test]
fn orochi_soul_reaver_manifests_from_each_player_hit() {
    let mut g = multi(4);
    let mine = [
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
    ];
    put(&mut g, 0, "Orochi Soul-Reaver");
    let top: Vec<ObjId> = (0..4).map(|p| on_top(&mut g, p, "Lightning Bolt")).collect();
    let size: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack(&mut g, &[(mine[0], 2), (mine[1], 2), (mine[2], 3)], first);
    assert_eq!(life(&g), vec![40, 40, 36, 38]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2, "one for each player hit");
    let mut down = face_downs(&g, 0);
    down.sort_unstable();
    assert_eq!(down, vec![top[2], top[3]]);
    for q in [2, 3] {
        assert_eq!((g.obj(top[q]).controller, g.obj(top[q]).owner), (0, q));
        assert_eq!(g.players[q].library.len(), size[q] - 1);
    }
    for q in [0, 1] {
        assert_eq!(g.players[q].library.len(), size[q]);
    }
    assert!((1..4).all(|q| face_downs(&g, q).is_empty()));
}

#[test]
fn orochi_soul_reaver_ninjutsu() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "Orochi Soul-Reaver");
    let top = on_top(&mut g, 1, "Savannah Lions");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::ActivateWith(o, 0, bears));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 35]);
    assert_eq!(
        (face_downs(&g, 0), tokens(&g, 0, "Treasure").len()),
        (vec![top], 1)
    );
    // A manifested creature card, whoever owns it, turns up for its mana cost.
    turn_up(&mut g, top);
    assert_eq!(g.def_of(top).name, "Savannah Lions");
}

#[test]
fn ainok_survivalist() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let c = face_down(&mut g, 0, "Ainok Survivalist");
    turn_up(&mut g, c);
    assert_eq!((g.obj(c).counters, pt(&g, c)), (1, (3, 2)));
    let t = object_targets(&g);
    assert!(
        t.contains(&theirs) && t.contains(&anthem) && !t.contains(&mine),
        "{t:?}"
    );
    run(&mut g, pick(obj_target(theirs)));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(anthem).zone, Zone::Battlefield);
}

#[test]
fn megamorphs_counter_is_for_its_megamorph_cost_only() {
    // CR 702.37b: "if its megamorph cost was paid". Its mana cost and an effect don't give it one.
    let mut g = game2();
    let a = scroll(&mut g, "Ainok Survivalist");
    act(&mut g, for_mana(a, 0));
    settle(&mut g);
    assert_eq!((g.obj(a).face_down, g.obj(a).counters), (false, 0));
    let b = scroll(&mut g, "Ainok Survivalist");
    turn_up(&mut g, b);
    settle(&mut g);
    assert_eq!(g.obj(b).counters, 1);
    let c = face_down(&mut g, 0, "Ainok Survivalist");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(obj_target(c)));
    assert_eq!((g.obj(c).face_down, g.obj(c).counters), (false, 0));
    // Cast face up: none either.
    let d = hand(&mut g, 0, "Den Protector");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(d).counters, 0);
}

#[test]
fn deathmist_raptor_returns_face_up_face_down_or_not() {
    for (answer, there, down) in [
        (Action::Mode(0), true, false),
        (Action::Mode(1), true, true),
        (Action::No, false, false),
    ] {
        let mut g = game2();
        let r = graveyard(&mut g, 0, "Deathmist Raptor");
        let other = graveyard(&mut g, 1, "Deathmist Raptor");
        let c = face_down(&mut g, 0, "Sagu Mauler");
        assert_eq!(g.obj(r).zone, Zone::Graveyard);
        turn_up(&mut g, c);
        assert_eq!(g.items.len(), 1, "only its owner's Raptor");
        run(&mut g, |g: &Game| {
            assert_eq!(g.decision, Some(Decision::W4cFacedownReturn { card: r }));
            assert_eq!(
                g.legal_actions(),
                vec![Action::Mode(0), Action::Mode(1), Action::No]
            );
            answer
        });
        assert_eq!(g.obj(r).zone == Zone::Battlefield, there, "{answer:?}");
        assert_eq!(g.obj(r).face_down, down, "{answer:?}");
        assert_eq!(g.obj(other).zone, Zone::Graveyard);
        if there && !down {
            assert_eq!(pt(&g, r), (3, 3));
            assert!(g.keywords(r).has(Keywords::DEATHTOUCH));
        }
        if down {
            // Not manifested: {4}{G} is the only way, and it's a megamorph cost.
            assert_eq!(pt(&g, r), (2, 2));
            assert!(!g.keywords(r).has(Keywords::DEATHTOUCH));
            assert!(!can(&g, for_mana(r, 0)));
            // Everyone saw which card it is: the search keeps it.
            assert!(g.hidden_face_down(1).is_empty());
            for seed in 0..6 {
                let mut h = g.clone();
                h.determinize(1, seed);
                assert_eq!(h.obj(r).def, g.obj(r).def);
            }
            turn_up(&mut g, r);
            assert_eq!(pt(&g, r), (4, 4));
        }
    }
}

#[test]
fn deathmist_raptor_ignores_an_opponents_permanent_and_a_raptor_that_moved() {
    let mut g = game2();
    let r = graveyard(&mut g, 0, "Deathmist Raptor");
    let c = face_down(&mut g, 0, "Sagu Mauler");
    turn_up(&mut g, c);
    assert_eq!(g.items.len(), 1);
    // It left the graveyard and came back as a new object (CR 400.7).
    g.objects[r.0 as usize].zcc += 2;
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    let theirs = face_down(&mut g, 1, "Sagu Mauler");
    turn_up(&mut g, theirs);
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

#[test]
fn experiment_twelve() {
    let mut g = game2();
    let x = face_down(&mut g, 0, "Experiment Twelve");
    turn_up(&mut g, x);
    settle(&mut g);
    assert_eq!(pt(&g, x), (8, 8), "itself: four counters");
    let c = scroll(&mut g, "Savannah Lions"); // 2/1
    turn_up(&mut g, c);
    settle(&mut g);
    assert_eq!(pt(&g, c), (4, 3));
    // Its power as the ability resolves: Ainok Survivalist's 2 and its megamorph counter.
    let a = scroll(&mut g, "Ainok Survivalist");
    turn_up(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(a).counters, 4);
    assert_eq!(pt(&g, x), (8, 8));
}

/// Whether Murder, cast by seat 1 at `id` in player 0's turn, is asked for ward.
fn warded(g: &mut Game, id: ObjId) -> bool {
    let bait = hand(g, 0, "Mind Stone");
    let m = hand(g, 1, "Murder");
    act(g, Action::Cast(bait));
    act(g, Action::PassPriority);
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(id)));
    let mut ward = false;
    run(g, |g: &Game| {
        if matches!(g.decision, Some(Decision::PayWard { .. })) {
            ward = true;
            return Action::No;
        }
        first(g)
    });
    assert_eq!(g.obj(id).zone == Zone::Battlefield, ward);
    ward
}

#[test]
fn disguise_wards_a_card_cast_face_down_and_not_a_manifested_one() {
    for name in ["Experiment Twelve", "True Identity"] {
        let mut g = game2();
        let c = face_down(&mut g, 0, name);
        assert!(warded(&mut g, c), "{name}");
        let mut g = game2();
        let c = scroll(&mut g, name);
        assert!(!warded(&mut g, c), "{name}: a ward would say what it is");
    }
}

#[test]
fn thieving_amalgam_manifests_at_each_opponents_upkeep() {
    let mut g = multi(4);
    put(&mut g, 0, "Thieving Amalgam");
    let top: Vec<ObjId> = (0..4).map(|p| on_top(&mut g, p, "Savannah Lions")).collect();
    for (turn, q) in [(4, 1), (5, 2), (6, 3)] {
        turn_of(&mut g, turn, q);
        assert_eq!(face_downs(&g, 0), top[1..=q].to_vec(), "seat {q}'s turn");
        assert_eq!((g.obj(top[q]).owner, g.obj(top[q]).controller), (q, 0));
    }
    assert!((1..4).all(|q| face_downs(&g, q).is_empty()));
    turn_of(&mut g, 7, 0);
    assert_eq!(face_downs(&g, 0).len(), 3, "not at your own upkeep");
    // One dies: its owner, seat 2, loses 2 and you gain 2. It goes to its owner's graveyard, revealed.
    murder(&mut g, top[2]);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    assert!(g.players[2].graveyard.contains(&top[2]));
    assert_eq!(g.def_of(top[2]).name, "Savannah Lions");
    // A creature you own: nothing.
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears);
    // A creature another player controls: nothing.
    let theirs = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, theirs);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn thieving_amalgam_sees_creatures_that_die_with_it() {
    // CR 603.10a: whichever order they're moved in.
    for first_in in [true, false] {
        let mut g = multi(4);
        let mut a = None;
        if first_in {
            a = Some(put(&mut g, 0, "Thieving Amalgam"));
        }
        for q in [1, 2, 2] {
            let c = put(&mut g, q, "Grizzly Bears");
            g.objects[c.0 as usize].controller = 0;
        }
        put(&mut g, 0, "Grizzly Bears");
        let a = a.unwrap_or_else(|| put(&mut g, 0, "Thieving Amalgam"));
        let w = hand(&mut g, 0, "Day of Judgment");
        cast_with(&mut g, w, first);
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
        assert_eq!(life(&g), vec![46, 38, 36, 40], "first {first_in}");
        // A later death isn't part of that event.
        let c = put(&mut g, 2, "Grizzly Bears");
        g.objects[c.0 as usize].controller = 0;
        murder(&mut g, c);
        assert_eq!(life(&g), vec![46, 38, 36, 40]);
    }
}

#[test]
fn a_stolen_thieving_amalgam_counts_itself() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Thieving Amalgam");
    g.objects[a.0 as usize].controller = 0;
    murder(&mut g, a);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn whisperwood_elemental_manifests_at_your_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Whisperwood Elemental");
    let top = on_top(&mut g, 0, "Lightning Bolt");
    turn_of(&mut g, 4, 1);
    assert_eq!(face_downs(&g, 0), vec![top]);
    turn_of(&mut g, 5, 0);
    assert_eq!(face_downs(&g, 0).len(), 1, "not at an opponent's");
}

#[test]
fn whisperwood_elemental_grants_a_dies_trigger_until_end_of_turn() {
    let mut g = game2();
    let w = put(&mut g, 0, "Whisperwood Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let k = hand(&mut g, 0, "Krenko's Command");
    cast_with(&mut g, k, first);
    let down = scroll(&mut g, "Sagu Mauler");
    act(&mut g, Action::Activate(w, 0));
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "the cost");
    settle(&mut g);
    let late = put(&mut g, 0, "Savannah Lions");
    let wrath = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, wrath, first);
    for c in [bears, theirs, down, late] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    // The Bears and the first Lions: not the tokens, the face-down card, the opponent's, or one that came later.
    assert_eq!(face_downs(&g, 0).len(), 2);
    assert!(face_downs(&g, 1).is_empty());
    // Until end of turn.
    let mut g = game2();
    let w = put(&mut g, 0, "Whisperwood Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    turn_of(&mut g, 5, 0);
    murder(&mut g, bears);
    assert!(face_downs(&g, 0).is_empty());
}

#[test]
fn glitch_interpreter() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Glitch Interpreter");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let lions = on_top(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(
            matches!(g.decision, Some(Decision::ManifestDread { .. })),
            "{:?}",
            g.decision
        );
        assert_eq!(g.legal_actions(), vec![Action::Pick(lions), Action::Pick(bolt)]);
        Action::Pick(bolt)
    });
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert_eq!(face_downs(&g, 0), vec![bolt]);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    // With a face-down permanent it stays.
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(face_downs(&g, 0).len(), 1);
    // Two colorless creatures: one card. A white one: none.
    let myr = scroll(&mut g, "Lightning Bolt");
    let white = put(&mut g, 0, "Savannah Lions");
    turn_of(&mut g, 5, 0);
    let before = cards(&g, 0);
    attack(&mut g, &[(bolt, 1), (myr, 1), (white, 1)], first);
    assert_eq!(cards(&g, 0), before + 1);
    turn_of(&mut g, 7, 0);
    let before = cards(&g, 0);
    attack(&mut g, &[(white, 1)], first);
    assert_eq!(cards(&g, 0), before);
}

#[test]
fn glitch_interpreter_draws_for_each_player_hit() {
    let mut g = multi(4);
    put(&mut g, 0, "Glitch Interpreter");
    let down: Vec<ObjId> = (0..3).map(|_| scroll(&mut g, "Lightning Bolt")).collect();
    turn_of(&mut g, 7, 0);
    let before = cards(&g, 0);
    attack(&mut g, &[(down[0], 2), (down[1], 2), (down[2], 3)], first);
    assert_eq!(life(&g), vec![40, 40, 36, 38]);
    assert_eq!(cards(&g, 0), before + 2);
}

#[test]
fn growing_dread() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Growing Dread");
    let lions = on_top(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, d, choose(vec![Action::Pick(lions)]));
    assert_eq!(face_downs(&g, 0), vec![lions]);
    turn_up(&mut g, lions);
    settle(&mut g);
    assert_eq!(pt(&g, lions), (3, 2));
    // "A permanent": True Identity too, no creature.
    let c = face_down(&mut g, 0, "True Identity");
    turn_up(&mut g, c);
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
    // "You": not an opponent.
    turn_of(&mut g, 4, 1);
    let theirs = face_down(&mut g, 1, "Sagu Mauler");
    turn_up(&mut g, theirs);
    settle(&mut g);
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn kaust_turns_an_attacker_up_and_draws() {
    let mut g = game2();
    let kaust = put(&mut g, 0, "Kaust, Eyes of the Glade");
    let lions = scroll(&mut g, "Savannah Lions");
    let home = scroll(&mut g, "Sagu Mauler");
    let bears = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Activate(kaust, 0)), "nothing attacks");
    let before = cards(&g, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(lions));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    act(&mut g, Action::Activate(kaust, 0));
    assert_eq!(
        object_targets(&g),
        vec![lions],
        "not {home:?} (at home) or the Bears"
    );
    act(&mut g, Action::Target(obj(lions)));
    settle(&mut g);
    assert!(!g.obj(lions).face_down);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 36]);
    assert_eq!(cards(&g, 0), before + 1, "the Lions, not the Bears");
    // Not turned up this turn: nothing.
    turn_of(&mut g, 7, 0);
    let before = cards(&g, 0);
    attack(&mut g, &[(lions, 1)], first);
    assert_eq!(cards(&g, 0), before);
}

#[test]
fn an_instant_card_stays_face_down() {
    // CR 701.40g.
    let mut g = game2();
    let bolt = scroll(&mut g, "Lightning Bolt");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(obj_target(bolt)));
    assert!(g.obj(bolt).face_down);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "2 damage from the 2/2");
}

#[test]
fn showstopping_surprise_turns_it_up_first() {
    let mut g = game2();
    let h = face_down(&mut g, 0, "Hooded Hydra");
    let mine = put(&mut g, 0, "Fire Elemental"); // 5/4
    let theirs = put(&mut g, 1, "Fire Elemental");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    act(&mut g, Action::Cast(s));
    let t = object_targets(&g);
    assert!(
        t.contains(&h) && t.contains(&mine) && !t.contains(&theirs),
        "{t:?}"
    );
    run(&mut g, pick(obj_target(h)));
    assert_eq!(
        (g.obj(h).face_down, g.obj(h).damage, pt(&g, h)),
        (false, 0, (5, 5))
    );
    assert_eq!(
        (g.obj(mine).zone, g.obj(theirs).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    // A face-up creature just deals the damage.
    let mut g = game2();
    let e = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Fire Elemental");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(obj_target(e)));
    assert_eq!(
        (g.obj(e).zone, g.obj(theirs).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn showstopping_surprise_on_what_turns_up_as_a_vehicle_deals_nothing() {
    let mut g = game2();
    let copter = scroll(&mut g, "Smuggler's Copter"); // 3/3, not a creature
    let bears = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(obj_target(copter)));
    assert!(!g.obj(copter).face_down && !g.types_of(copter).creature);
    assert_eq!((g.obj(bears).zone, g.obj(bears).damage), (Zone::Battlefield, 0));
}

#[test]
fn kaust_turning_an_attacking_vehicle_up_takes_it_out_of_combat() {
    // CR 506.4: it stops being a creature.
    let mut g = game2();
    let kaust = put(&mut g, 0, "Kaust, Eyes of the Glade");
    let copter = scroll(&mut g, "Smuggler's Copter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    let before = cards(&g, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(copter));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    act(&mut g, Action::Activate(kaust, 0));
    run(&mut g, pick(obj_target(copter)));
    assert!(!g.obj(copter).face_down && !g.types_of(copter).creature);
    assert_eq!(g.combat.as_ref().unwrap().attackers, vec![bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 38], "the Bears alone");
    assert_eq!(cards(&g, 0), before, "no combat damage from what was turned up");
}

#[test]
fn a_blocker_turned_up_as_an_enchantment_leaves_combat_and_the_attacker_stays_blocked() {
    // CR 506.4, 509.1h.
    for n in [2, 4] {
        let mut g = multi(n);
        let identity = face_down(&mut g, 0, "True Identity");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let other = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
        for a in [bears, other] {
            act(
                &mut g,
                if n > 2 {
                    Action::AttackPlayer(a, 0)
                } else {
                    Action::Attack(a)
                },
            );
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
        act(
            &mut g,
            Action::Block {
                blocker: identity,
                attacker: bears,
            },
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let before = g.players[0].life;
        turn_up(&mut g, identity);
        assert!(g.types_of(identity).enchantment && !g.types_of(identity).creature);
        let combat = g.combat.as_ref().unwrap();
        assert!(!combat.is_blocking(identity) && combat.is_blocked(bears));
        assert_eq!(combat.blockers_of(bears).count(), 0);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[0].life, before - 2, "the other Bears alone");
        assert_eq!(
            (g.obj(identity).zone, g.obj(identity).damage),
            (Zone::Battlefield, 0)
        );
        assert_eq!((g.obj(bears).zone, g.obj(bears).damage), (Zone::Battlefield, 0));
    }
}

#[test]
fn an_attacker_turned_up_as_an_enchantment_leaves_combat() {
    let mut g = game2();
    let identity = face_down(&mut g, 0, "True Identity");
    turn_of(&mut g, 5, 0);
    let before = life(&g);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(identity));
    act(&mut g, Action::FinishAttacks);
    turn_up(&mut g, identity);
    assert!(g.combat.as_ref().unwrap().attackers.is_empty());
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), before);
    // One that's still a creature goes on attacking.
    let mut g = game2();
    let hydra = face_down(&mut g, 0, "Hooded Hydra");
    turn_of(&mut g, 5, 0);
    let before = g.players[1].life;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(hydra));
    act(&mut g, Action::FinishAttacks);
    turn_up(&mut g, hydra);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, before - 5);
}

#[test]
fn temur_war_shaman() {
    for fight in [true, false] {
        let mut g = game2();
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let s = hand(&mut g, 0, "Temur War Shaman");
        let lions = on_top(&mut g, 0, "Fire Elemental");
        cast_with(&mut g, s, first);
        assert_eq!(face_downs(&g, 0), vec![lions]);
        turn_up(&mut g, lions);
        assert_eq!(object_targets(&g), vec![theirs]);
        run(
            &mut g,
            |g: &Game| {
                if fight {
                    yes_or_first(g)
                } else {
                    no_or_first(g)
                }
            },
        );
        assert_eq!(g.obj(theirs).zone == Zone::Graveyard, fight);
        assert_eq!(g.obj(lions).damage, if fight { 2 } else { 0 });
    }
}

#[test]
fn den_protector() {
    let mut g = game2();
    let mine = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let c = face_down(&mut g, 0, "Den Protector");
    turn_up(&mut g, c);
    let t = object_targets(&g);
    assert!(t.contains(&mine) && !t.contains(&theirs), "{t:?}");
    run(&mut g, pick(obj_target(mine)));
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    // 3/2 now: a 2/2 can't block it, a 5/4 can.
    assert_eq!(pt(&g, c), (3, 2));
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Fire Elemental");
    turn_of(&mut g, 5, 0);
    assert_eq!(blockers(&mut g, c), vec![big]);
    assert_ne!(small, big);
}

/// Player 0 attacks with `a`: which of seat 1's creatures may block it.
fn blockers(g: &mut Game, a: ObjId) -> Vec<ObjId> {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.pending == Pending::DeclareBlockers(1));
    g.legal_actions()
        .into_iter()
        .filter_map(|b| match b {
            Action::Block { blocker, attacker } if attacker == a => Some(blocker),
            _ => None,
        })
        .collect()
}

#[test]
fn hidden_dragonslayer() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Fire Elemental");
    let big = put(&mut g, 1, "Fire Elemental");
    let small = put(&mut g, 1, "Grizzly Bears");
    let c = face_down(&mut g, 0, "Hidden Dragonslayer");
    assert!(!g.keywords(c).has(Keywords::LIFELINK));
    turn_up(&mut g, c);
    let t = object_targets(&g);
    assert!(!t.contains(&mine) && !t.contains(&small), "{t:?}");
    run(&mut g, pick(obj_target(big)));
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    assert_eq!(pt(&g, c), (3, 2));
    assert!(g.keywords(c).has(Keywords::LIFELINK));
}

#[test]
fn silumgar_assassin() {
    let mut g = game2();
    let big = put(&mut g, 1, "Fire Elemental");
    let small = put(&mut g, 1, "Savannah Lions");
    let small2 = put(&mut g, 1, "Grizzly Bears");
    let c = face_down(&mut g, 0, "Silumgar Assassin");
    turn_up(&mut g, c);
    let t = object_targets(&g);
    assert!(!t.contains(&big) && t.contains(&small2), "{t:?}");
    run(&mut g, pick(obj_target(small)));
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    // 3/2: the 5/4 can't block it, the 2/2 can.
    turn_of(&mut g, 5, 0);
    assert_eq!(blockers(&mut g, c), vec![small2]);
}

#[test]
fn a_face_down_assassin_can_be_blocked_by_anything() {
    let mut g = game2();
    let big = put(&mut g, 1, "Fire Elemental");
    let c = face_down(&mut g, 0, "Silumgar Assassin");
    turn_of(&mut g, 5, 0);
    assert_eq!(blockers(&mut g, c), vec![big]);
}

#[test]
fn stratus_dancer_counters_a_spell_it_was_turned_up_for() {
    let mut g = game2();
    let c = face_down(&mut g, 0, "Stratus Dancer");
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(c)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![bolt]);
    run(&mut g, first);
    assert_eq!(
        (g.obj(bolt).zone, g.obj(c).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!((pt(&g, c), g.obj(c).damage), ((3, 2), 0));
    // A creature spell isn't a target.
    let mut g = game2();
    let c = face_down(&mut g, 0, "Stratus Dancer");
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn salt_road_ambushers() {
    let mut g = game2();
    let s = face_down(&mut g, 0, "Salt Road Ambushers");
    turn_up(&mut g, s);
    settle(&mut g);
    assert_eq!(pt(&g, s), (4, 4), "its megamorph counter alone");
    let c = scroll(&mut g, "Savannah Lions");
    turn_up(&mut g, c);
    settle(&mut g);
    assert_eq!((pt(&g, c), pt(&g, s)), ((4, 3), (4, 4)));
}

#[test]
fn secret_plans() {
    let mut g = game2();
    put(&mut g, 0, "Secret Plans");
    let c = scroll(&mut g, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((pt(&g, c), pt(&g, bears)), ((2, 3), (2, 2)));
    let before = cards(&g, 0);
    turn_up(&mut g, c);
    settle(&mut g);
    assert_eq!(pt(&g, c), (2, 1));
    assert_eq!(cards(&g, 0), before + 1);
    turn_of(&mut g, 4, 1);
    let theirs = face_down(&mut g, 1, "Sagu Mauler");
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn mastery_of_the_unseen() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mastery of the Unseen");
    put(&mut g, 1, "Grizzly Bears");
    let lions = on_top(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(face_downs(&g, 0), vec![lions]);
    put(&mut g, 0, "Grizzly Bears");
    turn_up(&mut g, lions);
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn they_came_from_the_pipes() {
    let mut g = game2();
    let c = hand(&mut g, 0, "They Came from the Pipes");
    let before = cards(&g, 0) - 1;
    let (lib, grave) = (g.players[0].library.len(), g.players[0].graveyard.len());
    cast_with(&mut g, c, first);
    assert_eq!(face_downs(&g, 0).len(), 2);
    assert_eq!(cards(&g, 0), before + 2);
    assert_eq!(g.players[0].graveyard.len(), grave + 2);
    assert_eq!(g.players[0].library.len(), lib - 6);
}

#[test]
fn manifest_dread_with_a_short_library() {
    for n in [0, 1] {
        let mut g = game2();
        for c in g.players[0].library.split_off(n) {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        let c = hand(&mut g, 0, "Growing Dread");
        cast_with(&mut g, c, first);
        assert_eq!(face_downs(&g, 0).len(), n);
    }
}

#[test]
fn true_identity_triggers_once_each_turn() {
    let mut g = game2();
    let t = face_down(&mut g, 0, "True Identity");
    let (a, b) = (scroll(&mut g, "Savannah Lions"), scroll(&mut g, "Savannah Lions"));
    let c = scroll(&mut g, "Savannah Lions");
    let before = cards(&g, 0);
    turn_up(&mut g, t);
    assert_eq!(g.items.len(), 1);
    // The second one doesn't even trigger, with the first still on the stack.
    act(&mut g, Action::Activate(a, 0));
    assert_eq!(g.items.len(), 1);
    settle(&mut g);
    turn_up(&mut g, b);
    settle(&mut g);
    assert_eq!(cards(&g, 0), before + 1);
    turn_of(&mut g, 5, 0);
    let before = cards(&g, 0);
    turn_up(&mut g, c);
    settle(&mut g);
    assert_eq!(cards(&g, 0), before + 1);
}

// ---------------------------------------------------------------- with the cards that were there

#[test]
fn zimone_turning_a_hydra_up_counts() {
    // Its "turn a permanent you control face up" is an effect, and the lane's cards see it.
    let mut g = game2();
    put(&mut g, 0, "Zimone, Mystery Unraveler");
    put(&mut g, 0, "Secret Plans");
    let h = face_down(&mut g, 0, "Hooded Hydra");
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    on_top(&mut g, 0, "Forest");
    let lore = hand(&mut g, 0, "Nature's Lore");
    let before = cards(&g, 0) - 1;
    cast_with(&mut g, lore, |g: &Game| {
        let l = g.legal_actions();
        if g.decision == Some(Decision::TurnFaceUp) {
            Action::Pick(h)
        } else {
            *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
        }
    });
    assert_eq!((g.obj(h).face_down, g.obj(h).counters), (false, 5));
    assert_eq!(cards(&g, 0), before + 1, "Secret Plans");
}

/// Plays the face-down cards that were live before this lane and writes down every offer and result.
/// `bystander` sits in exile throughout. Also whether the hooks were on before anything was manifested.
fn live_cards(bystander: &str) -> (bool, Vec<String>) {
    let mut g = game2();
    g.add_card(1, cid(bystander), Zone::Exile);
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let board: Vec<_> = g
            .permanents(0)
            .filter(|&x| !g.types_of(x).land)
            .map(|x| {
                (
                    x,
                    g.def_of(x).name.clone(),
                    pt(g, x),
                    g.obj(x).face_down,
                    g.obj(x).counters,
                )
            })
            .collect();
        log.push(format!(
            "{:?} {:?} {:?} {board:?} {:?} {:?} {:?}",
            g.pending,
            g.decision,
            g.legal_actions(),
            life(g),
            g.hidden_face_down(1),
            g.items
        ));
    };
    for name in [
        "Rattleclaw Mystic",
        "Sagu Mauler",
        "Grim Haruspex",
        "Nervous Gardener",
    ] {
        let c = face_down(&mut g, 0, name);
        note(&g);
        act(&mut g, Action::Activate(c, 0));
        note(&g);
        settle(&mut g);
        note(&g);
        let next = g.turn + 2;
        turn_of(&mut g, next, 0);
    }
    let on = g.w4cfd.on;
    // Zimone's manifests: any card to the others, so no ward, and a creature card has its mana cost.
    put(&mut g, 0, "Zimone, Mystery Unraveler");
    for name in ["Hunted Bonebrute", "Savannah Lions", "Walking Ballista"] {
        let c = on_top(&mut g, 0, name);
        let land = hand(&mut g, 0, "Plains");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, choose(vec![Action::Pick(c)]));
        note(&g);
        assert!(g.hidden_face_down(1).contains(&(c, FaceDownSlot::Any)), "{name}");
        let offered: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateX { id: x, .. } if x == c))
            .collect();
        match name {
            "Hunted Bonebrute" => {
                // Its disguise cost or its mana cost (CR 701.40c), and no ward.
                assert_eq!(offered, vec![Action::Activate(c, 0), for_mana(c, 0)]);
                assert!(!warded(&mut g, c));
                note(&g);
            }
            "Savannah Lions" => assert_eq!(offered, vec![Action::Activate(c, 0)]),
            _ => {
                assert!(offered.len() > 3, "{offered:?}");
                for (x, a) in offered.iter().enumerate() {
                    assert_eq!(*a, for_mana(c, x as u8));
                }
            }
        }
        let next = g.turn + 2;
        turn_of(&mut g, next, 0);
    }
    (on, log)
}

#[test]
fn live_face_down_cards_are_the_same_beside_a_card_of_this_lane() {
    let (off, before) = live_cards("Sol Ring");
    let (on, after) = live_cards("Scroll of Fate");
    assert!(
        !off && on,
        "the hooks run only with a card of this lane or a manifest"
    );
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a, b);
    }
}

// ---------------------------------------------------------------- hidden information

/// What `viewer` can see of the game: every public object as the rules show it, the stack, the
/// question asked if it's theirs, and what `hidden_face_down` tells the search about it.
fn view(g: &Game, viewer: usize) -> String {
    // (Lands in brief: there are many, and nothing hidden is one while it's face down.)
    let mut out = format!("{:?} {:?} {:?} {:?}", g.turn, g.step, g.pending, life(g));
    for p in 0..g.n_players() {
        out += &format!(
            "\n{p}: {} {}",
            g.players[p].hand.len(),
            g.players[p].library.len()
        );
        for &c in &g.players[p].graveyard {
            out += &format!(" {c:?}={}", g.def_of(c).name);
        }
        for id in g.permanents(p) {
            let (d, o) = (g.def_of(id), g.obj(id));
            if d.types.land {
                out += &format!(" {id:?}={}{}", d.name, if o.tapped { " tapped" } else { "" });
                continue;
            }
            out += &format!(
                "\n {id:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {} {} {} {:?} {:?}",
                d.name,
                g.types_of(id),
                d.subtypes,
                g.colors_of(id),
                pt(g, id),
                g.keywords(id),
                o.owner,
                o.tapped,
                o.counters,
                o.damage,
                d.cost,
                d.triggers.len() + d.activated.len() + d.statics.len()
            );
        }
    }
    for i in &g.items {
        out += &format!(
            "\n{:?} {:?} {:?} {:?} {}",
            g.def_of(i.source).name,
            i.kind,
            i.targets,
            i.extra,
            i.amount
        );
    }
    if matches!(g.pending, Pending::Priority(p) | Pending::Decide(p) | Pending::ChooseTarget(p)
        | Pending::DeclareAttackers(p) | Pending::DeclareBlockers(p) if p == viewer)
    {
        out += &format!("\n{:?} {:?}", g.decision, g.legal_actions());
    }
    out + &format!("\n{:?}", g.hidden_face_down(viewer))
}

/// How a card gets manifested: the card, still hidden in a library or hand, and the seat whose it is.
#[derive(Clone, Copy, Debug)]
enum How {
    Amalgam,
    Orochi,
    Scroll,
    Glitch,
    Whisperwood,
    Temur,
    Mastery,
    Zimone,
}

const HOWS: [How; 8] = [
    How::Amalgam,
    How::Orochi,
    How::Scroll,
    How::Glitch,
    How::Whisperwood,
    How::Temur,
    How::Mastery,
    How::Zimone,
];

/// Player 0 manifests `name` that way (in a four-player game), then the game goes on through each other
/// player's turn, a removal spell and a block. With `watch`, every view of seats 1 to 3 after every
/// action, with the events, up to the card leaving; then the game just before that, and the card.
fn hidden_game(how: How, name: &str, watch: bool) -> (Vec<String>, Game, ObjId) {
    let mut g = game_with(4, 2); // few lands: every step looks at the whole board
    g.multi_combat = true;
    let mut log = Vec::new();
    put(&mut g, 0, "Trail of Mystery");
    let owner = if matches!(how, How::Amalgam | How::Orochi) {
        2
    } else {
        0
    };
    let c = if matches!(how, How::Scroll) {
        hand(&mut g, 0, name)
    } else {
        on_top(&mut g, owner, name)
    };
    let mut step = |g: &mut Game, a: Action| {
        let events = act(g, a);
        for v in if watch { 1..4 } else { 0..0 } {
            log.push(format!("{a:?} {events:?}\n{}", view(g, v)));
        }
    };
    let mut play_on = |g: &mut Game, done: &dyn Fn(&Game) -> bool| {
        let mut guard = 0;
        while !done(g) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => {
                    let l = g.legal_actions();
                    let wanted = [Action::Pick(c), Action::No];
                    wanted.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
                }
            };
            step(g, a);
        }
    };
    let there = |g: &Game| g.obj(c).zone == Zone::Battlefield && g.items.is_empty() && g.triggered.is_empty();
    match how {
        How::Amalgam => {
            put(&mut g, 0, "Thieving Amalgam");
        }
        How::Whisperwood => {
            put(&mut g, 0, "Whisperwood Elemental");
        }
        How::Orochi => {
            put(&mut g, 0, "Orochi Soul-Reaver");
            let bears = put(&mut g, 0, "Grizzly Bears");
            play_on(&mut g, &|g: &Game| g.pending == Pending::DeclareAttackers(0));
            act(&mut g, Action::AttackPlayer(bears, 2));
            act(&mut g, Action::FinishAttacks);
        }
        How::Scroll => {
            let s = put(&mut g, 0, "Scroll of Fate");
            act(&mut g, Action::Activate(s, 0));
        }
        How::Glitch => {
            let s = hand(&mut g, 0, "Glitch Interpreter");
            act(&mut g, Action::Cast(s));
        }
        How::Temur => {
            let s = hand(&mut g, 0, "Temur War Shaman");
            act(&mut g, Action::Cast(s));
        }
        How::Mastery => {
            let s = put(&mut g, 0, "Mastery of the Unseen");
            act(&mut g, Action::Activate(s, 0));
        }
        How::Zimone => {
            put(&mut g, 0, "Zimone, Mystery Unraveler");
            let land = hand(&mut g, 0, "Plains");
            act(&mut g, Action::PlayLand(land));
        }
    }
    play_on(&mut g, &there);
    assert!(g.obj(c).face_down, "{how:?} {name}");
    // On to seat 1's (or, for the Amalgam, seat 3's) turn: it may block, and it's a target.
    let (turn, q) = if g.turn < 4 { (4, 1) } else { (6, 3) };
    let bears = put(&mut g, q, "Grizzly Bears");
    play_on(&mut g, &|g: &Game| {
        g.turn == turn && g.pending == Pending::DeclareAttackers(q)
    });
    act(&mut g, Action::AttackPlayer(bears, 0));
    act(&mut g, Action::FinishAttacks);
    play_on(&mut g, &|g: &Game| g.pending == Pending::DeclareBlockers(0));
    assert!(can(
        &g,
        Action::Block {
            blocker: c,
            attacker: bears
        }
    ));
    play_on(&mut g, &|g: &Game| {
        g.turn == turn && g.step == Step::Main2 && g.pending == Pending::Priority(q)
    });
    let m = hand(&mut g, q, "Murder");
    act(&mut g, Action::Cast(m));
    assert!(object_targets(&g).contains(&c));
    act(&mut g, Action::Target(obj(c)));
    play_on(&mut g, &|g: &Game| g.pending == Pending::Priority(0));
    (log, g, c)
}

/// Something of each kind: lands, a one-shot, morph, megamorph, disguise, {X} and an anthem.
const SECRETS: [&str; 8] = [
    "Plains",
    "Lightning Bolt",
    "Sagu Mauler",
    "Den Protector",
    "Experiment Twelve",
    "Hooded Hydra",
    "Glorious Anthem",
    "Deathmist Raptor",
];

#[test]
fn no_other_seat_sees_what_was_manifested() {
    for how in HOWS {
        let (base, ..) = hidden_game(how, SECRETS[0], true);
        assert!(base.len() > 30, "{how:?}: the views were compared");
        // Every card from another player's library and from hand; a morph and a disguise card, the ones
        // with something to give away, every other way.
        let names: &[&str] = match how {
            How::Amalgam | How::Scroll => &SECRETS[1..],
            _ => &["Den Protector", "Experiment Twelve"],
        };
        for name in names {
            let (log, mut g, c) = hidden_game(how, name, true);
            assert_eq!(log.len(), base.len(), "{how:?} {name}");
            for (a, b) in log.iter().zip(&base) {
                assert_eq!(a, b, "{how:?}: {name} shows");
            }
            // It dies: everyone sees the card now, in its owner's graveyard.
            settle(&mut g);
            let owner = g.obj(c).owner;
            assert!(!g.obj(c).face_down && g.players[owner].graveyard.contains(&c));
            assert_eq!(&g.def_of(c).name, name);
        }
    }
}

#[test]
fn a_determinized_world_forgets_what_was_manifested() {
    // As tests/rollout.rs, for this lane's manifests: the card's owner (seat 2 for the Amalgam and
    // Orochi) and the others get any card in its place, and its controller keeps it.
    for how in HOWS {
        // A card with morph is the one that must not stay "some morph card".
        let names: &[&str] = match how {
            How::Amalgam => &["Den Protector", "Experiment Twelve", "Lightning Bolt"],
            _ => &["Den Protector"],
        };
        for name in names {
            let (_, g, c) = hidden_game(how, name, false);
            let real = g.obj(c).def;
            for viewer in 0..4 {
                let slot = g.hidden_face_down(viewer).into_iter().find(|s| s.0 == c);
                let mut other = 0;
                for seed in 0..6 {
                    let mut h = g.clone();
                    h.determinize(viewer, seed);
                    assert!(h.obj(c).face_down);
                    other += usize::from(h.obj(c).def != real);
                }
                if viewer == 0 {
                    assert_eq!(
                        (slot, other),
                        (None, 0),
                        "{how:?} {name}: its controller may look"
                    );
                } else {
                    assert_eq!(slot, Some((c, FaceDownSlot::Any)), "{how:?} {name} {viewer}");
                    assert!(
                        other > 3,
                        "{how:?} {name}: seat {viewer} keeps it ({other}/6 differ)"
                    );
                }
            }
        }
    }
}

#[test]
fn a_card_cast_face_down_is_some_morph_or_some_disguise_card() {
    // Not manifested, so everyone knows it has a morph cost or, by its ward, a disguise cost.
    let mut g = multi(4);
    for (name, slot) in [
        ("Den Protector", FaceDownSlot::Morph),
        ("Experiment Twelve", FaceDownSlot::Disguise),
        ("Hooded Hydra", FaceDownSlot::Morph),
        ("Hunted Bonebrute", FaceDownSlot::Disguise),
    ] {
        let d = &set("CMD").unwrap().defs[cid(name)];
        for other in [FaceDownSlot::Morph, FaceDownSlot::Disguise] {
            assert_eq!(other.admits(d), other == slot, "{name}");
        }
        let c = face_down(&mut g, 0, name);
        for viewer in 1..4 {
            assert!(g.hidden_face_down(viewer).contains(&(c, slot)), "{name}");
        }
        assert!(g.hidden_face_down(0).is_empty());
    }
}

#[test]
fn a_manifest_bounced_and_recast_is_not_manifested() {
    // Leaving the battlefield ends it (CR 400.7): cast face down later, its disguise wards it.
    let mut g = game2();
    let c = scroll(&mut g, "Experiment Twelve");
    assert_eq!(g.hidden_face_down(1), vec![(c, FaceDownSlot::Any)]);
    let u = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, u, pick(obj_target(c)));
    assert_eq!((g.obj(c).zone, g.obj(c).face_down), (Zone::Hand, false));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.hidden_face_down(1), vec![(c, FaceDownSlot::Disguise)]);
    assert!(!can(&g, for_mana(c, 0)));
    assert!(warded(&mut g, c));
}

// ---------------------------------------------------------------- costs, copies, leaving the game

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn a_face_down_cast_costs_three_mana_and_no_life() {
    for n in [2, 4] {
        for name in [
            "Sagu Mauler",
            "Hooded Hydra",
            "Den Protector",
            "Experiment Twelve",
            "Hunted Bonebrute",
            "True Identity",
        ] {
            let mut g = multi(n);
            let before = untapped_lands(&g, 0);
            face_down(&mut g, 0, name);
            assert_eq!(life(&g), vec![40; n], "{name}");
            assert_eq!(before - untapped_lands(&g, 0), 3, "{name}");
        }
    }
}

#[test]
fn a_face_down_permanent_that_lost_its_abilities_has_no_morph_cost() {
    // CR 702.37e: it wouldn't have one face up.
    let mut g = game2();
    let mauler = face_down(&mut g, 0, "Sagu Mauler");
    assert!(can(&g, Action::Activate(mauler, 0)));
    let k = hand(&mut g, 0, "Kenrith's Transformation");
    cast_with(&mut g, k, pick(obj_target(mauler)));
    assert!(!can(&g, Action::Activate(mauler, 0)) && !can(&g, for_mana(mauler, 0)));
    // Manifested, a creature card still has its mana cost (CR 701.40b), and no megamorph counter.
    let den = scroll(&mut g, "Den Protector");
    assert!(can(&g, Action::Activate(den, 0)) && can(&g, for_mana(den, 0)));
    let k = hand(&mut g, 0, "Kenrith's Transformation");
    cast_with(&mut g, k, pick(obj_target(den)));
    assert!(!can(&g, for_mana(den, 0)), "it's the only cost now");
    let before = untapped_lands(&g, 0);
    turn_up(&mut g, den);
    assert_eq!(before - untapped_lands(&g, 0), 2, "{{1}}{{G}}, not {{3}}{{G}}");
    assert_eq!((g.obj(den).counters, pt(&g, den)), (0, (3, 3)));
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

#[test]
fn a_cloaked_disguise_card_has_cloaks_ward_once() {
    let mut g = game2();
    let note = put(&mut g, 0, "Ransom Note");
    let c = on_top(&mut g, 0, "Experiment Twelve");
    act(&mut g, Action::Activate(note, 0));
    settle(&mut g);
    assert_eq!(face_downs(&g, 0), vec![c]);
    assert!(g.hidden_face_down(1).contains(&(c, FaceDownSlot::Any)));
    assert!(can(&g, Action::Activate(c, 0)) && can(&g, for_mana(c, 0)));
    let bait = hand(&mut g, 0, "Mind Stone");
    let m = hand(&mut g, 1, "Murder");
    act(&mut g, Action::Cast(bait));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(c)));
    let mut asked = 0;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::PayWard { .. })) {
            asked += 1;
            return Action::Yes;
        }
        first(g)
    });
    assert_eq!((asked, g.obj(c).zone), (1, Zone::Graveyard));
}

/// `x` is a 2/2 with no name, text or color, face up, and its number isn't that of the card `hidden`.
fn blank(g: &Game, x: ObjId, hidden: &str, size: (i32, i32)) {
    let d = g.def_of(x);
    assert_eq!((d.name.as_str(), pt(g, x)), ("", size), "{hidden}");
    assert_eq!(d.triggers.len() + d.activated.len() + d.statics.len(), 0);
    assert_eq!(g.colors_of(x), [false; 5]);
    assert!(g.types_of(x).creature && !g.obj(x).face_down);
    assert_ne!(g.obj(x).def, cid(hidden), "the copy says what the card is");
    assert!(!can(g, Action::Activate(x, 0)));
}

fn made(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.is_token(x)).collect()
}

#[test]
fn a_token_copy_of_a_face_down_creature_is_a_blank_two_two() {
    // CR 707.2, 708.2.
    for (spell, how) in [("Cackling Counterpart", 1), ("Clone Legion", 2)] {
        for name in ["Fire Elemental", "Den Protector", "Experiment Twelve"] {
            let mut g = game2();
            let c = scroll(&mut g, name);
            let s = hand(&mut g, 0, spell);
            let target = if how == 1 {
                Target::Object(c)
            } else {
                Target::Player(0)
            };
            cast_with(&mut g, s, pick(vec![target]));
            let t = made(&g, 0);
            assert_eq!(t.len(), 1, "{spell} {name}");
            blank(&g, t[0], name, (2, 2));
            assert!(g.obj(c).face_down);
            g.check_invariants().unwrap();
        }
    }
}

#[test]
fn saw_in_half_on_a_face_down_creature() {
    let mut g = game2();
    let c = scroll(&mut g, "Fire Elemental");
    let s = hand(&mut g, 0, "Saw in Half");
    cast_with(&mut g, s, pick(obj_target(c)));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let t = made(&g, 0);
    assert_eq!(t.len(), 2);
    for x in t {
        blank(&g, x, "Fire Elemental", (1, 1));
    }
}

#[test]
fn a_clone_entering_as_a_face_down_creature_is_blank_until_it_leaves() {
    for name in ["Fire Elemental", "Den Protector"] {
        let mut g = game2();
        let c = scroll(&mut g, name);
        let image = hand(&mut g, 0, "Phantasmal Image");
        cast_with(&mut g, image, choose(vec![Action::Pick(c)]));
        blank(&g, image, name, (2, 2));
        assert!(g.has_subtype(image, "Illusion"), "its own exception");
        assert_eq!(g.obj(image).def, cid("Phantasmal Image"));
        murder(&mut g, image);
        assert_eq!(g.def_of(image).name, "Phantasmal Image");
        assert!(g.obj(c).face_down);
        g.check_invariants().unwrap();
    }
}

#[test]
fn becoming_a_copy_of_a_face_down_creature() {
    // Until end of turn, and it's itself again after.
    let mut g = game2();
    let c = scroll(&mut g, "Fire Elemental");
    let mirror = put(&mut g, 0, "Mirage Mirror");
    act(&mut g, Action::Activate(mirror, 0));
    run(&mut g, pick(obj_target(c)));
    blank(&g, mirror, "Fire Elemental", (2, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(mirror).name, "Mirage Mirror");
    assert!(!g.types_of(mirror).creature);
    g.check_invariants().unwrap();
    // For good, and a copy of that copy is one too.
    let mut g = game2();
    let c = scroll(&mut g, "Fire Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let form = hand(&mut g, 0, "Mirrorform");
    cast_with(&mut g, form, pick(obj_target(c)));
    blank(&g, bears, "Fire Elemental", (2, 2));
    turn_of(&mut g, 5, 0);
    blank(&g, bears, "Fire Elemental", (2, 2));
    let s = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, s, pick(obj_target(bears)));
    let t = made(&g, 0);
    assert_eq!(t.len(), 1);
    blank(&g, t[0], "Fire Elemental", (2, 2));
    // The original turned face up changes no copy (CR 707.2b).
    turn_up(&mut g, c);
    settle(&mut g);
    blank(&g, bears, "Fire Elemental", (2, 2));
    g.check_invariants().unwrap();
}

#[test]
fn a_player_leaving_with_others_cards() {
    // CR 800.4a: what entered under their control is exiled; what they only took goes back.
    let mut g = multi(4);
    put(&mut g, 0, "Thieving Amalgam");
    let own = scroll(&mut g, "Savannah Lions");
    let dead = graveyard(&mut g, 2, "Fire Elemental");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, r, pick(obj_target(dead)));
    let taken = put(&mut g, 3, "Grizzly Bears");
    g.objects[taken.0 as usize].controller = 0;
    let secret = on_top(&mut g, 1, "Den Protector");
    advance(&mut g, |g| {
        g.obj(secret).zone == Zone::Battlefield && g.items.is_empty()
    });
    assert_eq!((g.obj(secret).controller, g.obj(secret).owner), (0, 1));
    assert!(g.obj(secret).face_down);
    assert_eq!((g.obj(dead).controller, g.obj(dead).zone), (0, Zone::Battlefield));
    g.concede(0);
    for (c, owner) in [(secret, 1), (dead, 2)] {
        assert_eq!((g.obj(c).zone, g.obj(c).owner), (Zone::Exile, owner));
        assert!(g.exile.contains(&c) && !g.obj(c).face_down, "revealed");
    }
    assert_eq!(
        (g.obj(taken).zone, g.obj(taken).controller),
        (Zone::Battlefield, 3)
    );
    assert_eq!(g.obj(own).zone, Zone::Left);
    g.check_invariants().unwrap();
}

#[test]
fn a_stolen_manifest_goes_back_to_who_manifested_it_while_they_play() {
    for first_out in [2, 0] {
        let mut g = multi(4);
        put(&mut g, 0, "Thieving Amalgam");
        let secret = on_top(&mut g, 1, "Den Protector");
        advance(&mut g, |g| {
            g.obj(secret).zone == Zone::Battlefield && g.items.is_empty()
        });
        g.objects[secret.0 as usize].controller = 2; // seat 2 took it
        g.concede(first_out);
        let o = g.obj(secret);
        if first_out == 2 {
            assert_eq!((o.zone, o.controller, o.face_down), (Zone::Battlefield, 0, true));
        } else {
            assert_eq!((o.zone, o.controller, o.face_down), (Zone::Battlefield, 2, true));
            g.concede(2);
            assert_eq!(g.obj(secret).zone, Zone::Exile, "nobody has it");
        }
        g.check_invariants().unwrap();
    }
}
