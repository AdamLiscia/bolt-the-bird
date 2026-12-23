//! Push 4 core, lane enters. Scripts in src/scripts/w4_c_enters.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Player `p`'s hand size.
fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn obj_target(x: ObjId) -> Vec<Target> {
    vec![Target::Object(x)]
}

/// Casts Reanimate from player 0's hand on `card` in a graveyard; other choices take the first answer.
fn reanimate(g: &mut Game, card: ObjId) {
    let r = hand(g, 0, "Reanimate");
    cast_with(g, r, pick(obj_target(card)));
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
}

/// Seat `q` casts `name` on its own turn `turn` and everything resolves.
fn cast_on_turn(g: &mut Game, turn: u32, q: usize, name: &str) -> ObjId {
    turn_of(g, turn, q);
    let c = hand(g, q, name);
    cast_with(g, c, first);
    c
}

#[test]
fn mentor_of_the_meek() {
    let mut g = game2();
    put(&mut g, 0, "Mentor of the Meek");
    for (name, answer, drawn) in [
        ("Savannah Lions", Action::Yes, 1),
        ("Savannah Lions", Action::No, 0),
        ("Fire Elemental", Action::Yes, 0),
    ] {
        let c = hand(&mut g, 0, name);
        let before = cards(&g, 0) - 1;
        let answer = |g: &Game| {
            if g.legal_actions().contains(&answer) {
                answer
            } else {
                g.legal_actions()[0]
            }
        };
        cast_with(&mut g, c, answer);
        assert_eq!(cards(&g, 0), before + drawn, "{name} {drawn}");
    }
    // Tokens too, one trigger each.
    let c = hand(&mut g, 0, "Krenko's Command");
    let before = cards(&g, 0) - 1;
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(cards(&g, 0), before + 2);
}

#[test]
fn mentor_sees_a_creature_that_dies_at_once() {
    let mut g = game2();
    put(&mut g, 0, "Mentor of the Meek");
    put(&mut g, 0, "Glorious Anthem"); // keeps Mentor alive
    put(&mut g, 1, "Elesh Norn, Grand Cenobite");
    let c = hand(&mut g, 0, "Llanowar Elves");
    let before = cards(&g, 0) - 1;
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "0/0 with both");
    assert_eq!(cards(&g, 0), before + 1);
}

#[test]
fn mentor_reads_power_after_riot() {
    // Riot's counter is part of how it enters (CR 702.136a, 614.1c).
    for (mode, drawn) in [(0, 0), (1, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Mentor of the Meek");
        put(&mut g, 0, "Rhythm of the Wild");
        let c = hand(&mut g, 0, "Grizzly Bears");
        let before = cards(&g, 0) - 1;
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(mode)) {
                Action::Mode(mode)
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(cards(&g, 0), before + drawn, "{} counters", g.obj(c).counters);
        assert_eq!(g.obj(c).counters, 1 - drawn as i32);
    }
}

#[test]
fn mentor_and_animate_dead() {
    // The Aura (-1/-0) is attached after the creature enters: a 3/2 enters with power 3.
    let mut g = game2();
    put(&mut g, 0, "Mentor of the Meek");
    let c = graveyard(&mut g, 0, "Jibbirik Omnivore"); // 3/2
    let a = hand(&mut g, 0, "Animate Dead");
    let before = cards(&g, 0) - 1;
    act(&mut g, Action::Cast(a));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(c));
        if l.contains(&t) {
            t
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!((g.obj(c).zone, g.power(c)), (Zone::Battlefield, 2));
    assert_eq!(cards(&g, 0), before, "its power was 3 as it entered");
}

#[test]
fn mentor_and_a_clone() {
    // It enters as the copy (CR 707.5): power 5, or 2.
    for (copied, drawn) in [("Fire Elemental", 0), ("Grizzly Bears", 1)] {
        let mut g = game2();
        put(&mut g, 0, "Mentor of the Meek");
        let of = put(&mut g, 1, copied);
        let c = hand(&mut g, 0, "Naga Fleshcrafter");
        let before = cards(&g, 0) - 1;
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(of)) {
                Action::Pick(of)
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.def_of(c).name, copied);
        assert_eq!(cards(&g, 0), before + drawn, "{copied}");
    }
}

