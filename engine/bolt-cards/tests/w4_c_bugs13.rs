//! Push 4, lane bugs13: becoming tapped (CR 701.26a) and the last known power of a source that left
//! (CR 608.2h). Helpers copied from handoff/push4/test_helpers.rs.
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

/// The other seat of two, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat 0 attacks `far` with `c` alone; returns with the attack's triggers waiting or on the stack.
fn attack(g: &mut Game, c: ObjId) {
    let q = far(g.n_players());
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Each player's life after seat `p`'s Night Market Lookout became tapped once: "each opponent
/// loses 1 life and you gain 1 life".
fn drained(n: usize, p: usize) -> Vec<i32> {
    (0..n).map(|q| if q == p { 41 } else { 39 }).collect()
}

// ---- 1. Becoming tapped (CR 701.26a) ----

#[test]
fn a_regenerated_creature_becomes_tapped() {
    // CR 701.19a: "... tap it".
    for n in [2, 4] {
        for spell in ["Shock", "Murder"] {
            let mut g = multi(n);
            let lookout = put(&mut g, 0, "Night Market Lookout");
            let wrap = hand(&mut g, 0, "Wrap in Vigor");
            cast_with(&mut g, wrap, first);
            let kill = hand(&mut g, 0, spell);
            cast_with(&mut g, kill, pick(vec![obj(lookout)]));
            assert_eq!(g.obj(lookout).zone, Zone::Battlefield, "{spell}: regenerated");
            assert!(g.obj(lookout).tapped);
            assert_eq!(life(&g), drained(n, 0), "{spell}");
        }
    }
}

#[test]
fn a_tapped_creature_that_regenerates_doesnt_become_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lookout = put(&mut g, 0, "Night Market Lookout");
        g.objects[lookout.0 as usize].tapped = true;
        let wrap = hand(&mut g, 0, "Wrap in Vigor");
        cast_with(&mut g, wrap, first);
        let kill = hand(&mut g, 0, "Shock");
        cast_with(&mut g, kill, pick(vec![obj(lookout)]));
        assert_eq!(g.obj(lookout).zone, Zone::Battlefield, "regenerated");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn charismatic_conqueror_a_permanent_its_controller_taps_becomes_tapped() {
    for n in [2, 4] {
        for tap in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Charismatic Conqueror");
            let q = far(n);
            turn_of(&mut g, 3 + q as u32, q);
            let lookout = hand(&mut g, q, "Night Market Lookout");
            cast_with(&mut g, lookout, if tap { yes_or_first } else { no_or_first });
            assert_eq!(g.obj(lookout).tapped, tap);
            assert_eq!(tokens(&g, 0, "Vampire").len(), usize::from(!tap));
            assert_eq!(life(&g), if tap { drained(n, q) } else { vec![40; n] });
        }
    }
}

#[test]
fn a_creature_that_enters_tapped_doesnt_become_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Blind Obedience"); // opponents' artifacts and creatures enter tapped
        let q = far(n);
        turn_of(&mut g, 3 + q as u32, q);
        let lookout = hand(&mut g, q, "Night Market Lookout");
        cast_with(&mut g, lookout, first);
        assert!(g.obj(lookout).tapped);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn myr_battlesphere_the_myr_it_taps_become_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Magda, Brazen Outlaw"); // a Dwarf you control becomes tapped: a Treasure
        let outcast = put(&mut g, 0, "Changeling Outcast"); // a Myr and a Dwarf
        let sphere = put(&mut g, 0, "Myr Battlesphere");
        attack(&mut g, sphere);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(outcast)) {
                Action::Pick(outcast)
            } else {
                yes_or_first(g)
            }
        });
        assert!(g.obj(outcast).tapped);
        assert_eq!(g.power(sphere), 5, "X is 1");
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    }
}

