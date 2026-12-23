//! Cards push 4, core lane counters3. Scripts in src/scripts/w4_c_counters3.rs. Helpers copied from
//! tests/w4_c_counters2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cCounters3Ask;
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn kinds(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

fn set_kinds(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].kind_counters = n;
}

/// Answers `want` in order as each becomes legal, else the first legal action.
fn answers(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if left.first().is_some_and(|a| l.contains(a)) {
            left.remove(0)
        } else {
            l[0]
        }
    }
}

/// The tables every card is tested at: seats, and the opponent the test uses.
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 2)];

/// What the lane's own question asks now, if that's what's being decided.
fn asked(g: &Game) -> Option<W4cCounters3Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cCounters3(ask),
            ..
        }) => Some(ask),
        _ => None,
    }
}

/// `name` on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Seat 0 activates ability `n` of `id` with its basics untapped, and everything resolves.
fn use_ability(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    activate(g, id, n, f);
}

#[test]
fn every_lane_w4_c_counters3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COUNTERS3_SCRIPTED {
        supported(name);
    }
}

/// A game without this lane's cards never turns its hooks on, and plays the same cards as before.
#[test]
fn other_cards_play_as_before() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let memnite = cast(&mut g, "Memnite", first);
        let warden = cast(&mut g, "Soul Warden", first);
        zap(&mut g, "Shock", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!((g.obj(memnite).counters, g.obj(warden).counters), (0, 0));
        assert_eq!(rad(&g), vec![0; n]);
        assert!(!g.w4cc3.on);
    }
}

// ---- Dark Depths ----

#[test]
fn dark_depths_thaws_into_marit_lage() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let depths = hand(&mut g, 0, "Dark Depths");
        act(&mut g, Action::PlayLand(depths));
        settle(&mut g);
        assert_eq!(kinds(&g, depths), 10);
        for left in (1..10).rev() {
            use_ability(&mut g, depths, 0, first);
            assert_eq!(kinds(&g, depths), left);
            assert_eq!(g.obj(depths).zone, Zone::Battlefield);
        }
        use_ability(&mut g, depths, 0, first);
        assert_eq!(g.obj(depths).zone, Zone::Graveyard);
        let lage = tokens(&g, 0, "Marit Lage");
        assert_eq!(lage.len(), 1);
        assert_eq!((g.power(lage[0]), g.toughness(lage[0])), (20, 20));
        assert!(g.types_of(lage[0]).legendary);
        assert_eq!(g.colors_of(lage[0]), [false, false, true, false, false]);
        for k in [Keywords::FLYING, Keywords::INDESTRUCTIBLE] {
            assert!(g.keywords(lage[0]).has(k));
        }
    }
}

/// "Enters with ten ice counters": an effect puts them, so Doubling Season doubles them (CR 614.1c).
#[test]
fn dark_depths_enters_with_twenty_beside_doubling_season() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        let depths = hand(&mut g, 0, "Dark Depths");
        act(&mut g, Action::PlayLand(depths));
        settle(&mut g);
        assert_eq!(kinds(&g, depths), 20);
    }
}

/// A copy has the ability and no counters, so it triggers at once, and only once (CR 603.8, 707.2).
#[test]
fn a_copy_of_dark_depths_has_no_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let depths = put(&mut g, q, "Dark Depths");
        set_kinds(&mut g, depths, 10);
        let stage = put(&mut g, 0, "Thespian's Stage");
        act(&mut g, Action::Activate(stage, 0));
        run(&mut g, pick(vec![obj(depths)]));
        assert_eq!(g.obj(stage).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Marit Lage").len(), 1);
        assert_eq!((g.obj(depths).zone, kinds(&g, depths)), (Zone::Battlefield, 10));
    }
}

// ---- Investigator's Journal ----

#[test]
fn investigators_journal_counts_the_biggest_board() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        for _ in 0..3 {
            put(&mut g, q, "Grizzly Bears");
        }
        let journal = cast(&mut g, "Investigator's Journal", first);
        assert_eq!(kinds(&g, journal), 3, "the greatest number, not the total");
        let had = hands(&g)[0];
        use_ability(&mut g, journal, 0, first);
        assert_eq!((kinds(&g, journal), hands(&g)[0]), (2, had + 1));
        assert!(g.obj(journal).tapped);
        set_kinds(&mut g, journal, 0);
        g.objects[journal.0 as usize].tapped = false;
        untap_basics(&mut g);
        assert!(!can(&g, Action::Activate(journal, 0)), "no counter to remove");
        use_ability(&mut g, journal, 1, first);
        assert_eq!((g.obj(journal).zone, hands(&g)[0]), (Zone::Graveyard, had + 2));
    }
}

// ---- Strong, the Brutish Thespian ----

#[test]
fn strong_grows_and_gains_life_from_radiation() {
    for (n, _) in TABLES {
        for strong_stays in [true, false] {
            let mut g = multi(n);
            let strong = put(&mut g, 0, "Strong, the Brutish Thespian");
            zap(&mut g, "Shock", strong, first);
            let mut want = vec![0; n];
            want[0] = 3;
            assert_eq!((g.obj(strong).counters, rad(&g)), (3, want));
            if !strong_stays {
                zap(&mut g, "Murder", strong, first);
            }
            // The draw step takes the first; three nonland cards are milled.
            for _ in 0..4 {
                on_top(&mut g, 0, "Grizzly Bears");
            }
            let mut before = life(&g);
            turn_of(&mut g, 3 + n as u32, 0);
            before[0] += if strong_stays { 3 } else { -3 };
            assert_eq!((life(&g), rad(&g)), (before, vec![0; n]));
        }
    }
}

// ---- Bloatfly Swarm ----

#[test]
fn bloatfly_swarm_turns_damage_into_rad() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let swarm = cast(&mut g, "Bloatfly Swarm", first);
        assert_eq!(g.obj(swarm).counters, 5);
        zap(&mut g, "Shock", swarm, first);
        assert_eq!((g.obj(swarm).counters, g.obj(swarm).damage), (3, 0));
        assert_eq!(rad(&g), vec![2; n], "each player, its controller too");
        // More damage than counters: all of it is prevented, and only what came off counts.
        put(&mut g, 0, "Glorious Anthem");
        zap(&mut g, "Flame Slash", swarm, first);
        assert_eq!((g.obj(swarm).zone, g.obj(swarm).damage), (Zone::Battlefield, 0));
        assert_eq!((g.obj(swarm).counters, rad(&g)), (0, vec![5; n]));
        // Without a counter it takes damage as any creature does.
        zap(&mut g, "Shock", swarm, first);
        assert_eq!((g.obj(swarm).zone, rad(&g)), (Zone::Graveyard, vec![5; n]));
        // The rad counters mill, though the Swarm is gone.
        let library = g.players[0].library.len();
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.players[0].library.len(), library - 6, "a draw and five milled");
    }
}

/// Two creatures deal it damage at the same time while it has one counter: both are prevented.
#[test]
fn bloatfly_swarm_prevents_all_of_one_combats_damage() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Glorious Anthem");
        let swarm = put(&mut g, 0, "Bloatfly Swarm");
        plus(&mut g, swarm, 1);
        let hawks = [put(&mut g, q, "Suntail Hawk"), put(&mut g, q, "Suntail Hawk")];
        attack(&mut g, &[(swarm, q)], first);
        let mut guard = 0;
        while !matches!(g.pending, Pending::DeclareBlockers(p) if p == q) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        for blocker in hawks {
            act(
                &mut g,
                Action::Block {
                    blocker,
                    attacker: swarm,
                },
            );
        }
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        assert_eq!((g.obj(swarm).zone, g.obj(swarm).damage), (Zone::Battlefield, 0));
        assert_eq!((g.obj(swarm).counters, rad(&g)), (0, vec![1; n]));
    }
}

// ---- Curator Beastie ----

#[test]
fn curator_beastie_feeds_the_colorless() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Curator Beastie");
        let memnite = cast(&mut g, "Memnite", first);
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert_eq!((g.obj(memnite).counters, g.obj(bear).counters), (2, 0));
        // "That many plus one" sees one event: two and one more (CR 614.5).
        put(&mut g, 0, "Hardened Scales");
        let second = cast(&mut g, "Memnite", first);
        assert_eq!(g.obj(second).counters, 3);
    }
}

#[test]
fn curator_beastie_manifests_dread_entering_and_attacking() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let (other, chosen) = (
            on_top(&mut g, 0, "Savannah Lions"),
            on_top(&mut g, 0, "Grizzly Bears"),
        );
        let beastie = cast(&mut g, "Curator Beastie", answers(vec![Action::Pick(chosen)]));
        assert_eq!(g.obj(other).zone, Zone::Graveyard);
        assert!(g.obj(chosen).face_down);
        // A 2/2 with no color (CR 708.2a), so it enters with the two counters.
        assert_eq!((g.obj(chosen).counters, g.power(chosen)), (2, 4));
        g.objects[beastie.0 as usize].since_turn = 0;
        let next = on_top(&mut g, 0, "Memnite");
        attack(&mut g, &[(beastie, q)], answers(vec![Action::Pick(next)]));
        assert!(g.obj(next).face_down);
        assert_eq!((g.obj(next).zone, g.obj(next).counters), (Zone::Battlefield, 2));
    }
}

// ---- Dearly Departed ----