#[test]
fn tocasias_welcome() {
    let mut g = game2();
    put(&mut g, 0, "Tocasia's Welcome");
    let deltas: Vec<isize> = ["Highborn Vampire", "Krenko's Command", "Savannah Lions"]
        .into_iter()
        .map(|name| {
            let c = hand(&mut g, 0, name);
            let before = cards(&g, 0) as isize - 1;
            cast_with(&mut g, c, first);
            cards(&g, 0) as isize - before
        })
        .collect();
    assert_eq!(
        deltas,
        [0, 1, 0],
        "mana value 4; two tokens at once; already triggered this turn"
    );
    // Again on the next turn.
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Savannah Lions");
    let before = cards(&g, 0) - 1;
    cast_with(&mut g, c, first);
    assert_eq!(cards(&g, 0), before + 1);
}

/// Seat 0's `attacker` attacks seat `q` unblocked, and combat damage is dealt.
fn hit(g: &mut Game, attacker: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.n_players() > 2 {
        let at = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::AttackPlayer(x, p) if *x == attacker && *p == q));
        act(g, at.expect("an attack on that seat"));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn gimli_of_the_glittering_caves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let gimli = put(&mut g, 0, "Gimli of the Glittering Caves");
        for (name, counters) in [("Grizzly Bears", 0), ("Yargle, Goliath of Otaria", 1)] {
            let c = hand(&mut g, 0, name);
            cast_with(&mut g, c, first);
            assert_eq!(g.obj(gimli).counters, counters, "{name}");
        }
        let q = if n == 2 { 1 } else { 2 };
        let before = life(&g);
        hit(&mut g, gimli, q);
        let lost: Vec<i32> = life(&g).iter().zip(&before).map(|(a, b)| b - a).collect();
        assert_eq!(lost[q], 4, "a 2/2 with double strike");
        assert_eq!(lost.iter().sum::<i32>(), 4);
        assert_eq!(
            tokens(&g, 0, "Treasure").len(),
            2,
            "one for each time it dealt damage"
        );
    }
}

#[test]
fn river_kelpie() {
    let mut g = multi(4);
    let kelpie = put(&mut g, 0, "River Kelpie");
    let drawn = |g: &mut Game, f: &mut dyn FnMut(&mut Game)| {
        let before = cards(g, 0) as isize;
        f(g);
        cards(g, 0) as isize - before
    };
    let c = hand(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        drawn(&mut g, &mut |g| cast_with(g, c, first)),
        -1,
        "from the stack"
    );
    let c = graveyard(&mut g, 2, "Grizzly Bears");
    assert_eq!(drawn(&mut g, &mut |g| reanimate(g, c)), 1);
    // Lands from a graveyard: "another permanent".
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Splendid Reclamation");
    assert_eq!(
        drawn(&mut g, &mut |g| cast_with(g, c, first)),
        1,
        "two lands, less the spell"
    );
    // Itself, returned by persist.
    let c = hand(&mut g, 0, "Murder");
    let kill = &mut |g: &mut Game| cast_with(g, c, pick(obj_target(kelpie)));
    assert_eq!(drawn(&mut g, kill), 0, "drew one, less the spell");
    assert_eq!(
        (g.obj(kelpie).zone, g.obj(kelpie).counters),
        (Zone::Battlefield, -1)
    );
    // Another player's flashback spell, two seats away.
    turn_of(&mut g, 5, 2);
    let c = graveyard(&mut g, 2, "Think Twice");
    let flashback = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFlashback(x) if *x == c))
        .expect("flashback");
    let cast = &mut |g: &mut Game| {
        act(g, flashback);
        settle(g);
    };
    assert_eq!(drawn(&mut g, cast), 1);
}