#[test]
fn rust_elemental_becomes_tapped_when_theres_no_artifact_to_sacrifice() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rust = put(&mut g, 0, "Rust Elemental");
        let q = far(n);
        put(&mut g, q, "Verity Circle"); // "whenever a creature an opponent controls becomes tapped"
        let turn = 3 + n as u32;
        advance(&mut g, |g| (g.turn, g.step) == (turn, Step::Upkeep));
        let before = g.players[q].hand.len();
        assert!(!g.obj(rust).tapped);
        run(&mut g, yes_or_first);
        assert!(g.obj(rust).tapped);
        assert_eq!(g.players[0].life, 36);
        assert_eq!(g.players[q].hand.len(), before + 1);
    }
}

// ---- 2. Ashroot Animist's power once it has left (CR 608.2h) ----

/// Seat 0's Ashroot Animist, a 6/6 with two +1/+1 counters, attacks and targets the Bears it
/// returns; `spell` (cast at the Animist in response, if any) resolves before the trigger does.
fn animist(n: usize, spell: Option<&str>) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let animist = put(&mut g, 0, "Ashroot Animist");
    g.objects[animist.0 as usize].counters = 2;
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, animist);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(bears)));
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.items.len(), 1, "the trigger");
    if let Some(name) = spell {
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(animist)));
        while g.items.len() > 1 {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.power(bears), 2, "the trigger is still on the stack");
    }
    settle(&mut g);
    (g, animist, bears)
}

#[test]
fn ashroot_animist_gives_its_power() {
    for n in [2, 4] {
        let (g, animist, bears) = animist(n, None);
        assert_eq!((g.power(animist), g.power(bears), g.toughness(bears)), (6, 8, 8));
    }
}

#[test]
fn ashroot_animist_gives_its_last_known_power_once_it_died() {
    for n in [2, 4] {
        let (g, animist, bears) = animist(n, Some("Murder"));
        assert_eq!(g.obj(animist).zone, Zone::Graveyard);
        assert_eq!((g.power(bears), g.toughness(bears)), (8, 8));
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    }
}

#[test]
fn ashroot_animist_come_back_is_another_creature() {
    // CR 400.7: the 4/4 that returned isn't the 6/6 that attacked.
    for n in [2, 4] {
        let (g, animist, bears) = animist(n, Some("Cloudshift"));
        assert_eq!(g.obj(animist).zone, Zone::Battlefield);
        assert_eq!((g.power(animist), g.power(bears), g.toughness(bears)), (4, 8, 8));
    }
}

/// Casts `name` at `at` with seat 0's trigger waiting on the stack, and resolves only that spell.
fn in_response(g: &mut Game, name: &str, at: ObjId) {
    let waiting = g.items.len();
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(at)));
    while g.items.len() > waiting {
        act(g, Action::PassPriority);
    }
}

#[test]
fn ouroboroid_gives_its_last_known_power_once_it_has_left() {
    for n in [2, 4] {
        for (spell, back) in [("Murder", false), ("Cloudshift", true)] {
            let mut g = multi(n);
            let snake = put(&mut g, 0, "Ouroboroid"); // 1/3, 3/5 with two counters
            g.objects[snake.0 as usize].counters = 2;
            let bears = put(&mut g, 0, "Grizzly Bears");
            advance(&mut g, |g| {
                g.items.len() == 1 && g.pending == Pending::Priority(0)
            });
            in_response(&mut g, spell, snake);
            assert_eq!(
                g.obj(bears).counters,
                0,
                "{spell}: the trigger is still on the stack"
            );
            settle(&mut g);
            assert_eq!(g.obj(snake).zone == Zone::Battlefield, back);
            assert_eq!(g.obj(bears).counters, 3, "{spell}");
        }
    }
}

#[test]
fn eshki_deals_its_last_known_power_once_it_has_left() {
    for n in [2, 4] {
        for spell in ["Murder", "Cloudshift"] {
            let mut g = multi(n);
            let eshki = put(&mut g, 0, "Eshki, Temur's Roar"); // 2/2, 3/3 with a counter
            g.objects[eshki.0 as usize].counters = 1;
            let big = hand(&mut g, 0, "Gigantosaurus"); // power 10
            act(&mut g, Action::Cast(big));
            advance(&mut g, |g| {
                g.items.len() == 2 && g.pending == Pending::Priority(0)
            });
            in_response(&mut g, spell, eshki);
            assert_eq!(
                life(&g),
                vec![40; n],
                "{spell}: the trigger is still on the stack"
            );
            settle(&mut g);
            let mut want = vec![37; n];
            want[0] = 40;
            assert_eq!(life(&g), want, "{spell}");
        }
    }
}

