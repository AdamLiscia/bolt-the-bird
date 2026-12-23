//! Push 4, lane bugs2: rules fixes. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// The first of `want` that's legal now, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Passes until `p` has priority in this step, then casts `name` with `answers`.
fn respond(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    supported(name);
    respond_only(g, p, name, answers.clone());
    run(g, want(answers));
}

/// As `respond`, but only until the spell itself has resolved.
fn respond_only(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, now);
    }
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    let mut f = want(answers);
    let mut guard = 0;
    while g.obj(c).zone == Zone::Stack || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn set_counters(g: &mut Game, x: ObjId, plus: i32, stun: i32) {
    let o = &mut g.objects[x.0 as usize];
    o.counters = plus;
    o.stun = stun;
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

fn at(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

// ---------------------------------------------------------------- 1. own-kind counters

const PALANTIR: &str = "Palant\u{ed}r of Orthanc";

/// To seat 0's end step of this turn with Palantir's trigger on the stack, pointed at `q`.
fn palantir_trigger(g: &mut Game, q: usize) {
    advance(g, |g| {
        g.step == Step::End && (matches!(g.pending, Pending::ChooseTarget(_)) || !g.items.is_empty())
    });
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, player(q));
    }
    assert_eq!(g.items.len(), 1);
}

#[test]
fn palantir_starts_over_after_a_real_bounce() {
    supported(PALANTIR);
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let pal = put(&mut g, 0, PALANTIR);
        g.objects[pal.0 as usize].kind_counters = 2;
        palantir_trigger(&mut g, q);
        run(&mut g, want(vec![Action::No])); // seat `q` refuses
        assert_eq!(g.obj(pal).kind_counters, 3);
        assert_eq!(g.players[0].graveyard.len(), 3, "mills three");
        respond(&mut g, q, "Cyclonic Rift", vec![at(pal)]);
        assert_eq!(g.obj(pal).zone, Zone::Hand);
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Cast(pal));
        settle(&mut g);
        assert_eq!(g.obj(pal).zone, Zone::Battlefield);
        assert_eq!(
            g.obj(pal).kind_counters,
            0,
            "a new object has no counters (CR 400.7)"
        );
        // Two Serra-sized cards on top: only one is milled.
        let deep = g.add_card(0, cid("Sun Titan"), Zone::Library);
        let top = g.add_card(0, cid("Sun Titan"), Zone::Library);
        let before = life(&g);
        palantir_trigger(&mut g, q);
        let scry = g.players[0].graveyard.len();
        // Every scried card stays on top: `Yes`/`No` questions of seat 0 are answered to keep.
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if g.pending == Pending::Decide(q) {
                Action::No
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(pal).kind_counters, 1);
        assert_eq!(g.players[0].graveyard.len(), scry + 1, "mills one");
        let _ = (deep, top);
        for (p, (&was, &now)) in before.iter().zip(life(&g).iter()).enumerate() {
            assert!(p == q || was == now, "only seat {q} loses life");
            assert!(p != q || was - now <= 6, "one card's mana value");
        }
    }
}

#[test]
fn wishclaw_talisman_enters_with_three_wishes_each_time() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let w = hand(&mut g, 0, "Wishclaw Talisman");
        cast_with(&mut g, w, first);
        assert_eq!(g.obj(w).kind_counters, 3);
        respond(&mut g, seat(n), "Cyclonic Rift", vec![at(w)]);
        assert_eq!(g.obj(w).zone, Zone::Hand);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        cast_with(&mut g, w, first);
        assert_eq!(g.obj(w).kind_counters, 3, "not six");
    }
}

#[test]
fn an_ability_of_the_old_palantir_reads_its_last_known_counters() {
    // CR 400.7, 608.2h: flickered with its trigger on the stack.
    supported("Ghostly Flicker");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let pal = put(&mut g, 0, PALANTIR);
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[pal.0 as usize].kind_counters = 2;
        palantir_trigger(&mut g, q);
        respond_only(&mut g, 0, "Ghostly Flicker", vec![at(pal), at(bear)]);
        assert_eq!(
            (g.obj(pal).zone, g.obj(pal).kind_counters),
            (Zone::Battlefield, 0)
        );
        let grave = g.players[0].graveyard.len();
        run(&mut g, |g: &Game| {
            if g.pending == Pending::Decide(q) {
                Action::No
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(pal).kind_counters, 0, "the new one gets no counter");
        assert_eq!(g.players[0].graveyard.len(), grave + 2, "the old one had two");
    }
}

// ---------------------------------------------------------------- 2. doubling +1/+1 counters

#[test]
fn doubling_plus_counters_leaves_stun_counters_alone() {
    for n in [2, 4] {
        let q = seat(n);
        // Solidarity of Heroes, on two creatures.
        let mut g = game_n(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, q, "Grizzly Bears");
        set_counters(&mut g, a, 2, 1);
        set_counters(&mut g, b, 1, 2);
        let s = hand(&mut g, 0, "Solidarity of Heroes");
        act(&mut g, Action::CastModal(s, 1));
        run(&mut g, pick(vec![obj(a), obj(b)]));
        assert_eq!((g.obj(a).counters, g.obj(a).stun), (4, 1));
        assert_eq!((g.obj(b).counters, g.obj(b).stun), (2, 2));
        // Biogenic Upgrade, on one creature.
        let mut g = game_n(n);
        let b = put(&mut g, q, "Grizzly Bears");
        set_counters(&mut g, b, 0, 2);
        let u = hand(&mut g, 0, "Biogenic Upgrade");
        act(&mut g, Action::Cast(u));
        act(&mut g, at(b));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::No);
        }
        settle(&mut g);
        assert_eq!((g.obj(b).counters, g.obj(b).stun), (6, 2));
        // Sage of the Fang's renew.
        let mut g = game_n(n);
        let b = put(&mut g, q, "Grizzly Bears");
        set_counters(&mut g, b, 1, 1);
        let sage = graveyard(&mut g, 0, "Sage of the Fang");
        act(&mut g, Action::Activate(sage, 0));
        run(&mut g, pick(vec![obj(b)]));
        assert_eq!((g.obj(b).counters, g.obj(b).stun), (4, 1));
        // Sazh Katzroy attacks seat `q`.
        let mut g = multi(n);
        let sazh = put(&mut g, 0, "Sazh Katzroy");
        let b = put(&mut g, q, "Grizzly Bears");
        set_counters(&mut g, b, 1, 1);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(
            &mut g,
            if n == 2 {
                Action::Attack(sazh)
            } else {
                Action::AttackPlayer(sazh, q)
            },
        );
        act(&mut g, Action::FinishAttacks);
        run(&mut g, pick(vec![obj(b)]));
        assert_eq!((g.obj(b).counters, g.obj(b).stun), (4, 1));
    }
}

#[test]
fn zimone_doubles_every_kind_of_counter() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let z = put(&mut g, 0, "Zimone, Paradox Sculptor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let pal = put(&mut g, 0, PALANTIR);
        set_counters(&mut g, bear, 2, 1);
        g.objects[bear.0 as usize].shield_counters = 1;
        g.objects[pal.0 as usize].kind_counters = 3;
        act(&mut g, Action::Activate(z, 0));
        run(&mut g, pick(vec![obj(bear), obj(pal)]));
        let o = g.obj(bear);
        assert_eq!((o.counters, o.stun, o.shield_counters), (4, 2, 2));
        assert_eq!(g.obj(pal).kind_counters, 6);
    }
}

// ---------------------------------------------------------------- 3. damage equal to its power

#[test]
fn leafkin_avenger_damages_a_player() {
    for n in [2, 4] {
        let q = seat(n);
        for bounced in [false, true] {
            let mut g = game_n(n);
            let l = put(&mut g, 0, "Leafkin Avenger"); // 4 power
            g.objects[l.0 as usize].counters = 1;
            let mut before = life(&g);
            act(&mut g, Action::Activate(l, 1));
            act(&mut g, player(q));
            if bounced {
                respond_only(&mut g, q, "Cyclonic Rift", vec![at(l)]); // last known power
                assert_eq!(g.obj(l).zone, Zone::Hand);
            }
            settle(&mut g);
            before[q] -= 5;
            assert_eq!(life(&g), before);
        }
    }
}

// ---------------------------------------------------------------- 4. populate with nothing

/// `game_with` where Rootborn Defenses reads "Populate. The token created this way gains haste.
/// Sacrifice it at the beginning of the next end step." (no live card has that yet).
fn populate_game(n: usize) -> Game {
    let mut defs = (*set("CMD").unwrap().defs).clone();
    defs[cid("Rootborn Defenses")].spell = Some(Ability::new(
        vec![],
        vec![
            Effect::Populate,
            Effect::GrantCreated(Keywords::HASTE),
            Effect::SacrificeCreatedAtEnd,
        ],
    ));
    let mut g = game_n(n);
    g.defs = Arc::new(defs);
    g
}