#[test]
fn bloodline_pretender() {
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears"); // a Bear to name
    let c = hand(&mut g, 0, "Bloodline Pretender");
    cast_with(&mut g, c, |g| {
        let types = g.creature_type_options();
        match types.iter().position(|t| t == "Bear") {
            Some(i) => Action::Mode(i as u8),
            None => first(g),
        }
    });
    assert_eq!(g.obj(c).chosen_type.as_deref(), Some("Bear"));
    assert_eq!(g.obj(c).counters, 0, "another: it's a Bear itself (changeling)");
    for (name, counters) in [
        ("Grizzly Bears", 1),
        ("Savannah Lions", 1),
        ("Changeling Outcast", 2),
    ] {
        let x = hand(&mut g, 0, name);
        cast_with(&mut g, x, first);
        assert_eq!(g.obj(c).counters, counters, "{name}");
    }
}

#[test]
fn noxious_ghoul() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Fire Elemental"); // 5/4
    let theirs = put(&mut g, 2, "Highborn Vampire"); // 4/3
    let zombie = put(&mut g, 1, "Diregraf Ghoul");
    let small = put(&mut g, 3, "Savannah Lions");
    let ghoul = hand(&mut g, 0, "Noxious Ghoul");
    cast_with(&mut g, ghoul, first);
    assert_eq!(
        (g.power(mine), g.power(theirs), g.power(zombie), g.power(ghoul)),
        (4, 3, 2, 3)
    );
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    // "Another Zombie", anyone's: seat 2 casts one on its turn, after the first bonus wore off.
    cast_on_turn(&mut g, 5, 2, "Diregraf Ghoul");
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 3));
    assert_eq!((g.power(theirs), g.power(zombie)), (3, 2));
    // Not a Zombie: nothing.
    cast_on_turn(&mut g, 6, 3, "Grizzly Bears");
    assert_eq!(g.power(mine), 5);
}

#[test]
fn noxious_ghoul_copied() {
    // A clone entering as the Ghoul is "this creature": its trigger and the original's.
    let mut g = game2();
    let of = put(&mut g, 1, "Noxious Ghoul");
    let other = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Naga Fleshcrafter");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(c).name, "Noxious Ghoul");
    assert_eq!(g.power(other), 3);
}

#[test]
fn satoru_the_infiltrator() {
    let mut g = game2();
    let draws = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        let before = cards(g, 0) as isize - 1;
        cast_with(g, c, first);
        cards(g, 0) as isize - before
    };
    assert_eq!(draws(&mut g, "Satoru, the Infiltrator"), 0, "paid for");
    assert_eq!(draws(&mut g, "Savannah Lions"), 0);
    assert_eq!(draws(&mut g, "Memnite"), 1, "no mana was spent");
    assert_eq!(draws(&mut g, "Krenko's Command"), 0, "tokens");
    // Several at once: one card.
    for name in ["Grizzly Bears", "Savannah Lions", "Fire Elemental"] {
        graveyard(&mut g, 0, name);
    }
    assert_eq!(draws(&mut g, "Rise of the Dark Realms"), 1);
    // Satoru itself, not cast.
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Satoru, the Infiltrator");
    let before = cards(&g, 0);
    reanimate(&mut g, c);
    assert_eq!(cards(&g, 0), before + 1);
}

/// Answers targets with seat `q`, or `card` where a player isn't a legal target.
fn face(q: usize, card: Option<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut want = vec![Target::Player(q)];
    want.extend(card.map(Target::Object));
    pick(want)
}

#[test]
fn flayer_of_the_hatebound() {
    let mut g = multi(4);
    let flayer = put(&mut g, 0, "Flayer of the Hatebound");
    let zap = |g: &mut Game, spell: &str, at: ObjId| {
        let before = life(g);
        let c = hand(g, 0, spell);
        cast_with(g, c, face(2, Some(at)));
        let after = life(g);
        [1, 2, 3].map(|q| before[q] - after[q])
    };
    // Your graveyard only.
    let mine = graveyard(&mut g, 0, "Fire Elemental");
    assert_eq!(zap(&mut g, "Reanimate", mine), [0, 5, 0]);
    let theirs = graveyard(&mut g, 3, "Fire Elemental");
    assert_eq!(zap(&mut g, "Reanimate", theirs), [0, 0, 0]);
    // Itself, returned by undying as a 5/3.
    assert_eq!(zap(&mut g, "Murder", flayer), [0, 5, 0]);
    assert_eq!(
        (g.obj(flayer).zone, g.obj(flayer).counters),
        (Zone::Battlefield, 1)
    );
}