#[test]
fn dearly_departed_helps_humans_from_the_graveyard() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        graveyard(&mut g, q, "Dearly Departed");
        put(&mut g, 0, "Dearly Departed");
        let first_warden = cast(&mut g, "Soul Warden", first);
        assert_eq!(
            g.obj(first_warden).counters,
            0,
            "not from the battlefield or another graveyard"
        );
        graveyard(&mut g, 0, "Dearly Departed");
        let warden = cast(&mut g, "Soul Warden", first);
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert_eq!((g.obj(warden).counters, g.obj(bear).counters), (1, 0));
        graveyard(&mut g, 0, "Dearly Departed");
        let third = cast(&mut g, "Soul Warden", first);
        assert_eq!(g.obj(third).counters, 2, "one for each");
    }
}

// ---- Skyship Plunderer ----

#[test]
fn skyship_plunderer_adds_one_of_each_kind_to_a_permanent() {
    for (n, q) in TABLES {
        for doubled in [false, true] {
            let mut g = multi(n);
            if doubled {
                put(&mut g, 0, "Doubling Season");
            }
            let pirate = put(&mut g, 0, "Skyship Plunderer");
            let bear = put(&mut g, 0, "Grizzly Bears");
            plus(&mut g, bear, 2);
            g.objects[bear.0 as usize].quest = 1;
            g.objects[bear.0 as usize].keyword_counters = Keywords::FLYING;
            combat(&mut g, &[(pirate, q)], pick(vec![obj(bear)]));
            let more = if doubled { 2 } else { 1 };
            assert_eq!((g.obj(bear).counters, g.obj(bear).quest), (2 + more, 1 + more));
            assert_eq!(g.obj(bear).stun, 0, "no new kind");
            assert_eq!(g.obj(pirate).counters, 0);
        }
    }
}

#[test]
fn skyship_plunderer_adds_one_of_each_kind_to_a_player() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season"); // only for permanents
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        g.players[q].poison = 1;
        g.players[q].energy = 3;
        g.t8.rad[q].0 = 2;
        g.players[0].poison = 1;
        combat(&mut g, &[(pirate, q)], pick(vec![Target::Player(q)]));
        assert_eq!((g.players[q].poison, g.players[q].energy, rad(&g)[q]), (2, 4, 3));
        assert_eq!((g.grpd.experience[q], g.players[0].poison), (0, 1));
    }
}

// ---- Exotic Pets ----

#[test]
fn exotic_pets_share_the_kinds_you_have() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions"));
        plus(&mut g, a, 1);
        plus(&mut g, b, 3);
        g.objects[b.0 as usize].quest = 2;
        g.objects[a.0 as usize].keyword_counters = Keywords::FLYING;
        let foe = put(&mut g, q, "Grizzly Bears");
        g.objects[foe.0 as usize].stun = 1; // not yours
        let mut kinds_asked = Vec::new();
        cast(&mut g, "Exotic Pets", |g| {
            let Some(W4cCounters3Ask::TokenForKind(k)) = asked(g) else {
                return first(g);
            };
            let fish = tokens(g, 0, "Fish");
            assert_eq!(g.legal_actions(), [Action::Pick(fish[0]), Action::Pick(fish[1])]);
            kinds_asked.push(k);
            Action::Pick(fish[usize::from(k != 0)]) // +1/+1 on the first, the rest on the second
        });
        assert_eq!(kinds_asked.len(), 3, "+1/+1, quest and flying: {kinds_asked:?}");
        let fish = tokens(&g, 0, "Fish");
        assert_eq!(fish.len(), 2);
        let on = |x: ObjId| (g.obj(x).counters, g.obj(x).quest, g.obj(x).stun, g.power(x));
        assert_eq!((on(fish[0]), on(fish[1])), ((1, 0, 0, 2), (0, 1, 0, 1)));
        assert!(!g.keywords(fish[0]).has(Keywords::FLYING));
        assert!(g.keywords(fish[1]).has(Keywords::FLYING));
        assert!(fish.iter().all(|&x| g.keywords(x).has(Keywords::UNBLOCKABLE)));
        assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 3));
    }
}

#[test]
fn exotic_pets_without_counters_are_only_fish() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        cast(&mut g, "Exotic Pets", |g| {
            assert_eq!(asked(g), None);
            first(g)
        });
        assert_eq!(tokens(&g, 0, "Fish").len(), 2);
    }
}

// ---- Assemble the Entmoot ----

#[test]
fn assemble_the_entmoot_makes_treefolk_of_the_life_gained() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let moot = put(&mut g, 0, "Assemble the Entmoot");
        let (bear, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears"));
        assert!(g.keywords(bear).has(Keywords::REACH) && !g.keywords(foe).has(Keywords::REACH));
        put(&mut g, 0, "Soul Warden");
        for _ in 0..2 {
            cast(&mut g, "Memnite", first);
        }
        // Soul Warden sees the Treefolk too: X stays what it was as they were created.
        let before = life(&g)[0];
        activate(&mut g, moot, 0, first);
        assert_eq!((g.obj(moot).zone, life(&g)[0]), (Zone::Graveyard, before + 3));
        let trees = tokens(&g, 0, "Treefolk");
        assert_eq!(trees.len(), 3);
        for x in trees {
            assert_eq!((g.power(x), g.toughness(x), g.obj(x).tapped), (2, 2, true));
            assert!(g.obj(x).keyword_counters.has(Keywords::REACH));
            assert!(g.keywords(x).has(Keywords::REACH));
        }
        assert!(!g.keywords(bear).has(Keywords::REACH));
    }
}

// ---- counters an object only has or hasn't: keyword, finality, decayed (CR 122.1b, 122.1h) ----

const RAIDER: &str = "Vorinclex, Monstrous Raider";