#[test]
fn populating_with_no_creature_token_forgets_the_older_tokens() {
    supported("Big Score");
    for n in [2, 4] {
        let mut g = populate_game(n);
        let plains = hand(&mut g, 0, "Plains");
        let c = hand(&mut g, 0, "Big Score"); // two Treasures; discards a card to be cast
        act(&mut g, Action::CastWith(c, plains));
        run(&mut g, first);
        let treasures = tokens(&g, 0, "Treasure");
        assert_eq!(treasures.len(), 2);
        let r = hand(&mut g, 0, "Rootborn Defenses");
        cast_with(&mut g, r, first);
        for &t in &treasures {
            assert!(!g.keywords(t).has(Keywords::HASTE));
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(
            tokens(&g, 0, "Treasure").len(),
            2,
            "nothing was created to sacrifice"
        );
        // With a creature token, only the new one goes.
        let mut g = populate_game(n);
        let c = hand(&mut g, 0, "Heroic Reinforcements");
        cast_with(&mut g, c, first);
        let old = tokens(&g, 0, "Soldier");
        assert_eq!(old.len(), 2);
        let r = hand(&mut g, 0, "Rootborn Defenses");
        cast_with(&mut g, r, first);
        assert_eq!(tokens(&g, 0, "Soldier").len(), 3);
        turn_of(&mut g, 4, 1);
        assert_eq!(tokens(&g, 0, "Soldier"), old);
    }
}

// ---------------------------------------------------------------- 5. changelings and discounts

#[test]
fn subtype_discounts_count_changelings() {
    // CR 702.73a: Rooftop Percher ({5}, flying) is every creature type in the hand too.
    supported("Rooftop Percher");
    let cards = [
        ("Dragonspeaker Shaman", 2),
        ("Undead Warchief", 1),
        ("Goblin Warchief", 1),
        ("Krosan Warchief", 1),
        ("Stinkdrinker Daredevil", 2),
        ("Starnheim Aspirant", 2),
        ("Herald of Slaanesh", 2),
        ("Dragonlord's Servant", 1),
        ("Nogi, Draco-Zealot", 1),
        ("Sarkhan, Soul Aflame", 1),
        ("Gargos, Vicious Watcher", 4),
        ("Herald of War", 3),
        ("Eye of Ugin", 2),
        ("Momo, Friendly Flier", 0), // a changeling is a Lemur
        ("Grizzly Bears", 0),
    ];
    for (name, less) in cards {
        supported(name);
        for n in [2, 4] {
            let mut g = game_n(n);
            let x = put(&mut g, 0, name);
            if name == "Herald of War" {
                g.objects[x.0 as usize].counters = 3;
            }
            let c = hand(&mut g, 0, "Rooftop Percher");
            cast_with(&mut g, c, first);
            assert_eq!(tapped_lands(&g, 0), 5 - less, "{name}");
            if name == "Momo, Friendly Flier" {
                // The changeling wasn't the turn's first non-Lemur flier.
                let c = hand(&mut g, 0, "Silent Observer");
                cast_with(&mut g, c, first);
                assert_eq!(
                    tapped_lands(&g, 0),
                    5 + 3,
                    "Silent Observer ({{3}}{{U}}) costs one less"
                );
            }
        }
    }
}

// ---------------------------------------------------------------- 6. returned Auras

#[test]
fn sun_titan_returns_an_aura_attached_to_the_creature_chosen() {
    supported("Sun Titan");
    supported("Rancor");
    for n in [2, 4] {
        for theirs in [false, true] {
            let mut g = game_n(n);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let other = put(&mut g, seat(n), "Grizzly Bears");
            let host = if theirs { other } else { mine };
            let rancor = graveyard(&mut g, 0, "Rancor");
            let titan = hand(&mut g, 0, "Sun Titan");
            let mut offered = Vec::new();
            act(&mut g, Action::Cast(titan));
            let mut f = want(vec![at(rancor), Action::Yes, Action::Pick(host)]);
            run(&mut g, |g: &Game| {
                if let Pending::Decide(p) = g.pending {
                    let l = g.legal_actions();
                    if l.contains(&Action::Pick(host)) {
                        assert_eq!(p, 0, "its controller chooses");
                        offered = l;
                    }
                }
                f(g)
            });
            assert_eq!(offered.len(), 3, "both Bears and the Titan: {offered:?}");
            assert_eq!(g.obj(rancor).zone, Zone::Battlefield);
            assert_eq!(g.obj(rancor).controller, 0);
            assert_eq!(g.obj(rancor).attached_to, Some((host, g.obj(host).zcc)));
            assert_eq!(g.power(host), 4);
        }
    }
}

#[test]
fn an_aura_that_could_enchant_nothing_stays_in_the_graveyard() {
    // CR 303.4g: Nurgle's Rot enchants a creature an opponent controls.
    supported("Nurgle's Rot");
    for n in [2, 4] {
        for creature in [false, true] {
            let mut g = game_n(n);
            let aura = graveyard(&mut g, 0, "Nurgle's Rot");
            let bear = put(&mut g, if creature { seat(n) } else { 0 }, "Grizzly Bears");
            let titan = hand(&mut g, 0, "Sun Titan");
            cast_with(
                &mut g,
                titan,
                want(vec![at(aura), Action::Yes, Action::Pick(bear)]),
            );
            if creature {
                assert_eq!(g.obj(aura).attached_to, Some((bear, g.obj(bear).zcc)));
            } else {
                assert_eq!(g.obj(aura).zone, Zone::Graveyard);
            }
        }
    }
}

// ---------------------------------------------------------------- 7. clones

/// Casts the clone `name` for seat 0, answering with `answers`, and resolves everything.
fn clone_with(g: &mut Game, name: &str, answers: Vec<Action>) -> ObjId {
    supported(name);
    let c = hand(g, 0, name);
    cast_with(g, c, want(answers));
    c
}

fn asks_to_copy(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::EnterAsCopy { .. }))
}

/// Resolves everything, failing if anything is asked about copying.
fn run_without_copying(g: &mut Game) {
    run(g, |g: &Game| {
        assert!(!asks_to_copy(g), "nothing to copy");
        first(g)
    });
}

#[test]
fn a_clone_enters_with_the_copied_cards_counters() {
    supported("Triskelion");
    for n in [2, 4] {
        for (name, counters) in [
            ("Phyrexian Metamorph", 3),
            ("Phantasmal Image", 3),
            ("Spark Double", 4), // and its own additional one
        ] {
            let mut g = multi(n);
            let t = put(&mut g, 0, "Triskelion");
            let c = clone_with(&mut g, name, vec![Action::Pick(t)]);
            assert_eq!(g.def_of(c).name, "Triskelion", "{name}, {n} seats");
            assert_eq!(
                g.obj(c).counters,
                counters,
                "{name}, {n} seats (CR 707.5, 614.1c)"
            );
            assert_eq!(g.obj(t).counters, 0, "the copied one gets nothing");
        }
        // Altered Ego: X more.
        let mut g = multi(n);
        let t = put(&mut g, seat(n), "Triskelion");
        let e = hand(&mut g, 0, "Altered Ego");
        act(&mut g, Action::CastX(e, 2));
        run(&mut g, want(vec![Action::Pick(t)]));
        assert_eq!(g.obj(e).counters, 5);
        // The Mimeoplasm: the other card's power more.
        let mut g = multi(n);
        let t = graveyard(&mut g, seat(n), "Triskelion");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let m = clone_with(
            &mut g,
            "The Mimeoplasm",
            vec![Action::Pick(t), Action::Pick(bears)],
        );
        assert_eq!(g.def_of(m).name, "Triskelion");
        assert_eq!(g.obj(m).counters, 5);
        assert_eq!((g.obj(t).zone, g.obj(bears).zone), (Zone::Exile, Zone::Exile));
    }
}

#[test]
fn a_clones_enters_trigger_is_doubled_and_stopped_like_the_copied_creatures() {
    for n in [2, 4] {
        for (extra, drawn) in [
            (vec![], 1),
            (vec!["Panharmonicon"], 2),
            (vec!["Torpor Orb"], 0),
            (vec!["Panharmonicon", "Torpor Orb"], 0),
        ] {
            for name in ["Phyrexian Metamorph", "Flesh Duplicate", "Body Double"] {
                let mut g = multi(n);
                for x in &extra {
                    supported(x);
                    put(&mut g, 0, x);
                }
                let v = if name == "Body Double" {
                    graveyard(&mut g, seat(n), "Elvish Visionary")
                } else {
                    put(&mut g, seat(n), "Elvish Visionary")
                };
                let before = g.players[0].hand.len();
                let c = clone_with(&mut g, name, vec![Action::Pick(v)]);
                let what = format!("{name} with {extra:?}, {n} seats");
                assert_eq!(g.def_of(c).name, "Elvish Visionary", "{what}");
                assert_eq!(g.players[0].hand.len(), before + drawn, "{what}");
                if name == "Flesh Duplicate" {
                    assert_eq!(g.obj(c).kind_counters, 3, "{what}: vanishing 3");
                }
            }
        }
    }
}