#[test]
fn helga_still_adds_mana_for_her_power() {
    // Her mana ability doesn't use the stack, so she can't leave before it resolves.
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let helga = put(&mut g, 0, "Helga, Skittish Seer"); // 1/3
        g.objects[helga.0 as usize].counters = 5;
        let maw = hand(&mut g, 0, "Colossal Dreadmaw"); // {4}{G}{G}
        act(&mut g, Action::Activate(helga, 4)); // green
        settle(&mut g);
        assert!(g.legal_actions().contains(&Action::Cast(maw)), "{n} seats");
    }
}

// ---- 3. Ashroot Animist with negative power (CR 107.1b) ----

#[test]
fn ashroot_animist_with_negative_power_gives_nothing() {
    for n in [2, 4] {
        for gone in [false, true] {
            let mut g = multi(n);
            let animist = put(&mut g, 0, "Ashroot Animist");
            let bears = put(&mut g, 0, "Grizzly Bears");
            attack(&mut g, animist);
            advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            act(&mut g, Action::Target(obj(bears)));
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            if gone {
                in_response(&mut g, "Last Gasp", animist);
                in_response(&mut g, "Last Gasp", animist); // -2/-2 as it died
                assert_eq!(g.obj(animist).zone, Zone::Graveyard);
            } else {
                in_response(&mut g, "Fresh Start", animist); // -5/-0
                assert_eq!(g.power(animist), -1);
            }
            settle(&mut g);
            assert_eq!((g.power(bears), g.toughness(bears)), (2, 2), "gone: {gone}");
            assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        }
    }
}

// ---- 4. What happened before the first card that asks was in the game ----

/// Seat 0 casts `name` from hand and it resolves.
fn cast_now(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, first);
    c
}

#[test]
fn an_artifact_that_entered_before_sarah_lyons_was_seen_counts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(!g.w3cf.on, "no card of that lane is in the game yet");
        cast_now(&mut g, "Sol Ring");
        put(&mut g, 0, "Sentinel Sarah Lyons");
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
        // This turn only, and only under your control.
        let q = far(n);
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(g.power(bears), 2);
        let ring = hand(&mut g, q, "Sol Ring");
        cast_with(&mut g, ring, first);
        assert_eq!(g.power(bears), 2);
    }
}

#[test]
fn an_artifact_land_is_an_artifact_that_entered() {
    for n in [2, 4] {
        for late in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            if !late {
                put(&mut g, 0, "Sentinel Sarah Lyons");
            }
            let plain = hand(&mut g, 0, "Plains");
            act(&mut g, Action::PlayLand(plain));
            assert_eq!(g.power(bears), 2, "a Plains isn't an artifact");
            g.players[0].lands_played = 0;
            let citadel = hand(&mut g, 0, "Darksteel Citadel");
            act(&mut g, Action::PlayLand(citadel));
            if late {
                put(&mut g, 0, "Sentinel Sarah Lyons");
            }
            assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "late: {late}");
        }
    }
}

#[test]
fn celebration_counts_what_entered_before_its_first_card_was_seen() {
    for n in [2, 4] {
        for (spells, toughness) in [(&["Sol Ring"][..], 1), (&["Sol Ring", "Grizzly Bears"][..], 3)] {
            let mut g = multi(n);
            for name in spells {
                cast_now(&mut g, name);
            }
            // Lands don't count, artifact lands included.
            let citadel = hand(&mut g, 0, "Darksteel Citadel");
            act(&mut g, Action::PlayLand(citadel));
            let mice = put(&mut g, 0, "Armory Mice"); // 3/1
            assert_eq!(g.toughness(mice), toughness, "{spells:?}");
        }
    }
}