/// Answers the first of `want` that's legal, then seat `q` as a target, then `Yes`, then whatever is
/// first.
fn aim(q: usize, want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .chain([Action::Target(Target::Player(q)), Action::Yes])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// `place` puts one counter on what it returns, by an effect of seat 0's; `has` says whether it's
/// there. Doubling Season and seat 0's own Vorinclex make it two, an opponent's Vorinclex none ("half
/// that many, rounded down"). With `report`, All Will Be One deals as much damage as were put.
///
/// Known limit, not checked here: an object doesn't hold that it has two of these, so removing one of
/// them takes the last away (game/w4c_counters3.rs).
fn check_mark(report: bool, place: fn(&mut Game, usize) -> ObjId, has: fn(&Game, ObjId) -> bool) {
    let mut wrong = Vec::new();
    for (n, q) in TABLES {
        for (whose, card, put_on) in [
            (0, "Grizzly Bears", 1),
            (0, "Doubling Season", 2),
            (0, RAIDER, 2),
            (q, RAIDER, 0),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "All Will Be One");
            put(&mut g, whose, card);
            let before = life(&g)[q];
            let x = place(&mut g, q);
            assert_eq!(
                g.obj(x).zone,
                Zone::Battlefield,
                "{n} seats, {card} of seat {whose}"
            );
            let got = (has(&g, x), before - life(&g)[q]);
            let want = (put_on > 0, put_on);
            if got.0 != want.0 || (report && got.1 != want.1) {
                wrong.push(format!(
                    "{n} seats, {card} of seat {whose}: {got:?}, not {want:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_keyword_counter_on_a_target_is_doubled_or_halved() {
    check_mark(
        true,
        |g, q| {
            let bear = put(g, 0, "Grizzly Bears");
            let monkey = graveyard(g, 0, "Alchemist's Assistant");
            act(g, Action::Activate(monkey, 0));
            run(g, aim(q, vec![Action::Target(obj(bear))]));
            bear
        },
        |g, x| g.keywords(x).has(Keywords::LIFELINK),
    );
}

#[test]
fn a_keyword_counter_on_itself_is_doubled_or_halved() {
    check_mark(
        true,
        |g, q| {
            let mai = put(g, 0, "Mai, Jaded Edge");
            activate(g, mai, 0, aim(q, vec![]));
            mai
        },
        |g, x| g.keywords(x).has(Keywords::DOUBLE_STRIKE),
    );
}

#[test]
fn a_chosen_keyword_counter_is_doubled_or_halved() {
    // The loyalty cost puts counters too, so the damage isn't compared.
    check_mark(
        false,
        |g, q| {
            let vivien = put(g, 0, "Vivien, Monsters' Advocate");
            g.objects[vivien.0 as usize].loyalty = 4;
            act(g, Action::Loyalty(vivien, 0));
            run(g, aim(q, vec![Action::Mode(0)]));
            tokens(g, 0, "Beast")[0]
        },
        |g, x| g.keywords(x).has(Keywords::REACH),
    );
}

#[test]
fn a_decayed_counter_is_doubled_or_halved() {
    check_mark(
        true,
        |g, q| {
            let bear = put(g, 0, "Grizzly Bears");
            let demon = graveyard(g, 0, "Rot-Curse Rakshasa");
            act(
                g,
                Action::ActivateX {
                    id: demon,
                    n: 0,
                    victim: None,
                    x: 1,
                },
            );
            run(g, aim(q, vec![Action::Target(obj(bear))]));
            bear
        },
        |g, x| g.obj(x).decayed,
    );
}

#[test]
fn a_creature_returned_with_a_flying_counter() {
    check_mark(
        true,
        |g, q| {
            put(g, 0, "Luminous Broodmoth");
            let bear = put(g, 0, "Grizzly Bears");
            zap(g, "Murder", bear, aim(q, vec![]));
            bear
        },
        |g, x| g.keywords(x).has(Keywords::FLYING),
    );
}

#[test]
fn a_dead_creatures_keyword_counter_is_put_on_another() {
    check_mark(
        true,
        |g, q| {
            put(g, 0, "Host of the Hereafter");
            let elves = put(g, 0, "Llanowar Elves");
            let bear = put(g, 0, "Grizzly Bears");
            g.objects[bear.0 as usize].keyword_counters = Keywords::LIFELINK;
            zap(g, "Murder", bear, aim(q, vec![Action::Target(obj(elves))]));
            elves
        },
        |g, x| g.keywords(x).has(Keywords::LIFELINK),
    );
}

#[test]
fn a_double_strike_counter_goads_only_if_it_was_put() {
    check_mark(
        true,
        |g, q| {
            let bear = put(g, 0, "Grizzly Bears");
            zap(g, "Spectacular Showdown", bear, aim(q, vec![]));
            // "Each creature that had a double strike counter put on it this way."
            let goaded = g.goaded.iter().any(|e| e.0 == bear);
            assert_eq!(goaded, g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
            bear
        },
        |g, x| g.keywords(x).has(Keywords::DOUBLE_STRIKE),
    );
}

#[test]
fn a_spell_cast_to_enter_with_a_finality_counter() {
    check_mark(
        true,
        |g, q| {
            let veteran = graveyard(g, 0, "Hundred-Battle Veteran");
            act(g, Action::CastFromGraveyard(veteran));
            run(g, aim(q, vec![]));
            veteran
        },
        |g, x| g.obj(x).finality,
    );
}

#[test]
fn a_card_returned_with_a_finality_counter() {
    // Meathook Massacre II, and Scavenger's Talent at its third level.
    check_mark(
        true,
        |g, q| {
            put(g, 0, "Meathook Massacre II");
            let bear = put(g, 0, "Grizzly Bears");
            zap(g, "Murder", bear, aim(q, vec![]));
            bear
        },
        |g, x| g.obj(x).finality,
    );
    check_mark(true, talent_returns, |g, x| g.obj(x).finality);
}

/// Scavenger's Talent at its third level returns a Grizzly Bears at seat 0's end step.
fn talent_returns(g: &mut Game, q: usize) -> ObjId {
    let talent = put(g, 0, "Scavenger's Talent");
    use_ability(g, talent, 0, aim(q, vec![]));
    use_ability(g, talent, 1, aim(q, vec![]));
    let bear = graveyard(g, 0, "Grizzly Bears");
    let mut want: Vec<Action> = (0..3).map(|_| Action::Pick(put(g, 0, "Mind Stone"))).collect();
    want.push(Action::Pick(bear));
    drive(g, Step::End, aim(q, want));
    bear
}

#[test]
fn a_card_that_had_a_finality_counter_is_cast_again_without_one() {
    // An object that changes zones is a new object (CR 400.7).
    for (n, q) in TABLES {
        // Meathook Massacre II, cast again the same turn.
        let mut g = multi(n);
        put(&mut g, 0, "Meathook Massacre II");
        let bear = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Murder", bear, aim(q, vec![]));
        assert!(g.obj(bear).finality);
        zap(&mut g, "Unsummon", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Hand);
        untap_basics(&mut g);
        cast_with(&mut g, bear, first);
        assert_eq!(
            (g.obj(bear).zone, g.obj(bear).finality),
            (Zone::Battlefield, false)
        );

        // Scavenger's Talent returns it at the end step, so it's cast on the next turn.
        let mut g = multi(n);
        let bear = talent_returns(&mut g, q);
        assert!(g.obj(bear).finality);
        zap(&mut g, "Unsummon", bear, first);
        turn_of(&mut g, 3 + n as u32, 0);
        untap_basics(&mut g);
        cast_with(&mut g, bear, first);
        assert_eq!(
            (g.obj(bear).zone, g.obj(bear).finality),
            (Zone::Battlefield, false)
        );

        // One cast to enter with it still does.
        let veteran = graveyard(&mut g, 0, "Hundred-Battle Veteran");
        untap_basics(&mut g);
        act(&mut g, Action::CastFromGraveyard(veteran));
        settle(&mut g);
        assert!(g.obj(veteran).finality);
    }
}

#[test]
fn an_exiled_card_put_onto_the_battlefield_with_a_finality_counter() {
    // Emperor of Bones puts +1/+1 counters on itself first, so the damage isn't compared.
    check_mark(
        false,
        |g, q| {
            let emperor = put(g, 0, "Emperor of Bones");
            let angel = graveyard(g, q, "Serra Angel");
            drive(g, Step::Main2, aim(q, vec![Action::Target(obj(angel))]));
            assert_eq!(g.obj(angel).zone, Zone::Exile);
            use_ability(g, emperor, 0, aim(q, vec![Action::Pick(angel)]));
            assert!(
                g.keywords(angel).has(Keywords::HASTE),
                "whatever becomes of the counter"
            );
            angel
        },
        |g, x| g.obj(x).finality,
    );
}

#[test]
fn from_the_catacombs_still_exiles_what_would_leave() {
    // "If that creature would leave the battlefield, exile it instead" holds with or without the
    // corpse counter, so an opponent's Vorinclex may not end it.
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, q, RAIDER);
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "From the Catacombs", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Exile);
    }
}

// ---- proliferating players (CR 701.34a) ----

/// Seat 0 casts Steady Progress and, once it asks, chooses `who`; the choices it offered.
fn proliferate(g: &mut Game, q: usize, who: &[Action]) -> Vec<Action> {
    untap_basics(g);
    let spell = hand(g, 0, "Steady Progress");
    act(g, Action::Cast(spell));
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Proliferate { .. })) {
        guard += 1;
        assert!(guard < 50, "it never asked: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    let offered = g.legal_actions();
    for &a in who {
        act(g, a);
    }
    act(g, Action::Yes);
    run(g, aim(q, vec![]));
    offered
}

/// Seat `p`'s poison, energy, experience and rad counters.
fn on_player(g: &Game, p: usize) -> [i32; 4] {
    let pl = &g.players[p];
    [
        pl.poison,
        pl.energy as i32,
        g.grpd.experience[p] as i32,
        g.t8.rad[p].0,
    ]
}

#[test]
fn proliferate_gives_a_player_each_kind_they_have() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        g.grpd.experience[0] = 3;
        g.t8.rad[q].0 = 2;
        let offered = proliferate(&mut g, q, &[Action::Mode(0), Action::Mode(q as u8)]);
        assert_eq!(
            on_player(&g, 0),
            [0, 0, 4, 0],
            "{n} seats: experience, and no new kind"
        );
        assert_eq!(on_player(&g, q), [0, 0, 0, 3], "{n} seats: rad");
        let seats = (0..n).filter(|&p| offered.contains(&Action::Mode(p as u8)));
        assert_eq!(seats.collect::<Vec<_>>(), [0, q], "only players with a counter");

        // One that isn't chosen gets none, and somebody with every kind gets one of each.
        g.players[q].poison = 1;
        g.players[q].energy = 1;
        g.grpd.experience[q] = 1;
        proliferate(&mut g, q, &[Action::Mode(q as u8)]);
        assert_eq!(on_player(&g, 0), [0, 0, 4, 0]);
        assert_eq!(on_player(&g, q), [2, 2, 2, 4]);
    }
}

#[test]
fn proliferating_a_player_is_scaled_and_seen() {
    // Doubling Season: "on a permanent you control". Vorinclex: "on a permanent or player". All Will Be
    // One: "whenever you put one or more counters on a permanent or player", once for all the kinds.
    for (n, q) in TABLES {
        for (whose, card, each) in [
            (0, "Grizzly Bears", 1),
            (0, "Doubling Season", 1),
            (0, RAIDER, 2),
            (q, RAIDER, 0),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "All Will Be One");
            put(&mut g, whose, card);
            g.players[q].poison = 1;
            g.players[q].energy = 1;
            g.grpd.experience[q] = 1;
            g.t8.rad[q].0 = 1;
            let before = life(&g)[q];
            proliferate(&mut g, q, &[Action::Mode(q as u8)]);
            assert_eq!(
                on_player(&g, q),
                [1 + each; 4],
                "{n} seats, {card} of seat {whose}"
            );
            assert_eq!(
                before - life(&g)[q],
                4 * each,
                "{n} seats, {card} of seat {whose}"
            );
        }
    }
}

#[test]
fn laezel_adds_one_of_each_kind_on_yourself_only() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Lae'zel, Vlaakith's Champion");
        for p in [0, q] {
            g.players[p].poison = 1;
            g.grpd.experience[p] = 1;
        }
        proliferate(&mut g, q, &[Action::Mode(0), Action::Mode(q as u8)]);
        assert_eq!(on_player(&g, 0), [3, 0, 3, 0]);
        assert_eq!(on_player(&g, q), [2, 0, 2, 0]);
    }
}

// ---- Lae'zel: "put that many plus one of each of those kinds of counters" ----

const LAEZEL: &str = "Lae'zel, Vlaakith's Champion";

#[test]
fn laezel_adds_one_to_a_keyword_or_finality_counter() {
    // Two are put and reported, though a creature only holds whether it has one.
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "All Will Be One");
        put(&mut g, 0, LAEZEL);
        let mai = put(&mut g, 0, "Mai, Jaded Edge");
        let before = life(&g)[q];
        activate(&mut g, mai, 0, aim(q, vec![]));
        assert!(g.keywords(mai).has(Keywords::DOUBLE_STRIKE));
        assert_eq!(before - life(&g)[q], 2, "{n} seats");
        untap_basics(&mut g);
        let veteran = graveyard(&mut g, 0, "Hundred-Battle Veteran");
        act(&mut g, Action::CastFromGraveyard(veteran));
        run(&mut g, aim(q, vec![]));
        assert!(g.obj(veteran).finality);
        assert_eq!(before - life(&g)[q], 4, "{n} seats");
    }
}