#[test]
fn what_a_clone_copies_is_chosen_before_it_enters() {
    supported("Soul Warden");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = seat(n);
        put(&mut g, 0, "Soul Warden");
        let bears = put(&mut g, q, "Grizzly Bears");
        let before = life(&g);
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        advance(&mut g, asks_to_copy);
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(
            g.obj(c).zone,
            Zone::Stack,
            "not on the battlefield yet (CR 614.12a)"
        );
        assert!(g.triggered.is_empty());
        assert!(!g.legal_actions().contains(&Action::Pick(c)));
        run(&mut g, want(vec![Action::Pick(bears)]));
        assert_eq!(g.def_of(c).name, "Grizzly Bears");
        assert!(g.has_subtype(c, "Illusion") && g.has_subtype(c, "Bear"));
        assert_eq!(life(&g)[0], before[0] + 1, "Soul Warden saw one creature enter");
        // Imposter Mech enters as a Vehicle: no creature entered.
        let m = clone_with(&mut g, "Imposter Mech", vec![Action::Pick(bears)]);
        assert_eq!(g.def_of(m).name, "Grizzly Bears");
        assert!(g.types_of(m).artifact && !g.types_of(m).creature);
        assert_eq!(life(&g)[0], before[0] + 1);
        // The exception holds: an Illusion that's targeted is sacrificed.
        respond(&mut g, q, "Swords to Plowshares", vec![at(c)]);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!(g.def_of(c).name, "Phantasmal Image", "its own card again");
    }
}

#[test]
fn a_clone_that_copies_nothing_enters_as_itself() {
    for n in [2, 4] {
        // Asked, and refused.
        let mut g = multi(n);
        put(&mut g, seat(n), "Elvish Visionary");
        put(&mut g, 0, "Panharmonicon");
        put(&mut g, 0, "Soul Warden");
        let (cards, before) = (g.players[0].hand.len(), life(&g));
        let c = hand(&mut g, 0, "Phantasmal Image");
        let mut asked = 0;
        cast_with(&mut g, c, |g: &Game| {
            asked += asks_to_copy(g) as i32;
            no_or_first(g)
        });
        assert_eq!(asked, 1, "once");
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "a 0/0");
        assert_eq!(g.def_of(c).name, "Phantasmal Image");
        assert_eq!(g.players[0].hand.len(), cards);
        assert_eq!(life(&g)[0], before[0] + 2, "it did enter (Soul Warden, doubled)");
        // Nothing to copy: not asked.
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        run_without_copying(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn a_clone_countered_or_whose_creature_is_gone_copies_nothing() {
    supported("Counterspell");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        put(&mut g, 0, "Elvish Visionary");
        let cards = g.players[0].hand.len();
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        respond_only(&mut g, q, "Counterspell", vec![at(c)]);
        run_without_copying(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), cards);
        assert_eq!(g.def_of(c).name, "Phantasmal Image");

        // The only creature dies in response.
        let mut g = multi(n);
        let v = put(&mut g, 0, "Elvish Visionary");
        let cards = g.players[0].hand.len();
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        respond_only(&mut g, q, "Lightning Bolt", vec![at(v)]);
        run_without_copying(&mut g);
        assert_eq!((g.obj(v).zone, g.obj(c).zone), (Zone::Graveyard, Zone::Graveyard));
        assert_eq!(g.players[0].hand.len(), cards);

        // Another one is left: only that one is offered.
        let mut g = multi(n);
        let v = put(&mut g, 0, "Elvish Visionary");
        let bears = put(&mut g, q, "Grizzly Bears");
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        respond_only(&mut g, q, "Lightning Bolt", vec![at(v)]);
        advance(&mut g, asks_to_copy);
        assert_eq!(g.legal_actions(), [Action::Pick(bears), Action::No]);
    }
}

// Clones that enter without being cast, and copies of clone spells.

#[test]
fn a_reanimated_clone_enters_as_a_copy() {
    supported("Reanimate");
    supported("Soul Warden");
    for n in [2, 4] {
        let q = seat(n);
        for (extra, drawn) in [(vec![], 1), (vec!["Panharmonicon"], 2), (vec!["Torpor Orb"], 0)] {
            let mut g = multi(n);
            for x in &extra {
                put(&mut g, 0, x);
            }
            put(&mut g, q, "Soul Warden");
            let v = put(&mut g, q, "Elvish Visionary");
            let c = graveyard(&mut g, q, "Phantasmal Image");
            let (cards, before) = (g.players[0].hand.len(), life(&g));
            let r = hand(&mut g, 0, "Reanimate");
            act(&mut g, Action::Cast(r));
            act(&mut g, at(c));
            advance(&mut g, asks_to_copy);
            let what = format!("{extra:?}, {n} seats");
            assert_eq!(g.pending, Pending::Decide(0), "{what}: its new controller");
            assert!(
                g.triggered.is_empty(),
                "{what}: it hasn't entered yet (CR 614.12a)"
            );
            assert!(!g.legal_actions().contains(&Action::Pick(c)));
            run(&mut g, want(vec![Action::Pick(v)]));
            assert_eq!(g.def_of(c).name, "Elvish Visionary", "{what}");
            assert!(g.has_subtype(c, "Illusion"), "{what}: the exception");
            assert_eq!(g.players[0].hand.len(), cards + drawn, "{what}");
            assert_eq!(life(&g)[0], before[0] - 2, "{what}: the card's mana value");
            let gained = if extra == ["Torpor Orb"] { 0 } else { 1 };
            assert_eq!(life(&g)[q], before[q] + gained, "{what}: Soul Warden, once");
        }
        // The copied card's counters (CR 707.5, 614.1c).
        let mut g = multi(n);
        let t = put(&mut g, q, "Triskelion");
        let c = graveyard(&mut g, 0, "Phantasmal Image");
        let r = hand(&mut g, 0, "Reanimate");
        cast_with(&mut g, r, want(vec![at(c), Action::Pick(t)]));
        assert_eq!((g.def_of(c).name.as_str(), g.obj(c).counters), ("Triskelion", 3));
        // Declined, and nothing to copy: itself, a 0/0.
        for other in [true, false] {
            let mut g = multi(n);
            if other {
                put(&mut g, q, "Grizzly Bears");
            }
            let c = graveyard(&mut g, 0, "Phantasmal Image");
            let r = hand(&mut g, 0, "Reanimate");
            let mut asked = 0;
            cast_with(&mut g, r, |g| {
                asked += usize::from(asks_to_copy(g));
                want(vec![at(c), Action::No])(g)
            });
            assert_eq!(asked, usize::from(other));
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert_eq!(g.def_of(c).name, "Phantasmal Image");
        }
    }
}

#[test]
fn a_reanimated_body_double_copies_a_card_of_a_graveyard() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let v = graveyard(&mut g, q, "Elvish Visionary");
        let c = graveyard(&mut g, 0, "Body Double");
        let cards = g.players[0].hand.len();
        let r = hand(&mut g, 0, "Reanimate");
        act(&mut g, Action::Cast(r));
        act(&mut g, at(c));
        advance(&mut g, asks_to_copy);
        assert_eq!(g.legal_actions(), [Action::Pick(v), Action::No]);
        run(&mut g, want(vec![Action::Pick(v)]));
        assert_eq!(g.def_of(c).name, "Elvish Visionary");
        assert_eq!(g.players[0].hand.len(), cards + 1);
        assert_eq!(g.obj(v).zone, Zone::Graveyard);
    }
}

#[test]
fn a_blinked_clone_chooses_again() {
    supported("Cloudshift");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let v = put(&mut g, q, "Elvish Visionary");
        let t = put(&mut g, q, "Triskelion");
        let c = clone_with(&mut g, "Phyrexian Metamorph", vec![Action::Pick(v)]);
        let s = hand(&mut g, 0, "Cloudshift");
        cast_with(&mut g, s, want(vec![at(c), Action::Pick(t)]));
        assert_eq!((g.def_of(c).name.as_str(), g.obj(c).counters), ("Triskelion", 3));
    }
}

#[test]
fn clones_entering_together_dont_copy_what_enters_with_them() {
    supported("Living Death");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let images = [
            graveyard(&mut g, 0, "Phantasmal Image"),
            graveyard(&mut g, q, "Phantasmal Image"),
        ];
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, q, "Elvish Visionary");
        let s = hand(&mut g, 0, "Living Death");
        act(&mut g, Action::Cast(s));
        run_without_copying(&mut g);
        assert!([bears, theirs]
            .iter()
            .all(|&x| g.obj(x).zone == Zone::Battlefield));
        assert!(images.iter().all(|&x| g.obj(x).zone == Zone::Graveyard), "0/0s");
        // What was there before can be copied by both.
        let mut g = multi(n);
        let images = [
            graveyard(&mut g, 0, "Phyrexian Metamorph"),
            graveyard(&mut g, q, "Phyrexian Metamorph"),
        ];
        graveyard(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, q, "Sol Ring");
        let s = hand(&mut g, 0, "Living Death");
        act(&mut g, Action::Cast(s));
        let mut asked = Vec::new();
        run(&mut g, |g: &Game| {
            if !asks_to_copy(g) {
                return first(g);
            }
            assert_eq!(g.legal_actions(), [Action::Pick(ring), Action::No]);
            let Pending::Decide(p) = g.pending else {
                unreachable!()
            };
            asked.push(p);
            Action::Pick(ring)
        });
        asked.sort_unstable();
        assert_eq!(asked, [0, q]);
        assert!(images.iter().all(|&x| g.def_of(x).name == "Sol Ring"));
    }
}