#[test]
fn revolt_counts_what_left_before_its_first_card_was_seen() {
    for n in [2, 4] {
        for owner in [0, far(n)] {
            let mut g = multi(n);
            let bears = put(&mut g, owner, "Grizzly Bears");
            let unsummon = hand(&mut g, 0, "Unsummon");
            cast_with(&mut g, unsummon, pick(vec![obj(bears)]));
            assert_eq!(g.obj(bears).zone, Zone::Hand);
            let recruit = put(&mut g, 0, "Solemn Recruit");
            advance(&mut g, |g| g.step == Step::End);
            settle(&mut g);
            assert_eq!(
                g.obj(recruit).counters,
                i32::from(owner == 0),
                "under your control"
            );
        }
    }
}

#[test]
fn the_twelfth_doctor_counts_spells_cast_before_he_was_seen() {
    for n in [2, 4] {
        for earlier in [false, true] {
            let mut g = multi(n);
            if earlier {
                let c = graveyard(&mut g, 0, "Think Twice");
                act(&mut g, Action::CastFlashback(c));
                settle(&mut g);
            }
            cast_now(&mut g, "Shock"); // from hand: doesn't matter
            let doctor = put(&mut g, 0, "The Twelfth Doctor");
            let c = graveyard(&mut g, 0, "Think Twice");
            act(&mut g, Action::CastFlashback(c));
            run(&mut g, yes_or_first);
            // He gets a counter for the copy, if the spell had demonstrate.
            assert_eq!(g.obj(doctor).counters, i32::from(!earlier), "earlier: {earlier}");
        }
    }
}

/// A game with none of the cards that ask, played through every place that notes something. With
/// `wipe`, the notes are cleared after each action. Returns all that's seen on the way.
fn without_the_cards(n: usize, wipe: bool) -> Vec<String> {
    let mut g = multi(n);
    let bears = put(&mut g, 0, "Grizzly Bears"); // Shock's target
    let others = put(&mut g, 0, "Grizzly Bears"); // then Unsummon's
    let twice = graveyard(&mut g, 0, "Think Twice");
    let cards = ["Darksteel Citadel", "Sol Ring", "Shock", "Unsummon"].map(|c| hand(&mut g, 0, c));
    let todo = [
        Action::PlayLand(cards[0]),
        Action::Cast(cards[1]),
        Action::CastFlashback(twice),
        Action::Cast(cards[2]),
        Action::Cast(cards[3]),
    ];
    let mut log = Vec::new();
    let mut noted = false;
    let mut step = |g: &mut Game, a: Action| {
        let events = act(g, a);
        noted |= g.w3cf.artifact_entered[0] == 3 && g.w3cf.left[0] == 3 && g.w3cf.cast_elsewhere[0] == 3;
        if wipe {
            g.w3cf.artifact_entered = Default::default();
            g.w3cf.entered = Default::default();
            g.w3cf.left = Default::default();
            g.w3cf.cast_elsewhere = Default::default();
        }
        log.push(format!(
            "{events:?} {:?} {:?} {:?}",
            g.pending,
            life(g),
            g.legal_actions()
        ));
    };
    for a in todo {
        step(&mut g, a);
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            let l = g.legal_actions();
            let next = [
                Action::Target(obj(bears)),
                Action::Target(obj(others)),
                Action::PassPriority,
            ]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0]);
            step(&mut g, next);
        }
    }
    while g.turn < 3 + n as u32 {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        step(&mut g, a);
    }
    assert!(!g.w3cf.on, "none of the cards that ask is in the game");
    assert_eq!(noted, !wipe, "the notes are written all the same");
    log
}

#[test]
fn a_game_without_the_cards_plays_the_same_whatever_was_noted() {
    for n in [2, 4] {
        assert_eq!(
            without_the_cards(n, false),
            without_the_cards(n, true),
            "{n} seats"
        );
    }
}