#[test]
fn laezel_adds_one_of_each_kind_lane_h_puts() {
    // Skyship Plunderer goes through `w3ch_put`: a kind with one more each time.
    for (n, q) in TABLES {
        for (whose, card, more) in [
            (0, "Grizzly Bears", 2),
            (0, "Doubling Season", 4), // plus one first, then doubled: the engine's fixed order
            (0, RAIDER, 4),
            (q, RAIDER, 1),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, LAEZEL);
            put(&mut g, whose, card);
            let pirate = put(&mut g, 0, "Skyship Plunderer");
            let bear = put(&mut g, 0, "Grizzly Bears");
            plus(&mut g, bear, 1);
            g.objects[bear.0 as usize].quest = 1;
            combat(&mut g, &[(pirate, q)], pick(vec![obj(bear)]));
            let got = (g.obj(bear).counters, g.obj(bear).quest);
            assert_eq!(got, (1 + more, 1 + more), "{n} seats, {card} of seat {whose}");
        }
    }
}

#[test]
fn laezel_leaves_other_permanents_and_others_counters_alone() {
    for (n, q) in TABLES {
        // An artifact that's no creature, and a creature somebody else controls.
        let mut g = multi(n);
        put(&mut g, 0, LAEZEL);
        let relic = put(&mut g, 0, "Coalition Relic");
        activate(&mut g, relic, 0, first);
        assert_eq!(kinds(&g, relic), 1, "{n} seats");
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let theirs = put(&mut g, q, "Grizzly Bears");
        g.objects[theirs.0 as usize].quest = 1;
        combat(&mut g, &[(pirate, q)], pick(vec![obj(theirs)]));
        assert_eq!(g.obj(theirs).quest, 2, "{n} seats");
        // An opponent's Lae'zel: "a creature or planeswalker you control".
        let mut g = multi(n);
        put(&mut g, q, LAEZEL);
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].quest = 1;
        combat(&mut g, &[(pirate, q)], pick(vec![obj(bear)]));
        assert_eq!(g.obj(bear).quest, 2, "{n} seats");
    }
}

#[test]
fn laezel_sees_a_cost_and_counts_once() {
    for (n, _) in TABLES {
        // "If you would put": a cost too. Devoted Druid's -1/-1 counter becomes two.
        let mut g = multi(n);
        put(&mut g, 0, LAEZEL);
        let druid = put(&mut g, 0, "Devoted Druid");
        plus(&mut g, druid, 5);
        g.objects[druid.0 as usize].tapped = true;
        let untap = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::Activate(x, _) if x == druid));
        act(&mut g, untap.expect("its untap ability"));
        settle(&mut g);
        assert_eq!(
            (g.obj(druid).counters, g.obj(druid).tapped),
            (3, false),
            "{n} seats"
        );

        // A loyalty cost and proliferate had their one before: still one.
        let ajani = put(&mut g, 0, "Ajani, Caller of the Pride");
        g.objects[ajani.0 as usize].loyalty = 4;
        act(&mut g, Action::Loyalty(ajani, 0));
        settle(&mut g);
        assert_eq!(g.obj(ajani).loyalty, 6, "{n} seats: +1, plus one");
        proliferate(&mut g, 1, &[Action::Pick(ajani)]);
        assert_eq!(g.obj(ajani).loyalty, 8, "{n} seats");
    }
}

// ---- Gisa: "They gain decayed" ----

#[test]
fn gisas_creatures_gain_decayed_without_a_counter() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Gisa, Glorious Resurrector");
        let bear = put(&mut g, q, "Grizzly Bears");
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Exile, "exiled instead of dying");
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!((g.obj(bear).zone, g.obj(bear).controller), (Zone::Battlefield, 0));

        // It has no counter: nothing counts one, and proliferate doesn't offer it.
        assert!(!g.has_counter(bear), "{n} seats");
        g.players[q].poison = 1; // so that proliferate asks at all
        let offered = proliferate(&mut g, q, &[]);
        assert!(!offered.contains(&Action::Pick(bear)), "{n} seats");
        cast(&mut g, "Exotic Pets", first);
        let fish = tokens(&g, 0, "Fish");
        assert_eq!(fish.len(), 2);
        assert!(fish.iter().all(|&x| !g.has_counter(x)), "no kind to share");

        // It does have decayed: when it attacks, it's sacrificed at end of combat.
        g.objects[bear.0 as usize].since_turn = 0; // no summoning sickness
        combat(&mut g, &[(bear, q)], first);
        assert_ne!(g.obj(bear).zone, Zone::Battlefield, "{n} seats");
    }
}

#[test]
fn a_decayed_counter_still_counts_as_one() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].decayed = true;
        assert!(g.has_counter(bear));
        combat(&mut g, &[(bear, q)], first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard, "{n} seats");
        assert!(!g.has_counter(bear));
    }
}

// ---- Veiled Ascension ----

#[test]
fn veiled_ascension_gives_face_down_creatures_flying() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        on_top(&mut g, 0, "Savannah Lions");
        let hidden = on_top(&mut g, 0, "Grizzly Bears");
        cast(
            &mut g,
            "Experimental Lab // Staff Room",
            answers(vec![Action::Pick(hidden)]),
        );
        assert!(g.obj(hidden).face_down && !g.keywords(hidden).has(Keywords::FLYING));
        let open = put(&mut g, 0, "Llanowar Elves");
        cast(&mut g, "Veiled Ascension", first);
        assert!(g.keywords(hidden).has(Keywords::FLYING));
        assert!(!g.keywords(open).has(Keywords::FLYING), "it's face up");
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert!(!g.keywords(bear).has(Keywords::FLYING));

        // The next upkeep: you may cloak, and that creature enters with the counter.
        let top = on_top(&mut g, 0, "Memnite");
        let mut h = g.clone();
        turn_with(&mut g, 3 + n as u32, 0, yes_or_first);
        assert_eq!(g.obj(top).zone, Zone::Battlefield, "{n} seats");
        assert!(g.obj(top).face_down && g.keywords(top).has(Keywords::FLYING));
        turn_with(&mut h, 3 + n as u32, 0, no_or_first);
        assert_ne!(h.obj(top).zone, Zone::Battlefield, "declined: it was drawn");
    }
}

// ---- Experimental Lab // Staff Room ----

#[test]
fn experimental_lab_manifests_dread_and_grows_it() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let lions = on_top(&mut g, 0, "Savannah Lions");
        let hidden = on_top(&mut g, 0, "Grizzly Bears");
        let mine = put(&mut g, 0, "Llanowar Elves");
        cast(
            &mut g,
            "Experimental Lab // Staff Room",
            answers(vec![Action::Pick(hidden)]),
        );
        assert_eq!(g.obj(lions).zone, Zone::Graveyard);
        assert_eq!((g.obj(hidden).counters, g.power(hidden)), (2, 4), "{n} seats");
        assert!(g.keywords(hidden).has(Keywords::TRAMPLE));
        // The Staff Room is locked: combat damage does nothing more.
        combat(&mut g, &[(mine, q)], first);
        assert_eq!(g.obj(mine).counters, 0);
    }
}

#[test]
fn staff_room_turns_a_creature_up_or_grows_it() {
    for (n, q) in TABLES {
        for up in [true, false] {
            let mut g = multi(n);
            on_top(&mut g, 0, "Savannah Lions");
            let hidden = on_top(&mut g, 0, "Grizzly Bears");
            let mine = put(&mut g, 0, "Llanowar Elves");
            let room = cast(
                &mut g,
                "Experimental Lab // Staff Room",
                answers(vec![Action::Pick(hidden)]),
            );
            untap_basics(&mut g);
            act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
            settle(&mut g);
            g.objects[hidden.0 as usize].since_turn = 0;
            let choice = Action::Mode(if up { 0 } else { 1 });
            combat(&mut g, &[(hidden, q), (mine, q)], answers(vec![choice]));
            assert_eq!(g.obj(hidden).face_down, !up, "{n} seats");
            assert_eq!(g.obj(hidden).counters, if up { 2 } else { 3 }, "{n} seats");
            assert_eq!(
                g.obj(mine).counters,
                1,
                "face up already: only the counter is left"
            );
        }
    }
}

/// CR 400.7: a creature that hit, left and came back is a new object, which didn't deal the damage.
#[test]
fn staff_room_does_nothing_for_a_blinked_creature() {
    for (n, q) in TABLES {
        for blink in [true, false] {
            let mut g = multi(n);
            on_top(&mut g, 0, "Savannah Lions");
            let hidden = on_top(&mut g, 0, "Grizzly Bears");
            let mine = put(&mut g, 0, "Llanowar Elves");
            let want = answers(vec![Action::Pick(hidden)]);
            let room = cast(&mut g, "Experimental Lab // Staff Room", want);
            untap_basics(&mut g);
            act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
            settle(&mut g);
            untap_basics(&mut g);
            attack(&mut g, &[(mine, q)], first);
            let mut guard = 0;
            while g.items.is_empty() {
                guard += 1;
                assert!(guard < 50, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    _ => Action::PassPriority,
                };
                act(&mut g, a);
            }
            if blink {
                zap(&mut g, "Cloudshift", mine, first);
            }
            settle(&mut g);
            assert_eq!(g.obj(mine).zone, Zone::Battlefield);
            assert_eq!(g.obj(mine).counters, i32::from(!blink), "{n} seats");
        }
    }
}