#[test]
fn a_copy_of_a_clone_spell_chooses_too() {
    supported("Lithoform Engine");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let v = put(&mut g, q, "Elvish Visionary");
        let bears = put(&mut g, q, "Grizzly Bears");
        let cards = g.players[0].hand.len();
        let c = hand(&mut g, 0, "Phantasmal Image");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Activate(engine, 2));
        let mut picks = vec![bears, v]; // the copy resolves first: the Visionary
        run(&mut g, |g: &Game| {
            if asks_to_copy(g) {
                return Action::Pick(picks.pop().expect("asked twice"));
            }
            want(vec![at(c)])(g)
        });
        assert!(picks.is_empty(), "{n} seats");
        assert_eq!(
            tokens(&g, 0, "Elvish Visionary").len(),
            1,
            "{n} seats (CR 707.10f)"
        );
        assert_eq!(g.players[0].hand.len(), cards + 1);
        assert_eq!(g.def_of(c).name, "Grizzly Bears");
    }
}

#[test]
fn a_cloned_planeswalker_or_saga_enters_with_its_counters() {
    const NARSET: &str = "Narset, Parter of Veils";
    for n in [2, 4] {
        let q = seat(n);
        for doubled in [false, true] {
            let k = if doubled { 2 } else { 1 };
            let mut g = multi(n);
            let walker = put(&mut g, q, NARSET);
            g.objects[walker.0 as usize].loyalty = 5;
            if doubled {
                supported("Doubling Season");
                put(&mut g, 0, "Doubling Season");
            }
            let c = clone_with(&mut g, "Clever Impersonator", vec![Action::Pick(walker)]);
            assert_eq!(g.def_of(c).name, NARSET);
            assert_eq!(g.obj(c).loyalty, 5 * k, "doubled {doubled}");
        }
        let mut g = multi(n);
        let walker = put(&mut g, 0, NARSET);
        g.objects[walker.0 as usize].loyalty = 2;
        let c = clone_with(&mut g, "Spark Double", vec![Action::Pick(walker)]);
        assert_eq!(g.obj(c).loyalty, 6, "one more than printed");
        assert_eq!(g.obj(walker).zone, Zone::Battlefield, "the copy isn't legendary");
        assert_eq!(g.obj(c).zone, Zone::Battlefield);

        supported("Binding the Old Gods");
        let mut g = multi(n);
        let saga = put(&mut g, 0, "Binding the Old Gods");
        g.objects[saga.0 as usize].lore = 2;
        let bears = put(&mut g, q, "Grizzly Bears");
        let c = clone_with(&mut g, "Clever Impersonator", vec![Action::Pick(saga), at(bears)]);
        assert_eq!(g.obj(c).lore, 1, "CR 714.3a");
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "its first chapter");
    }
}

#[test]
fn a_cloned_mox_diamond_wants_a_land_discarded_too() {
    supported("Mox Diamond");
    for n in [2, 4] {
        for discard in [true, false] {
            let mut g = multi(n);
            let mox = put(&mut g, seat(n), "Mox Diamond");
            let land = hand(&mut g, 0, "Forest");
            let answer = if discard { Action::Pick(land) } else { Action::No };
            let c = clone_with(&mut g, "Sculpting Steel", vec![Action::Pick(mox), answer]);
            if discard {
                assert_eq!(g.obj(c).zone, Zone::Battlefield);
                assert_eq!(g.def_of(c).name, "Mox Diamond");
                assert_eq!(g.obj(land).zone, Zone::Graveyard);
            } else {
                assert_eq!(g.obj(c).zone, Zone::Graveyard);
                assert_eq!(g.def_of(c).name, "Sculpting Steel", "its own card there");
                assert_eq!(g.obj(land).zone, Zone::Hand);
            }
        }
    }
}

// ---------------------------------------------------------------- 8. dying together

/// Makes every permanent of `all` die at the next check, all at once (state-based actions, CR
/// 704.3), and resolves the triggers: seat 0's target seat `q`, everyone else's target themselves.
/// Returns how many triggers with a target each seat put on the stack.
fn die_together(g: &mut Game, all: &[ObjId], q: usize) -> Vec<usize> {
    for x in all {
        g.objects[x.0 as usize].damage = 20;
    }
    let c = hand(g, 0, "Opt");
    act(g, Action::Cast(c));
    count_targets(g, q)
}

fn count_targets(g: &mut Game, q: usize) -> Vec<usize> {
    let mut asked = vec![0; g.n_players()];
    run(g, |g: &Game| match g.pending {
        Pending::ChooseTarget(p) => {
            asked[p] += 1;
            player(if p == 0 { q } else { p })
        }
        _ => first(g),
    });
    asked
}

#[test]
fn a_blood_artist_sees_everything_that_dies_with_it() {
    supported("Blood Artist");
    for n in [2, 4] {
        let q = seat(n);
        // Where the Artist stands among the three, by age.
        for at_ in 0..3 {
            let mut g = multi(n);
            let mut all = Vec::new();
            for (i, p) in [0, q, 0].into_iter().enumerate() {
                let name = if i == at_ { "Blood Artist" } else { "Grizzly Bears" };
                let p = if i == at_ { 0 } else { p };
                all.push(put(&mut g, p, name));
            }
            let asked = die_together(&mut g, &all, q);
            for &x in &all {
                assert_eq!(g.obj(x).zone, Zone::Graveyard);
            }
            assert_eq!(
                asked[0], 3,
                "once for each (CR 603.10a), Artist at {at_}, {n} seats"
            );
            assert_eq!((life(&g)[0], life(&g)[q]), (43, 37));
        }
    }
}

#[test]
fn two_blood_artists_dying_together_see_each_other() {
    for n in [2, 4] {
        let q = seat(n);
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0], [0, 2, 1]] {
            let mut g = multi(n);
            let mut all = Vec::new();
            for k in order {
                all.push(match k {
                    0 => put(&mut g, 0, "Blood Artist"),
                    1 => put(&mut g, q, "Blood Artist"),
                    _ => put(&mut g, q, "Grizzly Bears"),
                });
            }
            let asked = die_together(&mut g, &all, q);
            assert_eq!((asked[0], asked[q]), (3, 3), "{order:?}, {n} seats");
            assert_eq!((life(&g)[0], life(&g)[q]), (43, 37));
        }
    }
}

#[test]
fn a_stolen_blood_artist_works_for_whoever_controlled_it() {
    for n in [2, 4] {
        let q = seat(n);
        for older in [true, false] {
            let mut g = multi(n);
            let mut all = Vec::new();
            if !older {
                all.push(put(&mut g, q, "Grizzly Bears"));
            }
            let artist = put(&mut g, q, "Blood Artist"); // seat q's card
            g.objects[artist.0 as usize].controller = 0;
            all.push(artist);
            if older {
                all.push(put(&mut g, q, "Grizzly Bears"));
            }
            let asked = die_together(&mut g, &all, q);
            assert_eq!(asked[0], 2, "older {older}: its last controller's (CR 603.3a)");
            assert_eq!(asked[q], 0);
            assert_eq!(g.obj(artist).zone, Zone::Graveyard);
            assert!(g.players[q].graveyard.contains(&artist), "its owner's graveyard");
        }
    }
}

#[test]
fn tokens_count_and_creatures_that_survive_dont() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let mut all = vec![put(&mut g, 0, "Blood Artist")];
        for i in 0..4 {
            all.push(put(&mut g, q, "Grizzly Bears"));
            let turn = g.turn;
            let o = &mut g.objects[all[i + 1].0 as usize];
            match i {
                0 | 1 => o.copy_token = true,
                2 => o.granted = Keywords::INDESTRUCTIBLE,
                _ => o.regen_shields = (turn, 1),
            }
        }
        let asked = die_together(&mut g, &all, q);
        assert_eq!(asked[0], 3, "itself and two tokens");
        for i in [3, 4] {
            assert_eq!(g.obj(all[i]).zone, Zone::Battlefield);
        }
        assert_eq!((life(&g)[0], life(&g)[q]), (43, 37));
    }
}

#[test]
fn a_doubler_or_suppressor_dying_too_still_applies() {
    for n in [2, 4] {
        let q = seat(n);
        for (name, times) in [("Teysa Karlov", 6), ("Hushbringer", 0)] {
            supported(name);
            for first_in in [true, false] {
                let mut g = multi(n);
                let mut all = Vec::new();
                if first_in {
                    all.push(put(&mut g, 0, name));
                }
                all.push(put(&mut g, 0, "Blood Artist"));
                all.push(put(&mut g, q, "Grizzly Bears"));
                if !first_in {
                    all.push(put(&mut g, 0, name));
                }
                let asked = die_together(&mut g, &all, q);
                assert_eq!(asked[0], times, "{name} first {first_in}, {n} seats");
            }
        }
    }
}