#[test]
fn trespassers_curse() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Trespasser's Curse");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(c).enchanted_player, Some(2));
    let before = life(&g);
    let x = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, x, first);
    cast_on_turn(&mut g, 4, 1, "Grizzly Bears");
    assert_eq!(life(&g), before, "not the enchanted player's");
    cast_on_turn(&mut g, 5, 2, "Grizzly Bears");
    assert_eq!(life(&g), [before[0] + 1, before[1], before[2] - 1, before[3]]);
}

#[test]
fn eomer_king_of_rohan() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 2 { 1 } else { 2 };
        put(&mut g, 0, "Soul Warden"); // Human
        put(&mut g, 0, "Mentor of the Meek"); // Human
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, q, "Soul Warden"); // not yours
        let before = life(&g)[q];
        let c = hand(&mut g, 0, "Éomer, King of Rohan");
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            let t = Action::Target(Target::Player(q));
            if l.contains(&t) {
                t
            } else {
                no_or_first(g)
            }
        });
        assert_eq!((g.obj(c).counters, g.power(c)), (2, 4));
        assert_eq!(g.monarch.map(|m| m.0), Some(q));
        // Its 4 damage; the Soul Warden of that player gained them 1.
        assert_eq!(life(&g)[q], before - 4 + 1);
    }
}

#[test]
fn eomer_under_hardened_scales() {
    // N counters and one more, once (CR 614.1a); with no other Human there are none to add to.
    for (n, counters) in [(0, 0), (1, 2), (3, 4)] {
        let mut g = game2();
        put(&mut g, 0, "Hardened Scales");
        for _ in 0..n {
            put(&mut g, 0, "Soul Warden"); // Human
        }
        let c = hand(&mut g, 0, "Éomer, King of Rohan");
        cast_with(&mut g, c, face(1, None));
        assert_eq!(g.obj(c).counters, counters, "{n} other Humans");
    }
}

#[test]
fn eomer_doesnt_count_humans_entering_with_it() {
    // CR 614.12: only what was already there. Both orders of the graveyard.
    for names in [
        ["Éomer, King of Rohan", "Soul Warden"],
        ["Soul Warden", "Éomer, King of Rohan"],
    ] {
        let mut g = game2();
        put(&mut g, 0, "Opposition Agent"); // Human
        let cards: Vec<ObjId> = names.iter().map(|&x| graveyard(&mut g, 0, x)).collect();
        let r = hand(&mut g, 0, "Rise of the Dark Realms");
        cast_with(&mut g, r, face(1, None));
        let e = cards[names.iter().position(|x| x.starts_with('É')).unwrap()];
        assert_eq!(g.obj(e).counters, 1, "{names:?}");
    }
}

#[test]
fn denethor_stone_seer() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Denethor, Stone Seer");
    act(&mut g, Action::Cast(c));
    let mut scried = 0;
    run(&mut g, |g| {
        scried += usize::from(matches!(g.decision, Some(Decision::Scry { .. })));
        first(g)
    });
    assert!(scried > 0);
    turn_of(&mut g, 7, 0);
    let before = life(&g);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == c))
        .expect("its ability");
    act(&mut g, a);
    run(&mut g, face(2, None));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.monarch.map(|m| m.0), Some(2));
    assert_eq!(life(&g), [before[0], before[1], before[2] - 3, before[3]]);
}

#[test]
fn pyrogoyf() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Plains");
    graveyard(&mut g, 1, "Shock");
    let before = life(&g)[1];
    let c = hand(&mut g, 0, "Pyrogoyf");
    cast_with(&mut g, c, face(1, None));
    assert_eq!((g.power(c), g.toughness(c)), (3, 4));
    assert_eq!(life(&g)[1], before - 3);
    // Another Lhurgoyf: it deals its own power (one creature card).
    let l = hand(&mut g, 0, "Lhurgoyf");
    cast_with(&mut g, l, face(1, None));
    assert_eq!(life(&g)[1], before - 3 - 1);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, face(1, None));
    assert_eq!(life(&g)[1], before - 4);
}