#[test]
fn staff_room_cannot_turn_an_instant_face_up() {
    // CR 701.40c: a manifested instant or sorcery card stays face down, so it gets the counter.
    for (n, q) in TABLES {
        let mut g = multi(n);
        on_top(&mut g, 0, "Savannah Lions");
        let hidden = on_top(&mut g, 0, "Murder");
        let room = cast(
            &mut g,
            "Experimental Lab // Staff Room",
            answers(vec![Action::Pick(hidden)]),
        );
        untap_basics(&mut g);
        act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
        settle(&mut g);
        g.objects[hidden.0 as usize].since_turn = 0;
        combat(&mut g, &[(hidden, q)], |g| {
            assert_eq!(asked(g), None, "nothing to choose");
            first(g)
        });
        assert!(g.obj(hidden).face_down);
        assert_eq!(g.obj(hidden).counters, 3);
    }
}

// ---- Slippery Bogbonder ----

/// The number of a keyword counter's kind.
fn keyword_kind(k: Keywords) -> u8 {
    32 + Keywords::ALL.iter().position(|w| w.0 == k).unwrap() as u8
}

#[test]
fn slippery_bogbonder_moves_any_number_of_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let elves = put(&mut g, 0, "Llanowar Elves");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, bear, 2);
        plus(&mut g, theirs, 1);
        g.objects[bear.0 as usize].keyword_counters = Keywords::LIFELINK;
        let kind = Action::Mode(keyword_kind(Keywords::LIFELINK));
        let from = Action::Pick(bear);
        let want = vec![
            Action::Target(obj(elves)),
            from,
            Action::Mode(0),
            from,
            kind,
            Action::No,
        ];
        cast(&mut g, "Slippery Bogbonder", answers(want));
        assert_eq!((g.obj(elves).counters, g.obj(bear).counters), (1, 1), "{n} seats");
        assert!(g.keywords(elves).has(Keywords::HEXPROOF) && g.keywords(elves).has(Keywords::LIFELINK));
        assert!(!g.keywords(bear).has(Keywords::LIFELINK));
        assert_eq!(g.obj(theirs).counters, 1, "only from creatures you control");
    }
}

// ---- Storm of Forms ----

#[test]
fn storm_of_forms_is_copied_for_each_kind() {
    for (n, q) in TABLES {
        for counters in [true, false] {
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let stone = put(&mut g, 0, "Mind Stone");
            if counters {
                plus(&mut g, bear, 2);
                g.objects[stone.0 as usize].stun = 1;
            }
            let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, q, "Grizzly Bears")).collect();
            plus(&mut g, theirs[2], -1); // not a kind among yours
            let more = theirs[1..].iter().map(|&x| Action::Target(obj(x))).collect();
            zap(&mut g, "Storm of Forms", theirs[0], answers(more));
            let gone = theirs.iter().filter(|&&x| g.obj(x).zone == Zone::Hand).count();
            assert_eq!(gone, if counters { 3 } else { 1 }, "{n} seats");
        }
    }
}

// ---- Blitzball Stadium ----

#[test]
fn blitzball_stadium_supports_up_to_x_creatures() {
    for (n, q) in TABLES {
        for x in [0, 1, 2] {
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, q, "Grizzly Bears");
            let stadium = hand(&mut g, 0, "Blitzball Stadium");
            act(&mut g, Action::CastX(stadium, x));
            run(
                &mut g,
                answers(vec![Action::Target(obj(bear)), Action::Target(obj(theirs))]),
            );
            assert_eq!(g.obj(stadium).zone, Zone::Battlefield);
            let got = (g.obj(bear).counters, g.obj(theirs).counters);
            assert_eq!(got, (i32::from(x >= 1), i32::from(x >= 2)), "{n} seats, X = {x}");
        }
    }
}

#[test]
fn blitzball_stadium_draws_for_each_kind_on_the_scorer() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let stadium = put(&mut g, 0, "Blitzball Stadium");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, bear, 3);
        plus(&mut g, other, 1);
        g.objects[bear.0 as usize].quest = 1;
        use_ability(&mut g, stadium, 0, pick(vec![obj(bear)]));
        assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
        let before = hands(&g)[0];
        combat(&mut g, &[(bear, q), (other, q)], first);
        assert_eq!(hands(&g)[0] - before, 2, "{n} seats: +1/+1 and quest");
    }
}

// ---- Zack Fair ----

#[test]
fn zack_fair_hands_over_his_counters_and_one_equipment() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let zack = cast(&mut g, "Zack Fair", first);
        assert_eq!(g.obj(zack).counters, 1);
        g.objects[zack.0 as usize].keyword_counters = Keywords::LIFELINK;
        let bear = put(&mut g, 0, "Grizzly Bears");
        let axe = put(&mut g, 0, "Bonesplitter");
        let boots = put(&mut g, 0, "Swiftfoot Boots");
        let loose = put(&mut g, 0, "Bonesplitter");
        for e in [axe, boots] {
            g.objects[e.0 as usize].attached_to = Some((zack, g.obj(zack).zcc));
        }
        let mut offered = Vec::new();
        use_ability(&mut g, zack, 0, |g| {
            if asked(g) == Some(W4cCounters3Ask::WhichEquipment) {
                offered = g.legal_actions();
                return Action::Pick(boots);
            }
            pick(vec![obj(bear)])(g)
        });
        assert_eq!(offered, vec![Action::Pick(axe), Action::Pick(boots)], "{n} seats");
        assert_eq!((g.obj(zack).zone, g.obj(bear).counters), (Zone::Graveyard, 1));
        assert!(g.keywords(bear).has(Keywords::LIFELINK) && g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
        assert_eq!(g.obj(boots).attached_to, Some((bear, g.obj(bear).zcc)));
        assert_eq!((g.obj(axe).attached_to, g.obj(loose).attached_to), (None, None));
    }
}

// ---- Tayam, Luminous Enigma ----

#[test]
fn tayam_gives_others_vigilance_and_spends_three_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let tayam = cast(&mut g, "Tayam, Luminous Enigma", first);
        assert!(!g.keywords(tayam).has(Keywords::VIGILANCE), "each other creature");
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert!(g.keywords(bear).has(Keywords::VIGILANCE));
        let elves = put(&mut g, 0, "Llanowar Elves");
        plus(&mut g, bear, 1);
        untap_basics(&mut g);
        assert!(!can(&g, Action::Activate(tayam, 0)), "only two counters");
        plus(&mut g, bear, 1);
        plus(&mut g, elves, 1);

        let angel = on_top(&mut g, 0, "Serra Angel"); // too expensive
        let stone = on_top(&mut g, 0, "Mind Stone");
        let lions = on_top(&mut g, 0, "Savannah Lions");
        // Two +1/+1 counters off the bear and one off the elves; the vigilance counter stays.
        let from = Action::Pick(bear);
        let mut want = vec![from, Action::Mode(0), from, Action::Mode(0), Action::Pick(elves)];
        want.push(Action::Pick(lions));
        let mut offered = Vec::new();
        let mut next = answers(want);
        act(&mut g, Action::Activate(tayam, 0));
        run(&mut g, |g| {
            if asked(g) == Some(W4cCounters3Ask::ReturnCard) {
                offered = g.legal_actions();
            }
            next(g)
        });
        assert_eq!((g.obj(bear).counters, g.obj(elves).counters), (0, 0), "{n} seats");
        assert!(g.keywords(bear).has(Keywords::VIGILANCE));
        assert_eq!(offered.len(), 2, "{n} seats: {offered:?}");
        assert!(offered.contains(&Action::Pick(stone)));
        assert_eq!(g.obj(lions).zone, Zone::Battlefield);
        assert!(
            g.keywords(lions).has(Keywords::VIGILANCE),
            "it enters with one too"
        );
        assert_eq!(
            (g.obj(stone).zone, g.obj(angel).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

// ---- Denry Klin, Editor in Chief ----

#[test]
fn denry_klin_enters_with_the_counter_you_choose_and_shares() {
    for (n, _) in TABLES {
        for (i, word) in [
            (0, None),
            (1, Some(Keywords::FIRST_STRIKE)),
            (2, Some(Keywords::VIGILANCE)),
        ] {
            let mut g = multi(n);
            let denry = cast(
                &mut g,
                "Denry Klin, Editor in Chief",
                answers(vec![Action::Mode(i)]),
            );
            // He's a nontoken creature you control that enters, too: his counters again.
            let bear = cast(&mut g, "Grizzly Bears", first);
            match word {
                None => assert_eq!((g.obj(denry).counters, g.obj(bear).counters), (2, 2), "{n} seats"),
                Some(k) => {
                    assert!(g.keywords(denry).has(k) && g.keywords(bear).has(k), "{n} seats");
                    assert_eq!((g.obj(denry).counters, g.obj(bear).counters), (0, 0));
                }
            }
        }
    }
}

#[test]
fn denry_klin_without_counters_and_tokens_share_nothing() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let denry = put(&mut g, 0, "Denry Klin, Editor in Chief");
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert_eq!(g.obj(bear).counters, 0);
        plus(&mut g, denry, 3);
        cast(&mut g, "Exotic Pets", first);
        let fish = tokens(&g, 0, "Fish");
        let put_on: i32 = fish.iter().map(|&t| g.obj(t).counters).sum();
        assert_eq!((fish.len(), put_on), (2, 1), "only the Pets' own counter");
    }
}

// ---- Winding Constrictor ----

#[test]
fn winding_constrictor_adds_one_of_each_kind_to_your_artifacts_and_creatures() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        cast(&mut g, "Winding Constrictor", first);
        // An artifact that's no creature; a land gets no more than it would.
        let relic = put(&mut g, 0, "Coalition Relic");
        activate(&mut g, relic, 0, first);
        assert_eq!(kinds(&g, relic), 2, "{n} seats");
        let depths = hand(&mut g, 0, "Dark Depths");
        act(&mut g, Action::PlayLand(depths));
        settle(&mut g);
        assert_eq!(kinds(&g, depths), 10, "{n} seats");
        // One of each kind, +1/+1 counters too; a second one adds one more.
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Winding Constrictor");
        plus(&mut g, bear, 1);
        g.objects[bear.0 as usize].quest = 1;
        combat(&mut g, &[(pirate, q)], pick(vec![obj(bear)]));
        assert_eq!((g.obj(bear).counters, g.obj(bear).quest), (4, 4), "{n} seats");
    }
}