#[test]
fn a_once_each_turn_ability_dying_too_is_doubled_once() {
    for n in [2, 4] {
        for doubled in [false, true] {
            let mut g = multi(n);
            let all = [
                put(&mut g, 0, "G'raha Tia"),
                put(&mut g, 0, "Grizzly Bears"),
                put(&mut g, 0, "Grizzly Bears"),
            ];
            if doubled {
                put(&mut g, 0, "Teysa Karlov"); // stays
            }
            let drawn = g.draws_this_turn[0];
            die_together(&mut g, &all, seat(n));
            // One card for Opt, and one for each time G'raha's ability acts.
            let times = if doubled { 2 } else { 1 };
            assert_eq!(
                g.draws_this_turn[0] - drawn,
                1 + times,
                "doubled {doubled}, {n} seats"
            );
        }
    }
}

#[test]
fn deaths_nothing_dying_looks_at_keep_their_order() {
    // The Artist stays: its triggers and the graveyard are in the order they always were.
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        put(&mut g, 0, "Blood Artist");
        let all: Vec<ObjId> = ["Elvish Visionary", "Grizzly Bears"]
            .iter()
            .map(|x| put(&mut g, q, x))
            .collect();
        let asked = die_together(&mut g, &all, q);
        assert_eq!(asked[0], 2);
        assert_eq!(g.players[q].graveyard, all);
    }
}

/// core_changed, where lane mass and this fix meet: "destroy all" goes through
/// game/w4c_mass.rs, lethal damage and toughness 0 through the state-based actions.
#[test]
fn a_mass_destruction_and_state_based_deaths_count_the_same() {
    supported("Iridian Maelstrom");
    supported("Eyeblight Massacre");
    for n in [2, 4] {
        let q = seat(n);
        for spell in ["Iridian Maelstrom", "Eyeblight Massacre"] {
            for artist_first in [true, false] {
                let mut g = multi(n);
                if artist_first {
                    put(&mut g, 0, "Blood Artist");
                }
                put(&mut g, 0, "Grizzly Bears");
                put(&mut g, q, "Grizzly Bears");
                if !artist_first {
                    put(&mut g, 0, "Blood Artist");
                }
                let c = hand(&mut g, 0, spell);
                act(&mut g, Action::Cast(c));
                let asked = count_targets(&mut g, q);
                assert_eq!(asked[0], 3, "{spell}, artist first {artist_first}, {n} seats");
                assert_eq!((life(&g)[0], life(&g)[q]), (43, 37));
            }
        }
    }
}

// ---------------------------------------------------------------- 10. once each turn, doubled

/// Roaming Throne for seat 0, the type `t` chosen.
fn throne(g: &mut Game, t: &str) {
    let x = put(g, 0, "Roaming Throne");
    g.objects[x.0 as usize].chosen_type = Some(t.to_string());
}

/// Casts `name` for seat 0, aimed at `target` if there's a choice, and resolves everything.
fn cast_at(g: &mut Game, name: &str, target: Option<ObjId>) {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, want(target.map(at).into_iter().collect()));
}

/// What makes `card` trigger for seat 0, once.
fn once_a_turn_event(g: &mut Game, card: &str) {
    match card {
        "Elvish Warmaster" => cast_at(g, "Elvish Visionary", None),
        "Ingenious Smith" | "Sarah Jane Smith" => cast_at(g, "Sol Ring", None),
        "Crossbones, Malicious Mercenary" => cast_at(g, "Agents of HYDRA", None),
        "Saheeli, Consul of Oversight" => cast_at(g, "Opt", None),
        "Vash, Freelance Archaeologist" | "Fang, Fearless l'Cie" => {
            let bear = graveyard(g, 0, "Grizzly Bears");
            cast_at(g, "Regrowth", Some(bear));
            assert_eq!(g.obj(bear).zone, Zone::Hand);
        }
        "Bloombrute" | "G'raha Tia" => {
            let bear = put(g, 0, "Grizzly Bears");
            let spell = if card == "Bloombrute" {
                "Swords to Plowshares"
            } else {
                "Lightning Bolt"
            };
            cast_at(g, spell, Some(bear));
            assert_ne!(g.obj(bear).zone, Zone::Battlefield);
        }
        "Kwia Vigorbloom" => once_a_turn_event(g, "Bloombrute"), // you gain life
        "Hologram Stalker" => once_a_turn_event(g, "Vash, Freelance Archaeologist"),
        "Prudent Fateseer // Peer Review" => cast_at(g, "Opt", None),
        "Moon Girl and Devil Dinosaur" => cast_at(g, "Sol Ring", None),
        "Flying Octobot" => cast_at(g, "Agents of HYDRA", None),
        "Mary Jane Watson" => cast_at(g, "Attercop", None),
        "Sand Scout" => {
            supported("Thought Scour"); // two Plains from the library
            let c = hand(g, 0, "Thought Scour");
            cast_with(g, c, want(vec![player(0)]));
        }
        "Tolls of War" => {
            supported("Village Rites");
            let bear = put(g, 0, "Grizzly Bears");
            let c = hand(g, 0, "Village Rites");
            act(g, Action::CastWith(c, bear)); // the sacrificed one
            settle(g);
            assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        }
        _ => unreachable!("{card}"),
    }
}

/// How often the ability of `card` (`x`) has acted, up to a constant.
fn once_a_turn_acts(g: &Game, card: &str, x: ObjId) -> i32 {
    match card {
        "Elvish Warmaster" => tokens(g, 0, "Elf Warrior").len() as i32,
        "Ingenious Smith" | "Crossbones, Malicious Mercenary" => g.obj(x).counters,
        "Sarah Jane Smith" => tokens(g, 0, "Clue").len() as i32,
        "Saheeli, Consul of Oversight" => tokens(g, 0, "Thopter").len() as i32,
        "Flying Octobot" => g.obj(x).counters,
        "Prudent Fateseer // Peer Review" => g.power(x),
        "Kwia Vigorbloom" | "Hologram Stalker" | "Sand Scout" | "Tolls of War" => {
            g.permanents(0).filter(|&t| g.is_token(t)).count() as i32
        }
        _ => g.draws_this_turn[0] as i32,
    }
}

#[test]
fn a_doubled_once_each_turn_ability_acts_twice_the_first_time_only() {
    let (pan, delney, teysa) = ("Panharmonicon", "Delney, Streetwise Lookout", "Teysa Karlov");
    for n in [2, 4] {
        for (card, doubler) in [
            ("Elvish Warmaster", pan),
            ("Elvish Warmaster", delney),
            ("Ingenious Smith", pan),
            ("Crossbones, Malicious Mercenary", pan),
            ("Sarah Jane Smith", delney),
            ("Vash, Freelance Archaeologist", delney),
            ("Fang, Fearless l'Cie", delney),
            ("Saheeli, Consul of Oversight", "Human"),
            ("Bloombrute", "Plant"),
            ("G'raha Tia", "Cat"),
            ("G'raha Tia", teysa),
            // Those that share the effect.
            ("Sand Scout", delney),
            ("Hologram Stalker", delney),
            ("Mary Jane Watson", pan),
            ("Kwia Vigorbloom", "Sphinx"),
            ("Prudent Fateseer // Peer Review", delney),
            ("Moon Girl and Devil Dinosaur", pan),
            ("Flying Octobot", pan),
            // Not a doubler for an enchantment's trigger: the ability still acts once.
            ("Tolls of War", delney),
        ] {
            supported(card);
            for doubled in [false, true] {
                let mut g = multi(n);
                let x = put(&mut g, 0, card);
                if doubled {
                    match doubler {
                        "Human" | "Plant" | "Cat" | "Sphinx" => throne(&mut g, doubler),
                        _ => {
                            supported(doubler);
                            put(&mut g, 0, doubler);
                        }
                    }
                }
                let times = if doubled && card != "Tolls of War" { 2 } else { 1 };
                let what = format!("{card}, {doubler} {doubled}, {n} seats");
                let acted = |g: &mut Game| {
                    let (before, lives) = (once_a_turn_acts(g, card, x), life(g));
                    once_a_turn_event(g, card);
                    let acts = once_a_turn_acts(g, card, x) - before;
                    if card.starts_with("Crossbones") {
                        for q in 1..n {
                            assert_eq!(lives[q] - life(g)[q], 2 * acts, "{what}: each opponent");
                        }
                    }
                    if card.starts_with("Fang") {
                        assert_eq!(lives[0] - life(g)[0], acts, "{what}: life");
                    }
                    acts
                };
                assert_eq!(acted(&mut g), times, "{what}: the first time");
                assert_eq!(acted(&mut g), 0, "{what}: not again this turn");
                turn_of(&mut g, 3 + n as u32, 0);
                assert_eq!(acted(&mut g), times, "{what}: the next turn");
            }
        }
    }
}

#[test]
fn two_doublers_make_a_once_each_turn_ability_act_three_times() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Elvish Warmaster");
        put(&mut g, 0, "Panharmonicon");
        put(&mut g, 0, "Delney, Streetwise Lookout");
        cast_at(&mut g, "Elvish Visionary", None);
        assert_eq!(
            tokens(&g, 0, "Elf Warrior").len(),
            3,
            "once, and once more for each (CR 603.2d)"
        );
        cast_at(&mut g, "Elvish Visionary", None);
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 3);
    }
}