#[test]
fn pyrogoyf_at_four_seats() {
    let mut g = multi(4);
    // One card type in each of three graveyards: "all graveyards".
    graveyard(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 2, "Plains");
    graveyard(&mut g, 3, "Shock");
    let before = life(&g);
    let c = hand(&mut g, 0, "Pyrogoyf");
    cast_with(&mut g, c, face(2, None));
    assert_eq!((g.power(c), g.toughness(c)), (3, 4));
    assert_eq!(life(&g), [before[0], before[1], before[2] - 3, before[3]]);
    // Another player's Lhurgoyf, two seats away: nothing.
    let before = life(&g);
    cast_on_turn(&mut g, 5, 2, "Lhurgoyf");
    assert_eq!(life(&g), before);
}

#[test]
fn belakor_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 2, "Razorjaw Oni"); // not a Demon you control
    let before = life(&g);
    let c = hand(&mut g, 0, "Be'lakor, the Dark Master");
    let hand_size = cards(&g, 0) - 1;
    cast_with(&mut g, c, face(2, None));
    assert_eq!(cards(&g, 0), hand_size + 1, "itself");
    assert_eq!(life(&g), [before[0] - 1, before[1], before[2], before[3]]);
    let before = life(&g);
    let d = graveyard(&mut g, 0, "Iron Giant"); // 6/6 Demon
    let r = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, r, face(2, Some(d)));
    assert_eq!(life(&g), [before[0], before[1], before[2] - 6, before[3]]);
}

#[test]
fn mentor_reads_power_after_devour() {
    // Devour is part of how it enters (CR 702.82a, 614.1c): the 1/1 token enters as a 3/3, or as a 1/1.
    for (devour, drawn) in [(true, 0), (false, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Mentor of the Meek");
        put(&mut g, 0, "Dragon Broodmother");
        let food = put(&mut g, 0, "Savannah Lions");
        let asked = |g: &Game| matches!(g.decision, Some(Decision::Devour { .. }));
        advance(&mut g, asked); // the next player's upkeep
        assert_eq!((g.turn, g.step), (4, Step::Upkeep));
        let before = cards(&g, 0);
        run(&mut g, |g| {
            if !asked(g) {
                yes_or_first(g)
            } else if devour && g.legal_actions().contains(&Action::Pick(food)) {
                Action::Pick(food)
            } else {
                Action::No
            }
        });
        let dragon = tokens(&g, 0, "Dragon")[0];
        assert_eq!(g.power(dragon), if devour { 3 } else { 1 });
        assert_eq!(cards(&g, 0), before + drawn, "devoured: {devour}");
    }
}

#[test]
fn tocasias_welcome_and_panharmonicon() {
    // The one time it triggers each turn, it triggers twice (CR 603.2d).
    let mut g = game2();
    put(&mut g, 0, "Tocasia's Welcome");
    put(&mut g, 0, "Panharmonicon");
    for (name, drawn) in [("Krenko's Command", 2), ("Savannah Lions", 0)] {
        let c = hand(&mut g, 0, name);
        let before = cards(&g, 0) - 1;
        cast_with(&mut g, c, first);
        assert_eq!(cards(&g, 0), before + drawn, "{name}");
    }
}

/// Cards drawn for two small creatures one after the other, with `names` on player 0's battlefield.
fn draws_for_two_small_creatures(names: &[&str]) -> [usize; 2] {
    let mut g = game2();
    for name in names {
        put(&mut g, 0, name);
    }
    [0, 1].map(|_| {
        let c = hand(&mut g, 0, "Savannah Lions");
        let before = cards(&g, 0) - 1;
        cast_with(&mut g, c, first);
        cards(&g, 0) - before
    })
}

#[test]
fn the_live_once_each_turn_cards_do_as_tocasias_welcome() {
    // Two live cards with their own trigger (game/lp_v.rs) beside this lane's. The one time each
    // triggers in a turn, it triggers twice under Panharmonicon (CR 603.2d), and never under Torpor Orb.
    for name in ["Welcoming Vampire", "Enduring Innocence", "Tocasia's Welcome"] {
        assert_eq!(draws_for_two_small_creatures(&[name]), [1, 0], "{name}");
        assert_eq!(
            draws_for_two_small_creatures(&[name, "Panharmonicon"]),
            [2, 0],
            "{name}"
        );
        assert_eq!(
            draws_for_two_small_creatures(&[name, "Torpor Orb"]),
            [0, 0],
            "{name}"
        );
    }
}

#[test]
fn belakor_the_dark_master() {
    let mut g = game2();
    put(&mut g, 0, "Razorjaw Oni"); // Demon
    let c = hand(&mut g, 0, "Be'lakor, the Dark Master");
    let (mine, theirs, hand_size) = (life(&g)[0], life(&g)[1], cards(&g, 0) - 1);
    cast_with(&mut g, c, face(1, None));
    assert_eq!((life(&g)[0], cards(&g, 0)), (mine - 2, hand_size + 2));
    assert_eq!(life(&g)[1], theirs, "another Demon");
    let d = graveyard(&mut g, 0, "Iron Giant"); // 6/6 Demon
    let r = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, r, face(1, Some(d)));
    assert_eq!(life(&g)[1], theirs - 6);
}