/// "Would be put", whoever puts them: the permanent's controller counts, not the player who puts them.
#[test]
fn winding_constrictor_sees_an_opponents_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, q, "Winding Constrictor");
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        for x in [theirs, mine] {
            g.objects[x.0 as usize].quest = 1;
        }
        combat(&mut g, &[(pirate, q)], pick(vec![obj(theirs)]));
        assert_eq!(g.obj(theirs).quest, 3, "{n} seats");
        let mut g = multi(n);
        put(&mut g, q, "Winding Constrictor");
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let mine = put(&mut g, 0, "Grizzly Bears");
        g.objects[mine.0 as usize].quest = 1;
        combat(&mut g, &[(pirate, q)], pick(vec![obj(mine)]));
        assert_eq!(g.obj(mine).quest, 2, "{n} seats: not seat {q}'s");
    }
}

/// The order is the engine's fixed one: plus one, then Doubling Season (permanents only), then
/// Vorinclex.
#[test]
fn winding_constrictor_adds_one_of_each_kind_you_get() {
    for (n, q) in TABLES {
        // Energy from your own spell, poison from somebody else's and from infect damage.
        let mut g = multi(n);
        put(&mut g, 0, "Winding Constrictor");
        cast(&mut g, "Glimmer of Genius", first);
        assert_eq!(g.players[0].energy, 3, "{n} seats");
        let mut g = multi(n);
        put(&mut g, q, "Winding Constrictor");
        cast(&mut g, "Prologue to Phyresis", first);
        for p in 1..n {
            assert_eq!(g.players[p].poison, if p == q { 2 } else { 1 }, "{n} seats");
        }
        let agent = put(&mut g, 0, "Blighted Agent");
        combat(&mut g, &[(agent, q)], first);
        assert_eq!(g.players[q].poison, 4, "{n} seats");

        for (whose, card, each) in [
            (0, "Grizzly Bears", 2),
            (0, "Doubling Season", 2),
            (0, LAEZEL, 2), // "on yourself": not on seat q
            (0, RAIDER, 4),
            (q, RAIDER, 1),
        ] {
            let mut g = multi(n);
            put(&mut g, q, "Winding Constrictor");
            put(&mut g, whose, card);
            g.players[q].poison = 1;
            g.players[q].energy = 1;
            g.grpd.experience[q] = 1;
            g.t8.rad[q].0 = 1;
            proliferate(&mut g, q, &[Action::Mode(q as u8)]);
            assert_eq!(
                on_player(&g, q),
                [1 + each; 4],
                "{n} seats, {card} of seat {whose}"
            );
        }
    }
}

/// A creature dealt damage by a source with infect gets one more -1/-1 counter. The damage isn't an
/// effect, so Doubling Season stays out.
#[test]
fn winding_constrictor_sees_the_counters_of_infect_damage() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Winding Constrictor");
        put(&mut g, 0, "Doubling Season");
        let dino = put(&mut g, 0, "Colossal Dreadmaw");
        let agent = put(&mut g, q, "Blighted Agent");
        attack(&mut g, &[(dino, q)], first);
        let mut guard = 0;
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        act(
            &mut g,
            Action::Block {
                blocker: agent,
                attacker: dino,
            },
        );
        act(&mut g, Action::FinishBlocks);
        drive(&mut g, Step::Main2, first);
        assert_eq!(g.obj(dino).counters, -2, "{n} seats");
    }
}

// ---- Moira Brown, Guide Author ----

#[test]
fn moira_brown_writes_a_guide_that_counts_quests() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let moira = cast(&mut g, "Moira Brown, Guide Author", first);
        let guide = tokens(&g, 0, "Wasteland Survival Guide");
        assert_eq!(guide.len(), 1, "{n} seats");
        let guide = guide[0];
        assert!(
            g.types_of(guide).artifact && g.has_subtype(guide, "Equipment") && g.has_subtype(guide, "Book")
        );
        assert_eq!(g.colors_of(guide), [false; 5]);
        let bear = put(&mut g, 0, "Grizzly Bears");
        use_ability(&mut g, guide, 0, pick(vec![obj(bear)]));
        assert_eq!(
            (g.power(bear), g.toughness(bear)),
            (2, 2),
            "{n} seats: no quests yet"
        );
        // Yours count, on anything you control; others' don't.
        let theirs = put(&mut g, q, "Grizzly Bears");
        g.objects[theirs.0 as usize].quest = 5;
        g.objects[moira.0 as usize].quest = 1;
        assert_eq!((g.power(bear), g.toughness(bear)), (3, 3), "{n} seats");
        // Attacking: one on a nonland permanent you control, the Equipment here.
        let mut offered = Vec::new();
        attack(&mut g, &[(bear, q)], |g| {
            offered.extend(object_targets(g));
            pick(vec![obj(guide)])(g)
        });
        assert!(offered.contains(&moira) && offered.contains(&guide));
        assert!(!offered.contains(&theirs) && offered.iter().all(|&x| !g.types_of(x).land));
        assert_eq!(g.obj(guide).quest, 1, "{n} seats");
        assert_eq!((g.power(bear), g.toughness(bear)), (4, 4), "{n} seats");
    }
}

// ---- Garruk Relentless ----

/// Garruk with `loyalty` counters for seat 0.
fn garruk(g: &mut Game, loyalty: i32) -> ObjId {
    let id = put(g, 0, "Garruk Relentless");
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

#[test]
fn garruk_bites_and_transforms_at_two_loyalty() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let him = cast(&mut g, "Garruk Relentless", first);
        assert_eq!(
            (g.obj(him).loyalty, g.obj(him).transformed),
            (3, false),
            "{n} seats"
        );
        // The Wolf: 2/2 and green.
        act(&mut g, Action::Loyalty(him, 1));
        settle(&mut g);
        let wolf = tokens(&g, 0, "Wolf");
        assert_eq!(wolf.len(), 1);
        assert_eq!((g.power(wolf[0]), g.toughness(wolf[0])), (2, 2));
        assert_eq!(g.colors_of(wolf[0]), [false, false, false, false, true]);
        assert!(!g.obj(him).transformed);

        // 3 damage to a 6/6, 6 back: he had 9, so he stays as he is.
        let mut g = multi(n);
        let him = garruk(&mut g, 9);
        let dino = put(&mut g, q, "Colossal Dreadmaw");
        act(&mut g, Action::Loyalty(him, 0));
        run(&mut g, pick(vec![obj(dino)]));
        assert_eq!((g.obj(dino).damage, g.obj(him).loyalty), (3, 3), "{n} seats");
        assert!(!g.obj(him).transformed, "{n} seats");

        // A 1/1 bites him from 3 to 2: the state trigger turns him, once.
        let mut g = multi(n);
        let him = garruk(&mut g, 3);
        let elf = put(&mut g, q, "Llanowar Elves");
        act(&mut g, Action::Loyalty(him, 0));
        run(&mut g, pick(vec![obj(elf)]));
        assert_eq!(g.obj(elf).zone, Zone::Graveyard, "{n} seats");
        assert!(g.obj(him).transformed, "{n} seats");
        assert_eq!(g.obj(him).loyalty, 2);
        assert_eq!(g.def_of(him).name, "Garruk, the Veil-Cursed");
        // One loyalty ability a turn, whichever face (CR 606.3).
        assert!(!can(&g, Action::Loyalty(him, 0)), "{n} seats");
    }
}

#[test]
fn garruk_the_veil_cursed_makes_wolves_feeds_and_overruns() {
    for (n, _) in TABLES {
        let cursed = |loyalty: i32| {
            let mut g = multi(n);
            let him = garruk(&mut g, loyalty);
            g.objects[him.0 as usize].transformed = true;
            (g, him)
        };
        let (mut g, him) = cursed(5);
        act(&mut g, Action::Loyalty(him, 0));
        settle(&mut g);
        let wolf = tokens(&g, 0, "Wolf")[0];
        assert_eq!((g.power(wolf), g.obj(him).loyalty), (1, 6), "{n} seats");
        assert!(g.keywords(wolf).has(Keywords::DEATHTOUCH));
        assert_eq!(g.colors_of(wolf), [false, false, true, false, false]);

        // The sacrifice, then the search; with no creature there's no search.
        let (mut g, him) = cursed(5);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let dino = on_top(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Loyalty(him, 1));
        run(&mut g, answers(vec![Action::Pick(bear), Action::Pick(dino)]));
        assert_eq!(g.obj(bear).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.obj(dino).zone, Zone::Hand, "{n} seats");
        let (mut g, him) = cursed(5);
        let dino = on_top(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Loyalty(him, 1));
        settle(&mut g);
        assert_eq!(
            (g.obj(dino).zone, g.obj(him).loyalty),
            (Zone::Library, 4),
            "{n} seats"
        );

        // +X/+X for your two creature cards; seat 1's doesn't count.
        let (mut g, him) = cursed(5);
        let bear = put(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Llanowar Elves");
        graveyard(&mut g, 0, "Colossal Dreadmaw");
        graveyard(&mut g, 0, "Shock");
        graveyard(&mut g, 1, "Llanowar Elves");
        act(&mut g, Action::Loyalty(him, 2));
        settle(&mut g);
        assert_eq!((g.power(bear), g.toughness(bear)), (4, 4), "{n} seats");
        assert!(g.keywords(bear).has(Keywords::TRAMPLE));
        assert_eq!(g.obj(him).loyalty, 2);
    }
}

// ---- Myriad Construct ----

#[test]
fn myriad_construct_counts_opponents_nonbasic_lands_if_kicked() {
    for (n, q) in TABLES {
        for kicked in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Command Tower"); // yours doesn't count
            put(&mut g, 1, "Command Tower");
            put(&mut g, q, "Command Tower");
            let myriad = hand(&mut g, 0, "Myriad Construct");
            act(
                &mut g,
                if kicked {
                    Action::CastKicked(myriad)
                } else {
                    Action::Cast(myriad)
                },
            );
            settle(&mut g);
            let want = if kicked { 2 } else { 0 };
            assert_eq!(g.obj(myriad).counters, want, "{n} seats, kicked: {kicked}");
        }
    }
}