#[test]
fn a_later_event_with_the_doubled_triggers_on_the_stack_adds_nothing() {
    for n in [2, 4] {
        for doubled in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Saheeli, Consul of Oversight");
            if doubled {
                throne(&mut g, "Human");
            }
            let first_opt = hand(&mut g, 0, "Opt");
            act(&mut g, Action::Cast(first_opt));
            let mut guard = 0;
            while g.obj(first_opt).zone != Zone::Graveyard || g.pending != Pending::Priority(0) {
                guard += 1;
                assert!(guard < 50, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(g.items.len(), if doubled { 2 } else { 1 }, "waiting on the stack");
            cast_at(&mut g, "Opt", None);
            assert_eq!(tokens(&g, 0, "Thopter").len(), if doubled { 2 } else { 1 });
        }
    }
}

#[test]
fn donals_copy_is_made_once_with_a_doubler_too() {
    supported("Donal, Herald of Wings");
    supported("Harmonic Prodigy");
    for n in [2, 4] {
        for doubled in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Donal, Herald of Wings");
            if doubled {
                put(&mut g, 0, "Harmonic Prodigy"); // Donal is a Wizard
            }
            for _ in 0..2 {
                let s = hand(&mut g, 0, "Sphinx of False Conclusions");
                cast_with(&mut g, s, yes_or_first);
            }
            assert_eq!(
                tokens(&g, 0, "Sphinx of False Conclusions").len(),
                1,
                "doubled {doubled}"
            );
        }
    }
}

#[test]
fn do_this_only_once_each_turn_isnt_doubled() {
    supported("Deep Gnome Terramancer");
    supported("Assassin's Trophy");
    for n in [2, 4] {
        for doubled in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Deep Gnome Terramancer");
            if doubled {
                put(&mut g, 0, "Delney, Streetwise Lookout");
            }
            let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
            let before = lands(&g);
            for _ in 0..2 {
                let theirs = named(&g, seat(n), "Swamp")[0];
                let c = hand(&mut g, 0, "Assassin's Trophy");
                act(&mut g, Action::Cast(c));
                run(&mut g, |g: &Game| {
                    let l = g.legal_actions();
                    let land = Action::Target(Target::Object(theirs));
                    if l.contains(&land) {
                        land
                    } else {
                        yes_or_first(g)
                    }
                });
                assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
            }
            assert_eq!(lands(&g), before + 1, "one Plains (CR 603.2h), doubled {doubled}");
        }
    }
}

// ---------------------------------------------------------------- 11. triggers added late

/// The Auras attached to `x`.
fn auras_on(g: &Game, x: ObjId) -> usize {
    g.permanents(g.obj(x).controller)
        .filter(|&a| g.obj(a).attached_to.is_some_and(|(c, _)| c == x))
        .count()
}

#[test]
fn light_paws_trigger_is_doubled_and_stopped_like_any_entering() {
    const PAWS: &str = "Light-Paws, Emperor's Voice";
    const NORN: &str = "Elesh Norn, Mother of Machines";
    supported(PAWS);
    for n in [2, 4] {
        for (who, extra, found) in [
            (0, None, 1),
            (0, Some("Yarok, the Desecrated"), 2),
            (0, Some(NORN), 2),
            (0, Some("Panharmonicon"), 1), // artifacts and creatures only
            (seat(n), Some("Yarok, the Desecrated"), 1),
            (seat(n), Some(NORN), 0),
        ] {
            let mut g = multi(n);
            let paws = put(&mut g, 0, PAWS);
            let bears = put(&mut g, 0, "Grizzly Bears");
            if let Some(x) = extra {
                supported(x);
                put(&mut g, who, x);
            }
            for aura in ["Hyena Umbra", "Flickering Ward", "Ethereal Armor"] {
                supported(aura);
                g.add_card(0, cid(aura), Zone::Library);
            }
            let mantle = hand(&mut g, 0, "Spirit Mantle");
            cast_with(&mut g, mantle, |g: &Game| {
                let l = g.legal_actions();
                if l.contains(&at(bears)) {
                    at(bears)
                } else {
                    yes_or_first(g)
                }
            });
            let what = format!("{extra:?} of seat {who}, {n} seats");
            assert_eq!(auras_on(&g, bears), 1, "{what}");
            assert_eq!(auras_on(&g, paws), found, "{what}");
        }
    }
}

#[test]
fn twilight_diviner_entering_with_others_is_doubled_and_stopped() {
    supported("Rise of the Dark Realms");
    for n in [2, 4] {
        for (who, extra, copies) in [
            (0, None, 1),
            (0, Some("Panharmonicon"), 2),
            (0, Some("Yarok, the Desecrated"), 2),
            (0, Some("Torpor Orb"), 0),
            (seat(n), Some("Yarok, the Desecrated"), 1),
            (seat(n), Some("Elesh Norn, Mother of Machines"), 0),
        ] {
            // The Diviner moved last, in the middle and first: all of them enter together.
            for at_ in 0..3 {
                let mut g = multi(n);
                if let Some(x) = extra {
                    supported(x);
                    put(&mut g, who, x);
                }
                for i in 0..3 {
                    let name = if i == at_ {
                        "Twilight Diviner"
                    } else {
                        "Grizzly Bears"
                    };
                    graveyard(&mut g, 0, name);
                }
                let rise = hand(&mut g, 0, "Rise of the Dark Realms");
                cast_with(&mut g, rise, no_or_first);
                let what = format!("{extra:?} of seat {who}, Diviner at {at_}, {n} seats");
                assert_eq!(named(&g, 0, "Twilight Diviner").len(), 1, "{what}");
                assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2 + copies, "{what}");
                assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), copies, "{what}");
            }
        }
    }
}

// ---------------------------------------------------------------- 12. dredge and doubled draws

const DRAW_DOUBLERS: [&str; 2] = ["Alhammarret's Archive", "Teferi's Ageless Insight"];

/// Resolves everything, answering the `i`th dredge question with `dredge(i)` (`None`: no dredge);
/// how many were asked. More than 40 is a failure, so it can't hang.
fn run_dredging(g: &mut Game, dredge: impl Fn(usize) -> Option<ObjId>) -> usize {
    let mut asked = 0;
    run(g, |g: &Game| {
        if !matches!(g.decision, Some(Decision::Dredge { .. })) {
            return first(g);
        }
        assert!(asked < 40, "dredge is offered again and again");
        asked += 1;
        dredge(asked - 1).map_or(Action::No, Action::Pick)
    });
    asked
}

/// Casts `spell` for seat 0 and resolves everything: (dredge questions, cards more in hand than
/// just after the cast, cards fewer in the library).
fn draw_with(g: &mut Game, spell: &str, dredge: impl Fn(usize) -> Option<ObjId>) -> (usize, usize, usize) {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
    let asked = run_dredging(g, dredge);
    (
        asked,
        g.players[0].hand.len() - cards,
        library - g.players[0].library.len(),
    )
}

/// Seat 0 with `doubler` on the battlefield and Life from the Loam (dredge 3) in the graveyard.
fn doubled_with_loam(n: usize, doubler: &str) -> (Game, ObjId) {
    supported(doubler);
    supported("Life from the Loam");
    let mut g = multi(n);
    put(&mut g, 0, doubler);
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    (g, loam)
}

#[test]
fn declining_dredge_every_time_draws_twice_as_many_cards() {
    for n in [2, 4] {
        for doubler in DRAW_DOUBLERS {
            // Each draw is asked about, and then each of the two it becomes (CR 614.5, 616.1).
            for (spell, draws) in [("Elvish Visionary", 1), ("Night's Whisper", 2), ("Harmonize", 3)] {
                let (mut g, loam) = doubled_with_loam(n, doubler);
                let got = draw_with(&mut g, spell, |_| None);
                assert_eq!(got, (3 * draws, 2 * draws, 2 * draws), "{doubler}, {spell}");
                assert_eq!(g.obj(loam).zone, Zone::Graveyard);
            }
        }
    }
}

#[test]
fn dredging_one_of_the_doubled_draws_leaves_the_others_doubled_once() {
    for n in [2, 4] {
        for doubler in DRAW_DOUBLERS {
            // Night's Whisper's two draws: Loam replaces the whole first draw (question 0), one of
            // the two it became (1, 2), the whole second draw (3), or one of its two (4, 5).
            for (k, drawn) in [(0, 2), (1, 3), (2, 3), (3, 2), (4, 3), (5, 3)] {
                let (mut g, loam) = doubled_with_loam(n, doubler);
                let got = draw_with(&mut g, "Night's Whisper", |i| (i == k).then_some(loam));
                // Loam comes back to the hand and mills three; it isn't in the graveyard any more.
                assert_eq!(got, (k + 1, drawn + 1, drawn + 3), "{doubler}, question {k}");
                assert_eq!(g.obj(loam).zone, Zone::Hand);
            }
        }
    }
}