/// Existing cards through every hook of the lane: casts, enters triggers beside Panharmonicon, a copy
/// choice, a group from graveyards, enters-with counters, a flashback spell, a death. The same with the
/// lane's hooks running and without them.
#[test]
fn existing_cards_are_unchanged_at_every_hook() {
    let run = |on: bool| {
        let mut g = game_with(2, 12);
        assert!(!g.w4e.on, "no card of the lane is in this game");
        g.w4e.on = on;
        for name in ["Panharmonicon", "Soul Warden", "Cathars' Crusade"] {
            put(&mut g, 0, name);
        }
        let of = put(&mut g, 1, "Elvish Visionary");
        for name in ["Elvish Visionary", "Grave Titan", "Thalia's Lieutenant"] {
            graveyard(&mut g, 0, name);
        }
        let flash = graveyard(&mut g, 0, "Think Twice");
        let mut events = Vec::new();
        let mut finish = |g: &mut Game, a: Action| {
            events.push(act(g, a));
            while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
                let l = g.legal_actions();
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ if l.contains(&Action::Pick(of)) => Action::Pick(of),
                    _ if l.contains(&Action::Target(Target::Object(of))) => {
                        Action::Target(Target::Object(of))
                    }
                    _ => l[0],
                };
                events.push(act(g, a));
            }
        };
        let names = [
            "Hangarback Walker",
            "Naga Fleshcrafter",
            "Krenko's Command",
            "Rise of the Dark Realms",
            "Grizzly Bears",
            "Murder",
        ];
        for name in names {
            let c = hand(&mut g, 0, name);
            let l = g.legal_actions();
            let a = if l.contains(&Action::Cast(c)) {
                Action::Cast(c)
            } else {
                Action::CastX(c, 2)
            };
            finish(&mut g, a);
        }
        finish(&mut g, Action::CastFlashback(flash));
        assert_eq!(g.w4e.on, on);
        assert_eq!(g.obj(of).zone, Zone::Graveyard);
        (events, life(&g), g.battlefield.clone(), g.players[0].hand.clone())
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn every_lane_w4_c_enters_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ENTERS_SCRIPTED {
        supported(name);
    }
    // Held for a merged base (still claimed):
    // Valley Questcaller: [needs:other] its bonus is lane p5's Scope::W4cP5. Its trigger is ready:
    //   W4cEntersTest { subtypes: &["Rabbit", "Bat", "Bird", "Mouse"], grouped: true, ..ANOTHER }.
    // Brainstealer Dragon: [needs:zone-cast] playing each opponent's exiled top card for as long as it
    //   stays exiled is core lane E's. Its trigger is ready: { nonland: true, opponent_owns: true, ..ANOTHER },
    //   with "they" (the owner) losing its mana value still to write.
}