#[test]
fn myriad_construct_breaks_into_constructs() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let myriad = put(&mut g, 0, "Myriad Construct");
        plus(&mut g, myriad, 2);
        zap(&mut g, "Shock", myriad, first);
        assert_eq!(g.obj(myriad).zone, Zone::Graveyard, "{n} seats");
        let made = tokens(&g, 0, "Construct");
        assert_eq!(made.len(), 6, "{n} seats: its power, before Shock resolves");
        for c in made {
            assert_eq!((g.power(c), g.toughness(c)), (1, 1));
            assert!(g.types_of(c).artifact && g.colors_of(c) == [false; 5]);
        }
    }
}

// ---- Omarthis, Ghostfire Initiate ----

#[test]
fn omarthis_grows_with_other_colorless_creatures() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        untap_basics(&mut g);
        let omarthis = hand(&mut g, 0, "Omarthis, Ghostfire Initiate");
        act(&mut g, Action::CastX(omarthis, 3));
        settle(&mut g);
        assert_eq!(g.obj(omarthis).counters, 3, "{n} seats: its own don't trigger it");
        // Another colorless creature, yours or not; "you may".
        let memnite = put(&mut g, 0, "Memnite");
        zap(&mut g, "Fleeting Flight", memnite, yes_or_first);
        assert_eq!(
            (g.obj(memnite).counters, g.obj(omarthis).counters),
            (1, 4),
            "{n} seats"
        );
        let theirs = put(&mut g, q, "Memnite");
        zap(&mut g, "Fleeting Flight", theirs, yes_or_first);
        assert_eq!(g.obj(omarthis).counters, 5, "{n} seats");
        zap(&mut g, "Fleeting Flight", memnite, no_or_first);
        assert_eq!(g.obj(omarthis).counters, 5, "{n} seats");
        // Not a green one.
        let bear = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Fleeting Flight", bear, yes_or_first);
        assert_eq!(g.obj(omarthis).counters, 5, "{n} seats");
    }
}

#[test]
fn omarthis_manifests_a_card_for_each_counter_as_it_dies() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let omarthis = put(&mut g, 0, "Omarthis, Ghostfire Initiate");
        plus(&mut g, omarthis, 2);
        g.objects[omarthis.0 as usize].quest = 1; // every kind counts
        let before = g.players[0].library.len();
        zap(&mut g, "Murder", omarthis, first);
        assert_eq!(g.obj(omarthis).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(before - g.players[0].library.len(), 3, "{n} seats");
        let down: Vec<ObjId> = g.creatures(0).filter(|&x| g.obj(x).face_down).collect();
        assert_eq!(down.len(), 3, "{n} seats");
        assert!(down.iter().all(|&x| (g.power(x), g.toughness(x)) == (2, 2)));
    }
}

// ---- Wakanda Forever! ----

#[test]
fn wakanda_forever_puts_one_onto_the_battlefield_and_one_in_hand() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let deep = on_top(&mut g, 0, "Llanowar Elves"); // the seventh card
        let names = [
            "Colossal Dreadmaw",
            "Shock",
            "Grizzly Bears",
            "Memnite",
            "Murder",
            "Command Tower",
        ];
        let cards = names.map(|c| on_top(&mut g, 0, c));
        let [dino, shock, bear, memnite, murder, tower] = cards;
        let mut asks = Vec::new();
        cast(&mut g, "Wakanda Forever!", |g| {
            let l = g.legal_actions();
            asks.push((asked(g), l.clone()));
            let want = if asks.len() == 1 { dino } else { bear };
            assert!(l.contains(&Action::Pick(want)));
            Action::Pick(want)
        });
        assert_eq!(asks.len(), 2, "{n} seats");
        assert_eq!(asks[0].0, Some(W4cCounters3Ask::RevealedToField));
        assert_eq!(asks[1].0, Some(W4cCounters3Ask::RevealedToHand));
        for (ask, offered) in &asks {
            assert!(offered.contains(&Action::No), "{n} seats, {ask:?}: you may");
            for no in [shock, murder, deep] {
                assert!(!offered.contains(&Action::Pick(no)), "{n} seats, {ask:?}");
            }
            assert!(
                offered.contains(&Action::Pick(tower)),
                "{n} seats: a land is a permanent card"
            );
        }
        assert!(!asks[1].1.contains(&Action::Pick(dino)));
        assert_eq!(
            (g.obj(dino).zone, g.obj(bear).zone),
            (Zone::Battlefield, Zone::Hand)
        );
        assert!(
            g.obj(dino).keyword_counters.has(Keywords::INDESTRUCTIBLE),
            "{n} seats"
        );
        for c in [shock, memnite, murder, tower] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "{n} seats");
        }
        assert_eq!(g.obj(deep).zone, Zone::Library);
    }
}

#[test]
fn wakanda_forever_may_take_nothing_and_asks_an_auras_host() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = on_top(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].graveyard.len();
        cast(&mut g, "Wakanda Forever!", no_or_first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(
            g.players[0].graveyard.len() - before,
            7,
            "{n} seats: six and the spell"
        );
        assert!(g.players[0].hand.is_empty());

        // An Aura: only once there's something to enchant, and you say what.
        let mut g = multi(n);
        let aura = on_top(&mut g, 0, "Rancor");
        cast(&mut g, "Wakanda Forever!", |g| {
            if asked(g) == Some(W4cCounters3Ask::RevealedToField) {
                assert!(!g.legal_actions().contains(&Action::Pick(aura)), "{n} seats");
            }
            no_or_first(g)
        });
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        let host = put(&mut g, 0, "Memnite");
        let aura = on_top(&mut g, 0, "Rancor");
        cast(&mut g, "Wakanda Forever!", |g| match asked(g) {
            Some(W4cCounters3Ask::RevealedToField) => Action::Pick(aura),
            Some(W4cCounters3Ask::RevealedAuraHost) => Action::Pick(host),
            _ => no_or_first(g),
        });
        assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(host), "{n} seats");
        assert!(
            g.obj(aura).keyword_counters.has(Keywords::INDESTRUCTIBLE),
            "{n} seats"
        );
        assert_eq!(g.power(host), 3);
    }
}

// ---- Mari, the Killing Quill ----

#[test]
fn mari_marks_the_dead_and_collects() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let mari = cast(&mut g, "Mari, the Killing Quill", first);
        g.objects[mari.0 as usize].since_turn = 0;
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert!(
            g.keywords(mari).has(Keywords::DEATHTOUCH),
            "{n} seats: she's an Assassin"
        );
        assert!(!g.keywords(bear).has(Keywords::DEATHTOUCH), "{n} seats");
        // Yours stay in the graveyard.
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard, "{n} seats");
        let elf = put(&mut g, q, "Llanowar Elves");
        let theirs = put(&mut g, q, "Grizzly Bears");
        for x in [elf, theirs] {
            zap(&mut g, "Murder", x, first);
            assert_eq!(g.obj(x).zone, Zone::Exile, "{n} seats");
        }
        assert_eq!(g.w4c_counters3_hit_cards().collect::<Vec<_>>(), [elf, theirs]);
        // An exiled card without one isn't offered.
        let other = g.add_card(q, cid("Memnite"), Zone::Exile);
        let before = hands(&g)[0];
        let mut offered = Vec::new();
        combat(&mut g, &[(mari, q)], |g| {
            if asked(g) == Some(W4cCounters3Ask::HitCounter) {
                offered = g.legal_actions();
                return Action::Pick(theirs);
            }
            first(g)
        });
        let want = [Action::Pick(elf), Action::Pick(theirs), Action::No];
        assert_eq!(offered, want, "{n} seats, not {other:?}");
        assert_eq!(g.w4c_counters3_hit_cards().collect::<Vec<_>>(), [elf]);
        assert_eq!(g.obj(theirs).zone, Zone::Exile);
        assert_eq!(hands(&g)[0], before + 1, "{n} seats");
        assert_eq!(tokens(&g, 0, "Treasure").len(), 2, "{n} seats");
    }
}