#[test]
fn with_two_dredge_cards_the_other_half_of_a_doubled_draw_asks_too() {
    supported("Dakmor Salvage");
    for n in [2, 4] {
        for doubler in DRAW_DOUBLERS {
            // The draw isn't dredged; the first of its two is, the second isn't: one card drawn.
            let (mut g, loam) = doubled_with_loam(n, doubler);
            let salvage = graveyard(&mut g, 0, "Dakmor Salvage");
            let got = draw_with(&mut g, "Elvish Visionary", |i| (i == 1).then_some(loam));
            assert_eq!(got, (3, 1 + 1, 1 + 3), "{doubler}");
            assert_eq!(g.obj(salvage).zone, Zone::Graveyard);
            // Both dredged: no card drawn.
            let (mut g, loam) = doubled_with_loam(n, doubler);
            let salvage = graveyard(&mut g, 0, "Dakmor Salvage");
            let got = draw_with(&mut g, "Elvish Visionary", |i| {
                [None, Some(loam), Some(salvage)][i]
            });
            assert_eq!(got, (3, 2, 3 + 2), "{doubler}");
        }
    }
}

#[test]
fn an_extra_draw_in_the_draw_step_is_doubled_once_with_dredge() {
    supported("Howling Mine");
    for n in [2, 4] {
        for doubler in DRAW_DOUBLERS {
            for dredge in [false, true] {
                let (mut g, loam) = doubled_with_loam(n, doubler);
                put(&mut g, 0, "Howling Mine");
                advance(&mut g, |g| {
                    g.active == 0 && g.turn > 3 && matches!(g.decision, Some(Decision::Dredge { .. }))
                });
                assert_eq!((g.turn, g.step), (3 + n as u32, Step::Draw));
                let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
                act(&mut g, Action::No);
                assert_eq!(
                    g.players[0].hand.len(),
                    cards + 1,
                    "the step's first draw: one card"
                );
                // Howling Mine's draw becomes two; the first of those may be dredged.
                let asked = run_dredging(&mut g, |i| (dredge && i == 1).then_some(loam));
                assert_eq!(asked, if dredge { 2 } else { 3 }, "{doubler}");
                assert_eq!(g.players[0].hand.len(), cards + 3, "{doubler}");
                let gone = if dredge { 1 + 3 + 1 } else { 1 + 2 };
                assert_eq!(library - g.players[0].library.len(), gone, "{doubler}");
            }
        }
    }
}

#[test]
fn a_doubled_draw_goes_on_after_out_of_the_tombs() {
    supported("Out of the Tombs");
    for n in [2, 4] {
        for doubler in DRAW_DOUBLERS {
            let (mut g, _) = doubled_with_loam(n, doubler);
            put(&mut g, 0, "Out of the Tombs");
            let dead = [
                graveyard(&mut g, 0, "Sun Titan"),
                graveyard(&mut g, 0, "Sun Titan"),
            ];
            while g.players[0].library.len() > 3 {
                g.players[0].library.remove(0);
            }
            // Four draws: three cards, then the library is empty and a creature comes back.
            let got = draw_with(&mut g, "Night's Whisper", |_| None);
            assert_eq!(got, (2, 3, 3), "{doubler}: Loam needs three cards to mill");
            let back = dead.iter().filter(|&&c| g.obj(c).zone == Zone::Battlefield);
            assert_eq!(back.count(), 1, "{doubler}");
            assert!(!g.is_over());
        }
    }
}

#[test]
fn notion_thieves_and_doubled_draws_with_dredge_come_to_an_end() {
    supported("Notion Thief");
    for n in [2, 4] {
        let q = seat(n);
        for both in [false, true] {
            let (mut g, _) = doubled_with_loam(n, DRAW_DOUBLERS[0]);
            put(&mut g, q, "Notion Thief");
            put(&mut g, q, DRAW_DOUBLERS[1]);
            graveyard(&mut g, q, "Life from the Loam");
            if both {
                put(&mut g, 0, "Notion Thief");
            }
            let theirs = g.players[q].hand.len();
            let (asked, mine, _) = draw_with(&mut g, "Elvish Visionary", |_| None);
            // Seat `q` draws instead, twice; with a Thief of its own, seat 0 takes that draw back.
            // Every draw on the way is asked about: seat 0's, seat `q`'s, (seat 0's,) and its two.
            let theirs = g.players[q].hand.len() - theirs;
            assert_eq!((asked, mine, theirs), if both { (5, 2, 0) } else { (4, 0, 2) });
        }
    }
    // Two opponents with a Thief: the first in turn order takes the draw, the second takes theirs,
    // and each Thief replaces the draw only once, also after it has waited (CR 614.5).
    let (mut g, _) = doubled_with_loam(4, DRAW_DOUBLERS[0]);
    for q in [1, 2] {
        put(&mut g, q, "Notion Thief");
        put(&mut g, q, DRAW_DOUBLERS[1]);
        graveyard(&mut g, q, "Life from the Loam");
    }
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let (asked, ..) = draw_with(&mut g, "Elvish Visionary", |_| None);
    let more: Vec<usize> = (0..4).map(|p| g.players[p].hand.len() - before[p]).collect();
    assert_eq!((asked, more), (5, vec![0, 0, 2, 0]));
}

#[test]
fn two_different_draw_doublers_make_four_draws_of_one() {
    for n in [2, 4] {
        for dredge_card in [false, true] {
            let mut g = multi(n);
            for doubler in DRAW_DOUBLERS {
                supported(doubler);
                put(&mut g, 0, doubler);
            }
            if dredge_card {
                graveyard(&mut g, 0, "Life from the Loam");
            }
            // CR 614.5: each replacement effect gets only one chance at an event and what it becomes.
            // The first turns one draw into two, and the second still doubles each of those: four,
            // in either order. With a dredge card: asked for the draw, its two, and their four.
            let got = draw_with(&mut g, "Elvish Visionary", |_| None);
            assert_eq!(got, (if dredge_card { 7 } else { 0 }, 4, 4));
            // Another effect's draws later the same turn are doubled anew.
            let got = draw_with(&mut g, "Night's Whisper", |_| None);
            assert_eq!(got, (if dredge_card { 14 } else { 0 }, 8, 8));
        }
    }
}

// ---------------------------------------------------------------- 13. dredge may replace any draw

/// Resolves everything: each dredge question goes to `answer` (the seat asked), anything else gets
/// the first legal answer. How often each seat was asked.
fn run_asking(g: &mut Game, answer: impl Fn(&Game, usize) -> Action) -> Vec<usize> {
    let mut asked = vec![0; g.n_players()];
    run(g, |g: &Game| {
        let Some(&Decision::Dredge { player, .. }) = g.decision.as_ref() else {
            return first(g);
        };
        assert!(
            asked.iter().sum::<usize>() < 40,
            "dredge is offered again and again"
        );
        asked[player] += 1;
        answer(g, player)
    });
    asked
}

fn dredge_asked(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Dredge { .. }))
}

#[test]
fn arcane_denials_draws_are_a_trigger_and_can_be_dredged() {
    supported("Arcane Denial");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let loam = graveyard(&mut g, 0, "Life from the Loam");
        let salvage = graveyard(&mut g, q, "Dakmor Salvage");
        let v = hand(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Cast(v));
        respond(&mut g, q, "Arcane Denial", vec![at(v)]);
        assert_eq!(g.obj(v).zone, Zone::Graveyard, "countered");
        let cards = |g: &Game, p: usize| g.players[p].hand.len();
        advance(&mut g, |g| {
            (g.turn, g.step) == (4, Step::Upkeep) && !g.items.is_empty()
        });
        assert_eq!(g.items.len(), 2, "two delayed triggers (CR 603.7a)");
        assert!(g.items.iter().all(|t| t.controller == q));
        // Counted here: seat 0 discarded down to seven as its turn ended (CR 514.1).
        let (mine, theirs) = (cards(&g, 0), cards(&g, q));
        // Seat 0 dredges the first of its two; seat `q` doesn't dredge its one.
        let mut asked = vec![0; n];
        run(&mut g, |g: &Game| match (&g.decision, &g.pending) {
            (Some(Decision::Dredge { .. }), &Pending::Decide(p)) => {
                asked[p] += 1;
                if p == 0 {
                    Action::Pick(loam)
                } else {
                    Action::No
                }
            }
            (Some(Decision::ChooseNumber { .. }), _) => Action::Amount(2),
            _ => first(g),
        });
        assert_eq!((asked[0], asked[q]), (1, 1));
        assert_eq!(cards(&g, 0), mine + 2, "Loam and a card");
        assert_eq!(cards(&g, q), theirs + 1);
        assert_eq!(g.obj(loam).zone, Zone::Hand);
        assert_eq!(g.obj(salvage).zone, Zone::Graveyard);
        assert_eq!(g.step, Step::Upkeep);
    }
}

/// Arcane Denial, Gatherer ruling of 9/16/2007: "The controller of the countered spell doesn't choose
/// how many cards to draw until the relevant ability resolves. The player may draw 0, 1, or 2 cards.
/// They choose the number before drawing any cards."
#[test]
fn arcane_denial_lets_the_countered_player_choose_how_many_to_draw() {
    supported("Narset, Parter of Veils");
    for n in [2, 4] {
        let q = seat(n);
        for (narset, choice) in [(false, 0), (false, 1), (false, 2), (true, 1)] {
            let mut g = multi(n);
            if narset {
                let x = put(&mut g, q, "Narset, Parter of Veils");
                g.objects[x.0 as usize].loyalty = 5;
            }
            let v = hand(&mut g, 0, "Elvish Visionary");
            act(&mut g, Action::Cast(v));
            respond(&mut g, q, "Arcane Denial", vec![at(v)]);
            advance(&mut g, |g| {
                (g.turn, g.step) == (4, Step::Upkeep) && !g.items.is_empty()
            });
            assert!(g.decision.is_none(), "not asked before it resolves");
            let hands = |g: &Game| (g.players[0].hand.len(), g.players[q].hand.len());
            let (mine, theirs) = hands(&g);
            let mut asked = 0;
            run(&mut g, |g: &Game| {
                let Some(Decision::ChooseNumber { min, max, .. }) = g.decision else {
                    return first(g);
                };
                asked += 1;
                assert_eq!(g.pending, Pending::Decide(0), "the countered spell's controller");
                assert_eq!((min, max), (0, if narset { 1 } else { 2 }), "CR 121.2b");
                assert_eq!(g.players[0].hand.len(), mine, "before any card is drawn");
                Action::Amount(choice)
            });
            assert_eq!(asked, 1, "once, for both cards");
            assert_eq!(hands(&g), (mine + choice as usize, theirs + 1), "{n} seats");
            assert_eq!(g.step, Step::Upkeep);
        }
    }
}

#[test]
fn draws_instead_of_combat_damage_can_be_dredged() {
    supported("Sokrates, Athenian Teacher");
    supported("Llanowar Tribe");
    for n in [2, 4] {
        for dredge in [false, true] {
            let q = seat(n);
            let mut g = multi(n);
            let s = put(&mut g, 0, "Sokrates, Athenian Teacher");
            let tribe = put(&mut g, 0, "Llanowar Tribe"); // 3/3: one card each
            let loam = graveyard(&mut g, 0, "Life from the Loam");
            let salvage = graveyard(&mut g, q, "Dakmor Salvage");
            act(&mut g, Action::Activate(s, 0));
            act(&mut g, at(tribe));
            settle(&mut g);
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let attack = if n > 2 {
                Action::AttackPlayer(tribe, q)
            } else {
                Action::Attack(tribe)
            };
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            let (mine, theirs) = (g.players[0].hand.len(), g.players[q].hand.len());
            advance(&mut g, |g| dredge_asked(g) || g.step == Step::Main2);
            assert!(dredge_asked(&g), "the attacker's controller is asked first");
            let asked = run_asking(&mut g, |_, p| match (dredge, p) {
                (false, _) => Action::No,
                (true, 0) => Action::Pick(loam),
                (true, _) => Action::Pick(salvage),
            });
            assert_eq!((asked[0], asked[q]), (1, 1));
            assert_eq!(
                g.pending,
                Pending::Priority(0),
                "then the active player has priority"
            );
            assert_eq!(
                (g.players[0].hand.len(), g.players[q].hand.len()),
                (mine + 1, theirs + 1)
            );
            let back = |x: ObjId| g.obj(x).zone == Zone::Hand;
            assert_eq!((back(loam), back(salvage)), (dredge, dredge));
            assert_eq!(life(&g), vec![40; n], "prevented");
        }
    }
}

#[test]
fn a_draw_a_notion_thief_takes_can_be_dredged() {
    supported("Notion Thief");
    for n in [2, 4] {
        let q = seat(n);
        for dredge in [false, true] {
            let mut g = multi(n);
            put(&mut g, q, "Notion Thief");
            let loam = graveyard(&mut g, q, "Life from the Loam");
            let c = hand(&mut g, 0, "Night's Whisper");
            act(&mut g, Action::Cast(c));
            let (mine, theirs) = (g.players[0].hand.len(), g.players[q].hand.len());
            let asked = run_asking(
                &mut g,
                |_, _| if dredge { Action::Pick(loam) } else { Action::No },
            );
            assert_eq!(g.players[0].hand.len(), mine);
            assert_eq!(g.players[q].hand.len(), theirs + 2);
            assert_eq!(asked[q], if dredge { 1 } else { 2 });
            assert_eq!(g.obj(loam).zone == Zone::Hand, dredge);
        }
    }
}

#[test]
fn senseis_divining_top_draws_or_dredges_and_then_goes_on_top() {
    supported("Sensei's Divining Top");
    for n in [2, 4] {
        for doubled in [false, true] {
            for dredge in [false, true] {
                let mut g = multi(n);
                let top = put(&mut g, 0, "Sensei's Divining Top");
                let loam = graveyard(&mut g, 0, "Life from the Loam");
                if doubled {
                    put(&mut g, 0, DRAW_DOUBLERS[0]);
                }
                act(&mut g, Action::Activate(top, 1));
                let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
                let asked = run_asking(
                    &mut g,
                    |_, _| if dredge { Action::Pick(loam) } else { Action::No },
                );
                let draws = if doubled { 2 } else { 1 };
                assert_eq!(asked[0], if dredge || !doubled { 1 } else { 3 });
                assert_eq!(g.players[0].hand.len(), cards + if dredge { 1 } else { draws });
                assert_eq!(g.obj(loam).zone == Zone::Hand, dredge);
                assert_eq!(g.players[0].library.last(), Some(&top), "on top after the draw");
                let gone = if dredge { 3 } else { draws };
                assert_eq!(g.players[0].library.len(), library - gone + 1);
            }
        }
    }
}

#[test]
fn communal_brewing_counts_only_cards_really_drawn() {
    supported("Communal Brewing");
    for n in [2, 4] {
        let q = seat(n);
        // Seat `q` has a dredge card (`Some(whether it dredges)`) or none, and may double its draws.
        for (loam, doubled, drawn) in [
            (None, false, 1),
            (Some(false), false, 1),
            (Some(true), false, 0),
            (Some(false), true, 2),
        ] {
            let mut g = multi(n);
            if doubled {
                put(&mut g, q, DRAW_DOUBLERS[0]);
            }
            let card = loam.map(|_| graveyard(&mut g, q, "Life from the Loam"));
            let brew = hand(&mut g, 0, "Communal Brewing");
            act(&mut g, Action::Cast(brew));
            let mut choose = want((1..n).map(player).collect());
            run(&mut g, |g: &Game| {
                if !dredge_asked(g) {
                    return choose(g); // every opponent
                }
                assert_eq!(g.obj(brew).kind_counters, 0, "the counters come after the draws");
                match (loam, card) {
                    (Some(true), Some(c)) => Action::Pick(c),
                    _ => Action::No,
                }
            });
            let others = n as i32 - 2;
            assert_eq!(
                g.obj(brew).kind_counters,
                1 + others + drawn,
                "{loam:?} {doubled}"
            );
        }
    }
}

#[test]
fn mad_wizards_lair_offers_only_the_cards_drawn() {
    supported("Nadaar, Selfless Paladin");
    for n in [2, 4] {
        for dredge in [None, Some(false), Some(true)] {
            let mut g = multi(n);
            // From the top: Sun Titan, Plains, Grizzly Bears; or the three milled, then those.
            let mut cards = vec!["Grizzly Bears", "Plains", "Sun Titan"];
            if dredge == Some(true) {
                cards.extend(["Plains"; 3]);
            }
            let ids: Vec<ObjId> = cards
                .iter()
                .map(|c| g.add_card(0, cid(c), Zone::Library))
                .collect();
            assert_eq!(g.players[0].library.last(), ids.last());
            let loam = dredge.map(|_| graveyard(&mut g, 0, "Life from the Loam"));
            let held = hand(&mut g, 0, "Lightning Bolt");
            g.venture[0] = Some((bolt_core::Dungeon::MadMage, 7)); // Deep Mines: next is the Lair
            let nadaar = hand(&mut g, 0, "Nadaar, Selfless Paladin");
            act(&mut g, Action::Cast(nadaar));
            let asked = run_asking(&mut g, |_, _| match (dredge, loam) {
                (Some(true), Some(c)) => Action::Pick(c), // the first of the three draws
                _ => Action::No,
            });
            assert_eq!(asked[0], [0, 3, 1][dredge.map_or(0, |d| 1 + usize::from(d))]);
            assert_eq!(g.pending, Pending::FreeCast(0), "{dredge:?}");
            let free: Vec<ObjId> = g
                .legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::Cast(c) => Some(c),
                    _ => None,
                })
                .collect();
            // Dredging takes one of the draws: the Titan and the Plains are drawn, not the Bears.
            assert!(free.contains(&ids[2]), "Sun Titan");
            assert_eq!(free.contains(&ids[0]), dredge != Some(true), "Grizzly Bears");
            assert!(
                !free.contains(&held) && !loam.is_some_and(|c| free.contains(&c)),
                "not drawn"
            );
            let lands = tapped_lands(&g, 0);
            act(&mut g, Action::Cast(ids[2]));
            settle(&mut g);
            assert_eq!(g.obj(ids[2]).zone, Zone::Battlefield);
            assert_eq!(tapped_lands(&g, 0), lands, "without paying its mana cost");
        }
    }
}