#[test]
fn mari_only_looks_at_that_players_cards_and_you_may_decline() {
    for (n, q) in TABLES {
        // No card of theirs: nothing is asked and nothing drawn.
        let mut g = multi(n);
        let mari = put(&mut g, 0, "Mari, the Killing Quill");
        let before = hands(&g)[0];
        combat(&mut g, &[(mari, q)], |g| {
            assert_ne!(asked(g), Some(W4cCounters3Ask::HitCounter));
            first(g)
        });
        assert_eq!(
            (hands(&g)[0], tokens(&g, 0, "Treasure").len()),
            (before, 0),
            "{n} seats"
        );
        // Declined: the counter stays.
        let mut g = multi(n);
        let mari = put(&mut g, 0, "Mari, the Killing Quill");
        let elf = put(&mut g, q, "Llanowar Elves");
        zap(&mut g, "Murder", elf, first);
        let before = hands(&g)[0];
        combat(&mut g, &[(mari, q)], no_or_first);
        assert_eq!(
            (hands(&g)[0], tokens(&g, 0, "Treasure").len()),
            (before, 0),
            "{n} seats"
        );
        assert_eq!(g.w4c_counters3_hit_cards().count(), 1);
    }
    // Four seats: seat 1's card is no use when seat 2 is hit.
    let mut g = multi(4);
    let mari = put(&mut g, 0, "Mari, the Killing Quill");
    let elf = put(&mut g, 1, "Llanowar Elves");
    zap(&mut g, "Murder", elf, first);
    combat(&mut g, &[(mari, 2)], |g| {
        assert_ne!(asked(g), Some(W4cCounters3Ask::HitCounter));
        first(g)
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
}

// ---- Sin, Unending Cataclysm ----

#[test]
fn sin_takes_the_counters_you_choose_twice_over() {
    for (n, q) in TABLES {
        for season in [false, true] {
            let mut g = multi(n);
            if season {
                put(&mut g, 0, "Doubling Season");
            }
            let bear = put(&mut g, q, "Grizzly Bears");
            plus(&mut g, bear, 2);
            g.objects[bear.0 as usize].quest = 1;
            let relic = put(&mut g, 0, "Coalition Relic");
            set_kinds(&mut g, relic, 3);
            let kept = put(&mut g, 0, "Memnite");
            plus(&mut g, kept, 1);
            // Not an artifact, creature or enchantment.
            let him = garruk(&mut g, 5);
            let depths = put(&mut g, 0, "Dark Depths");
            set_kinds(&mut g, depths, 4);
            let mut asks = Vec::new();
            let sin = cast(&mut g, "Sin, Unending Cataclysm", |g| {
                if asked(g) != Some(W4cCounters3Ask::TakeCountersFrom) {
                    return first(g);
                }
                asks.push(g.legal_actions());
                [Action::Pick(bear), Action::Pick(relic), Action::No][asks.len() - 1]
            });
            assert_eq!(asks.len(), 3, "{n} seats");
            for l in &asks {
                assert!(l.contains(&Action::No) && l.contains(&Action::Pick(kept)));
                for no in [sin, him, depths] {
                    assert!(!l.contains(&Action::Pick(no)), "{n} seats");
                }
            }
            assert!(!asks[1].contains(&Action::Pick(bear)), "{n} seats");
            assert_eq!(
                (g.obj(bear).counters, g.obj(bear).quest, kinds(&g, relic)),
                (0, 0, 0)
            );
            assert_eq!(
                (g.obj(kept).counters, g.obj(him).loyalty, kinds(&g, depths)),
                (1, 5, 4)
            );
            // Two, one and three: six, twice; Doubling Season doubles what an effect puts.
            let want = if season { 24 } else { 12 };
            assert_eq!(g.obj(sin).counters, want, "{n} seats, {season}");
        }
        // Nothing to take: nothing is asked.
        let mut g = multi(n);
        let sin = cast(&mut g, "Sin, Unending Cataclysm", |g| {
            assert_ne!(asked(g), Some(W4cCounters3Ask::TakeCountersFrom));
            first(g)
        });
        assert_eq!(g.obj(sin).counters, 0);
        assert_eq!((g.power(sin), g.toughness(sin)), (5, 5));
    }
}

#[test]
fn sin_hands_its_counters_over_and_goes_back_to_the_library() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let sin = put(&mut g, 0, "Sin, Unending Cataclysm");
        plus(&mut g, sin, 4);
        g.objects[sin.0 as usize].quest = 2;
        let bear = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Murder", sin, pick(vec![obj(bear)]));
        assert_eq!((g.obj(bear).counters, g.obj(bear).quest), (4, 2), "{n} seats");
        assert_eq!(g.obj(sin).zone, Zone::Library, "{n} seats");
    }
}

// ---- The Flood of Mars ----

const FLOOD: u8 = bolt_core::W4C_COUNTERS3_FLOOD;

#[test]
fn the_flood_of_mars_turns_a_creature_into_itself() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let flood = put(&mut g, 0, "The Flood of Mars");
        let bear = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, bear, 1);
        let mut offered = Vec::new();
        attack(&mut g, &[(flood, q)], |g| {
            offered.extend(object_targets(g));
            pick(vec![obj(bear)])(g)
        });
        assert!(!offered.contains(&flood), "{n} seats: another");
        assert_eq!(g.def_of(bear).name, "The Flood of Mars", "{n} seats");
        assert_eq!(
            (g.power(bear), g.toughness(bear)),
            (4, 4),
            "{n} seats: 3/3 and its counter"
        );
        assert!(g.keywords(bear).has(Keywords::ISLANDWALK));
        assert_eq!(g.w4c_counters2_named(bear, FLOOD), 1, "{n} seats");
        // It stays one, and has the ability itself.
        let next = g.turn + q as u32;
        turn_of(&mut g, next, q);
        assert_eq!(g.def_of(bear).name, "The Flood of Mars", "{n} seats");
        let elf = put(&mut g, 0, "Llanowar Elves");
        attack(&mut g, &[(bear, 0)], pick(vec![obj(elf)]));
        assert_eq!(g.def_of(elf).name, "The Flood of Mars", "{n} seats");
    }
}

#[test]
fn the_flood_of_mars_makes_a_land_an_island_too() {
    for (n, q) in TABLES {
        let mut g = game_with(n, 0);
        g.multi_combat = n > 2;
        let flood = put(&mut g, 0, "The Flood of Mars");
        let forest = put(&mut g, 0, "Forest");
        let spell = hand(&mut g, 0, "Slip Out the Back"); // {U}
        assert!(!can(&g, Action::Cast(spell)), "{n} seats: no blue mana");
        combat(&mut g, &[(flood, q)], pick(vec![obj(forest)]));
        assert_eq!(g.w4c_counters2_named(forest, FLOOD), 1, "{n} seats");
        assert!(g.has_subtype(forest, "Island") && g.has_subtype(forest, "Forest"));
        assert_eq!(g.def_of(forest).name, "Forest", "{n} seats");
        assert!(can(&g, Action::Cast(spell)), "{n} seats: it taps for {{U}}");
        let elf = hand(&mut g, 0, "Llanowar Elves"); // {G}, as before
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert!(
            can(&g, Action::Cast(elf)) && can(&g, Action::Cast(spell)),
            "{n} seats: it stays"
        );
    }
}

/// Islandwalk: the land it flooded is an Island for the next attack.
#[test]
fn the_flood_of_mars_walks_on_the_island_it_made() {
    for (n, q) in TABLES {
        let mut g = game_with(n, 0);
        g.multi_combat = n > 2;
        let flood = put(&mut g, 0, "The Flood of Mars");
        let forest = put(&mut g, q, "Forest");
        let bear = put(&mut g, q, "Grizzly Bears");
        attack(&mut g, &[(flood, q)], pick(vec![obj(forest)]));
        let mut guard = 0;
        while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        let block = Action::Block {
            blocker: bear,
            attacker: flood,
        };
        assert!(!can(&g, block), "{n} seats");
    }
}

// ---- The War in Heaven ----

const NECRODERMIS: u8 = bolt_core::W4C_COUNTERS3_NECRODERMIS;

#[test]
fn the_war_in_heaven_draws_then_mills() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let saga = cast(&mut g, "The War in Heaven", first);
        assert_eq!((hands(&g)[0], g.players[0].life), (3, 37), "{n} seats");
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(g.obj(saga).lore, 2, "{n} seats");
        assert_eq!(g.players[0].graveyard.len(), 3, "{n} seats");
    }
}

#[test]
fn the_war_in_heaven_returns_eight_mana_worth_as_artifacts() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let saga = put(&mut g, 0, "The War in Heaven");
        g.objects[saga.0 as usize].lore = 2;
        let dino = graveyard(&mut g, 0, "Colossal Dreadmaw"); // 6
        let bear = graveyard(&mut g, 0, "Grizzly Bears"); // 2
        let elf = graveyard(&mut g, 0, "Llanowar Elves"); // 1
        let memnite = graveyard(&mut g, 0, "Memnite"); // 0
        let theirs = graveyard(&mut g, q, "Memnite");
        let mut offered = Vec::new();
        let next = g.turn + n as u32;
        turn_with(&mut g, next, 0, |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                offered.push(l);
            }
            pick(vec![obj(dino), obj(bear), obj(memnite)])(g)
        });
        assert_eq!(offered.len(), 3, "{n} seats");
        assert!(offered.iter().all(|l| !l.contains(&theirs)), "{n} seats");
        assert!(offered[1].contains(&elf), "{n} seats: 7 is fine");
        assert!(!offered[2].contains(&elf), "{n} seats: 9 is too much");
        for x in [dino, bear, memnite] {
            assert_eq!(g.obj(x).zone, Zone::Battlefield, "{n} seats");
            assert!(g.types_of(x).artifact && g.types_of(x).creature, "{n} seats");
            assert_eq!(g.w4c_counters2_named(x, NECRODERMIS), 1, "{n} seats");
        }
        assert_eq!(g.obj(elf).zone, Zone::Graveyard);
        assert_eq!(
            g.obj(saga).zone,
            Zone::Graveyard,
            "{n} seats: after its last chapter"
        );
        // Back in the graveyard it's no artifact any more.
        zap(&mut g, "Murder", bear, first);
        assert!(!g.types_of(bear).artifact, "{n} seats");
    }
}
