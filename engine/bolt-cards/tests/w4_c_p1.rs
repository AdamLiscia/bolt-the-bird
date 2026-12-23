//! Cards push 4 core, lane p1. Scripts in src/scripts/w4_c_p1.rs, engine in bolt-core/src/game/w4c_p1.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

#[test]
fn every_lane_c_p1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P1_SCRIPTED {
        supported(name);
    }
    // Waiting for the merged base or for tokens:
    // Sorin, Lord of Innistrad: [needs:token=1/1 black Vampire with lifelink] the +1's token
    // Oni-Cult Anvil: [needs:token=1/1 colorless Construct artifact] the trigger's token
    // Felisa, Fang of Silverquill: [needs:token=2/1 white and black Inkling with flying] the trigger's tokens
}

// ---- the engine piece ----

/// Two games in lockstep, one with the lane's hooks switched on though none of its cards is in the
/// game: every hook leaves existing cards exactly as they were.
fn hooks_change_nothing(n: usize, seed: u64) {
    let start = |on: bool| {
        let mut g = game_with(n, 5);
        g.multi_combat = n > 2;
        g.w4p1.on = on;
        let creatures = [
            "Blood Artist",
            "Zulaport Cutthroat",
            "Diregraf Ghoul",
            "Midnight Reaper",
            "Grizzly Bears",
            "Serra Angel",
            "Viscera Seer",
            "Fleshbag Marauder",
        ];
        for p in 0..n {
            for c in creatures {
                put(&mut g, p, c);
            }
            for a in ["Mind Stone", "Glorious Anthem", "Grave Pact", "Loxodon Warhammer"] {
                put(&mut g, p, a);
            }
            put_token(&mut g, p, "Zombie");
            for c in [
                "Murder",
                "Day of Judgment",
                "Disenchant",
                "Pacifism",
                "Phantasmal Image",
                "Unsummon",
                "Lightning Bolt",
                "Fleshbag Marauder",
                "Swords to Plowshares",
            ] {
                hand(&mut g, p, c);
            }
        }
        g
    };
    let (mut a, mut b) = (start(false), start(true));
    let mut x = seed;
    let mut died = 0;
    for step in 0..700 {
        assert_eq!(a.pending, b.pending, "step {step}");
        assert_eq!(a.items, b.items, "step {step}");
        assert_eq!(life(&a), life(&b), "step {step}");
        if a.is_over() {
            break;
        }
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "step {step}");
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let pick = l[(x >> 33) as usize % l.len()];
        let before = a.players.iter().map(|p| p.graveyard.len()).sum::<usize>();
        assert_eq!(act(&mut a, pick), act(&mut b, pick), "step {step}: {pick:?}");
        died += (a.players.iter().map(|p| p.graveyard.len()).sum::<usize>() > before) as usize;
        for (o, q) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (o.zone, o.zcc, o.counters, o.tapped, o.controller),
                (q.zone, q.zcc, q.counters, q.tapped, q.controller),
                "step {step}"
            );
        }
    }
    assert!(died > 5, "the game had deaths in it");
}

#[test]
fn the_hooks_leave_existing_cards_alone_with_two_players() {
    for seed in 1..=6 {
        hooks_change_nothing(2, seed);
    }
}

#[test]
fn the_hooks_leave_existing_cards_alone_with_four_players() {
    for seed in 11..=14 {
        hooks_change_nothing(4, seed);
    }
}

/// The same with a card of the lane really in the game: Blood Artist's own triggers don't change.
#[test]
fn blood_artist_is_the_same_beside_a_lane_card() {
    let mut lives = Vec::new();
    for lane in [false, true] {
        let mut g = multi(4);
        if lane {
            put(&mut g, 0, "Starfield Mystic");
        } else {
            put(&mut g, 0, "Grizzly Bears");
        }
        put(&mut g, 0, "Blood Artist");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 2, "Grizzly Bears");
        assert_eq!(g.w4p1.on, lane);
        wrath(&mut g, vec![seat(2)]);
        lives.push(life(&g));
    }
    assert_eq!(lives[0], lives[1]);
}

#[test]
fn creatures_dying_together_all_see_each_other_at_four_seats() {
    // CR 603.10a: the two watchers and everyone's creatures leave in one event.
    let mut g = multi(4);
    put(&mut g, 0, "Life Insurance");
    let dead = put(&mut g, 0, "Vengeful Dead");
    let theirs = put(&mut g, 2, "Vengeful Dead");
    put(&mut g, 1, "Diregraf Ghoul");
    put(&mut g, 3, "Grizzly Bears");
    wrath(&mut g, vec![Action::No]); // Life Insurance's extort: not paid
    assert_eq!(
        (zone(&g, dead), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    // Each Vengeful Dead saw three Zombies die; Life Insurance saw four nontoken creatures.
    assert_eq!(life(&g), vec![40 - 3 - 4, 40 - 6, 40 - 3, 40 - 6]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
}

#[test]
fn a_copy_that_dies_still_has_the_copied_cards_trigger() {
    // CR 603.10a: Phantasmal Image is its own card again once it's in the graveyard.
    let mut g = game2();
    let rider = put(&mut g, 1, "Headless Rider");
    let image = cast(&mut g, "Phantasmal Image", vec![Action::Pick(rider)]);
    assert_eq!(g.def_of(image).name, "Headless Rider");
    wrath(&mut g, vec![]);
    assert_eq!(zone(&g, image), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    assert_eq!(tokens(&g, 1, "Zombie").len(), 1);
}

#[test]
fn hushbringer_stops_the_dies_triggers() {
    let mut g = game2();
    put(&mut g, 0, "Vengeful Dead");
    put(&mut g, 1, "Hushbringer");
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    murder(&mut g, ghoul, vec![]);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn a_creature_without_abilities_doesnt_trigger() {
    let mut g = game2();
    let dead = put(&mut g, 0, "Vengeful Dead");
    let change = bolt_core::game::TypeChange {
        zcc: g.obj(dead).zcc,
        turn: u32::MAX,
        lose_abilities: true,
        ..Default::default()
    };
    g.objects[dead.0 as usize].type_changes.push(change);
    murder(&mut g, dead, vec![]);
    assert_eq!(life(&g), vec![40, 40]);
}

// ---- the cards ----

#[test]
fn starfield_mystic_grows_as_your_enchantments_die() {
    let mut g = game2();
    let m = put(&mut g, 0, "Starfield Mystic");
    let open = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let before = open(&g);
    let anthem = cast(&mut g, "Glorious Anthem", vec![]);
    assert_eq!(open(&g), before + 1 - 2, "{{1}}{{W}}{{W}} for one less");
    cast(&mut g, "Disenchant", vec![aim(anthem)]);
    assert_eq!(g.obj(m).counters, 1);
    let theirs = put(&mut g, 1, "Glorious Anthem");
    cast(&mut g, "Disenchant", vec![aim(theirs)]);
    let stone = put(&mut g, 0, "Mind Stone");
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(g.obj(m).counters, 1, "not yours, and not an enchantment");
}

#[test]
fn garna_draws_for_attackers_and_pings_for_the_rest() {
    let mut g = multi(4);
    put(&mut g, 0, "Garna, Bloodfist of Keld");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, theirs, vec![]);
    assert_eq!(life(&g), vec![40; 4]);
    murder(&mut g, a, vec![]);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    attack(&mut g, &[b], first);
    let n = hand_len(&g, 0);
    murder(&mut g, b, vec![]);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn garna_sees_a_wrath_that_takes_her_too() {
    let mut g = multi(4);
    put(&mut g, 0, "Garna, Bloodfist of Keld");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    wrath(&mut g, vec![]);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn conclave_mentor_adds_a_counter_and_gains_its_power() {
    let mut g = game2();
    let mentor = put(&mut g, 0, "Conclave Mentor");
    let mystic = put(&mut g, 0, "Starfield Mystic");
    let anthem = put(&mut g, 0, "Glorious Anthem");
    cast(&mut g, "Disenchant", vec![aim(anthem)]);
    assert_eq!(g.obj(mystic).counters, 2);
    cast(&mut g, "Giant Growth", vec![aim(mentor)]);
    murder(&mut g, mentor, vec![]);
    assert_eq!(life(&g), vec![45, 40], "2 and 3 more");
}

#[test]
fn starfall_invocation_returns_one_of_your_own() {
    for promised in [false, true] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 2, "Serra Angel");
        let old = graveyard(&mut g, 0, "Serra Angel");
        let token = put_token(&mut g, 0, "Zombie");
        let c = hand(&mut g, 0, "Starfall Invocation");
        let n = hand_len(&g, 2);
        act(
            &mut g,
            if promised {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            },
        );
        let mut offered = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(angel)) {
                offered = l.clone();
                return Action::Pick(angel);
            }
            [Action::ChoosePlayer(2), seat(2)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(
            (zone(&g, bear), zone(&g, theirs)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(zone(&g, old), Zone::Graveyard);
        assert_ne!(zone(&g, token), Zone::Battlefield);
        if promised {
            assert_eq!(offered, vec![Action::Pick(bear), Action::Pick(angel)]);
            assert_eq!(zone(&g, angel), Zone::Battlefield);
            assert_eq!(hand_len(&g, 2), n + 1, "seat 2 got the gift");
        } else {
            assert!(offered.is_empty());
            assert_eq!(zone(&g, angel), Zone::Graveyard);
            assert_eq!(hand_len(&g, 2), n);
        }
    }
}

#[test]
fn headless_rider_counts_itself_and_other_nontoken_zombies() {
    let mut g = game2();
    let rider = put(&mut g, 0, "Headless Rider");
    let token = put_token(&mut g, 0, "Zombie");
    murder(&mut g, token, vec![]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0);
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    murder(&mut g, theirs, vec![]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0);
    put(&mut g, 0, "Diregraf Ghoul");
    put(&mut g, 0, "Grizzly Bears");
    wrath(&mut g, vec![]);
    assert_eq!(zone(&g, rider), Zone::Graveyard);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 2, "the Rider and the Ghoul");
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
}

#[test]
fn vengeful_dead_drains_each_opponent_for_anyones_zombie() {
    let mut g = multi(4);
    let dead = put(&mut g, 0, "Vengeful Dead");
    let ghoul = put(&mut g, 2, "Diregraf Ghoul");
    let bear = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, bear, vec![]);
    assert_eq!(life(&g), vec![40; 4]);
    murder(&mut g, ghoul, vec![]);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    murder(&mut g, dead, vec![]);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn wilhelt_replaces_zombies_once_and_eats_one_to_draw() {
    let mut g = game2();
    let wilhelt = put(&mut g, 0, "Wilhelt, the Rotcleaver");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    murder(&mut g, ghoul, vec![]);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    assert!(g.def_of(made[0]).decayed);
    murder(&mut g, made[0], vec![]);
    assert!(tokens(&g, 0, "Zombie").is_empty(), "it had decayed");
    let other = put(&mut g, 0, "Diregraf Ghoul");
    put(&mut g, 0, "Grizzly Bears");
    end_step(&mut g);
    let n = hand_len(&g, 0);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(other)
    });
    assert_eq!(
        offered,
        vec![Action::Pick(wilhelt), Action::Pick(other), Action::No]
    );
    assert_eq!(zone(&g, other), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "the sacrificed Zombie died too");
}

#[test]
fn wilhelt_may_keep_his_zombies() {
    let mut g = game2();
    let wilhelt = put(&mut g, 0, "Wilhelt, the Rotcleaver");
    end_step(&mut g);
    let n = hand_len(&g, 0);
    run(&mut g, no_or_first);
    assert_eq!((hand_len(&g, 0), zone(&g, wilhelt)), (n, Zone::Battlefield));
}

#[test]
fn overseer_of_the_damned_raises_a_tapped_zombie_for_each_opponents_creature() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let token = put_token(&mut g, 2, "Zombie");
    cast(&mut g, "Overseer of the Damned", vec![Action::Yes, aim(theirs)]);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    assert!(g.obj(made[0]).tapped);
    murder(&mut g, mine, vec![]);
    murder(&mut g, token, vec![]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "yours, and a token");
}

#[test]
fn curators_ward_protects_any_permanent_and_pays_for_a_historic_one() {
    let mut g = game2();
    let stone = put(&mut g, 0, "Mind Stone");
    let ward = cast(&mut g, "Curator's Ward", vec![aim(stone)]);
    assert!(g.keywords(stone).has(Keywords::HEXPROOF));
    let n = hand_len(&g, 0);
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(zone(&g, ward), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 2);

    // A plain enchantment holds it, and isn't historic.
    let anthem = put(&mut g, 0, "Glorious Anthem");
    let ward = cast(&mut g, "Curator's Ward", vec![aim(anthem)]);
    assert_eq!(zone(&g, ward), Zone::Battlefield);
    let n = hand_len(&g, 0);
    cast(&mut g, "Disenchant", vec![aim(anthem)]);
    assert_eq!((zone(&g, ward), hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn curators_ward_draws_for_a_legend_that_returns_to_hand() {
    let mut g = game2();
    let garna = put(&mut g, 0, "Garna, Bloodfist of Keld");
    cast(&mut g, "Curator's Ward", vec![aim(garna)]);
    let n = hand_len(&g, 0);
    cast(&mut g, "Unsummon", vec![aim(garna)]);
    assert_eq!(hand_len(&g, 0), n + 1 + 2);
}

#[test]
fn zurgo_stormrender_draws_for_attacking_tokens_only() {
    let mut g = multi(4);
    let zurgo = put(&mut g, 0, "Zurgo Stormrender");
    let zombie = put_token(&mut g, 0, "Zombie");
    let theirs = put_token(&mut g, 2, "Zombie");
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bear, vec![]);
    murder(&mut g, theirs, vec![]);
    assert_eq!(life(&g), vec![40; 4]);
    cast(&mut g, "Unsummon", vec![aim(zombie)]);
    assert_eq!(life(&g), vec![40, 39, 39, 39], "it left, attacking nobody");
    attack(&mut g, &[zurgo], first);
    let warrior = tokens(&g, 0, "Warrior");
    assert_eq!(warrior.len(), 1);
    let n = hand_len(&g, 0);
    murder(&mut g, warrior[0], vec![]);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn ordeal_of_nylea_is_sacrificed_at_three_counters() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ordeal = cast(&mut g, "Ordeal of Nylea", vec![aim(bear)]);
    g.objects[bear.0 as usize].counters = 2;
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    let before = lands(&g);
    attack(&mut g, &[bear], first);
    assert_eq!(g.obj(bear).counters, 3);
    assert_eq!(zone(&g, ordeal), Zone::Graveyard);
    assert_eq!(lands(&g), before + 2);
    let new: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    assert!(new[before..].iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn ordeal_of_nylea_stays_below_three_and_when_destroyed_finds_nothing() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ordeal = cast(&mut g, "Ordeal of Nylea", vec![aim(bear)]);
    attack(&mut g, &[bear], first);
    assert_eq!((g.obj(bear).counters, zone(&g, ordeal)), (1, Zone::Battlefield));
    let n = g.battlefield.len();
    cast(&mut g, "Disenchant", vec![aim(ordeal)]);
    assert_eq!(g.battlefield.len(), n - 1, "destroyed, not sacrificed");
}

#[test]
fn prowess_of_the_fair_cares_about_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Prowess of the Fair");
    let elf = put(&mut g, 0, "Llanowar Elves");
    murder(&mut g, elf, vec![Action::Yes]);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
    let token = tokens(&g, 0, "Elf Warrior")[0];
    murder(&mut g, token, vec![Action::Yes]);
    assert!(tokens(&g, 0, "Elf Warrior").is_empty());
    let theirs = put(&mut g, 1, "Llanowar Elves");
    murder(&mut g, theirs, vec![Action::Yes]);
    assert!(tokens(&g, 0, "Elf Warrior").is_empty());
    // Yours, though an opponent controls it.
    let lent = put(&mut g, 0, "Llanowar Elves");
    g.objects[lent.0 as usize].controller = 1;
    let c = hand(&mut g, 0, "Murder");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        [aim(lent), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(tokens(&g, 0, "Elf Warrior").is_empty(), "it's a may");
    let lent = put(&mut g, 0, "Llanowar Elves");
    g.objects[lent.0 as usize].controller = 1;
    murder(&mut g, lent, vec![Action::Yes]);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
}

#[test]
fn deaths_presence_passes_the_power_on() {
    let mut g = game2();
    put(&mut g, 0, "Death's Presence");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, "Giant Growth", vec![aim(angel)]);
    let mut offered = Vec::new();
    let c = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    act(&mut g, aim(angel));
    run(&mut g, |g| {
        offered = object_targets(g);
        aim(bear)
    });
    assert_eq!(offered, vec![bear]);
    assert_eq!(g.obj(bear).counters, 7);
    murder(&mut g, theirs, vec![]);
    assert_eq!(g.obj(bear).counters, 7);
}

#[test]
fn demonic_junker_takes_one_from_each_player() {
    let mut g = multi(4);
    put(&mut g, 0, "Loxodon Warhammer");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let two = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel")];
    let three = put(&mut g, 3, "Grizzly Bears");
    let open = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
            .count()
    };
    let before = open(&g);
    let junker = cast(&mut g, "Demonic Junker", vec![aim(mine), aim(two[1]), aim(three)]);
    assert_eq!(before - open(&g), 6, "affinity for the Warhammer");
    for c in [mine, two[1], three] {
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
    assert_eq!(zone(&g, two[0]), Zone::Battlefield, "one of seat 2's");
    assert_eq!(g.obj(junker).counters, 2);
    assert!(!g.types_of(junker).creature);
    let crew = [put(&mut g, 0, "Grizzly Bears")];
    act(&mut g, Action::ActivateWith(junker, 0, crew[0]));
    settle(&mut g);
    assert!(g.types_of(junker).creature);
    assert_eq!(g.power(junker), 6);
}

#[test]
fn demonic_junker_stays_small_without_a_creature_of_yours() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Demonic Junker");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        [aim(theirs), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(g.obj(c).counters, 0);
}

#[test]
fn vincent_grows_transforms_and_comes_back() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vincent Valentine // Galian Beast");
    let angel = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, mine, vec![]);
    assert_eq!(g.obj(v).counters, 0);
    murder(&mut g, angel, vec![]);
    assert_eq!(g.obj(v).counters, 4);
    attack(&mut g, &[v], yes_or_first);
    assert!(g.obj(v).transformed);
    assert_eq!(g.def_of(v).name, "Galian Beast");
    assert!(g.keywords(v).has(Keywords::LIFELINK));
    let zcc = g.obj(v).zcc;
    murder(&mut g, v, vec![]);
    let o = g.obj(v);
    assert_eq!(
        (o.zone, o.zcc, o.tapped, o.transformed),
        (Zone::Battlefield, zcc + 2, true, false)
    );
    assert_eq!((g.power(v), o.counters), (2, 0));
    murder(&mut g, v, vec![]);
    assert_eq!(zone(&g, v), Zone::Graveyard, "Vincent himself stays dead");
}

#[test]
fn vincent_may_stay_as_he_is() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vincent Valentine // Galian Beast");
    attack(&mut g, &[v], no_or_first);
    assert!(!g.obj(v).transformed);
}

#[test]
fn hateful_eidolon_counts_your_auras_only() {
    let mut g = game2();
    put(&mut g, 0, "Hateful Eidolon");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let plain = put(&mut g, 1, "Grizzly Bears");
    for p in [0, 0, 1] {
        let a = put(&mut g, p, "Pacifism");
        attach(&mut g, a, bear);
    }
    let n = hand_len(&g, 0);
    murder(&mut g, plain, vec![]);
    assert_eq!(hand_len(&g, 0), n, "it wasn't enchanted");
    wrath(&mut g, vec![]);
    assert_eq!(hand_len(&g, 0), n + 2, "with the Eidolon itself dying");
}

#[test]
fn mask_of_griselbrand_pays_the_dead_creatures_power() {
    for pays in [true, false] {
        let mut g = game2();
        let angel = put(&mut g, 0, "Serra Angel");
        let mask = put(&mut g, 0, "Mask of Griselbrand");
        act(&mut g, Action::Activate(mask, 0));
        run(&mut g, prefer(vec![aim(angel)]));
        assert!(g.keywords(angel).has(Keywords::LIFELINK));
        let n = hand_len(&g, 0);
        murder(&mut g, angel, vec![if pays { Action::Yes } else { Action::No }]);
        let (l, k) = if pays { (36, 4) } else { (40, 0) };
        assert_eq!((g.players[0].life, hand_len(&g, 0)), (l, n + k));
        assert_eq!(zone(&g, mask), Zone::Battlefield);
    }
}

#[test]
fn scrap_trawler_returns_something_cheaper() {
    let mut g = game2();
    let trawler = put(&mut g, 0, "Scrap Trawler");
    let stone = put(&mut g, 0, "Mind Stone");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Loxodon Warhammer");
    graveyard(&mut g, 0, "Grizzly Bears");
    let kill = |g: &mut Game, name: &str, x: ObjId, pick: ObjId| {
        let c = hand(g, 0, name);
        act(g, Action::Cast(c));
        act(g, aim(x));
        let mut offered = Vec::new();
        run(g, |g| {
            offered = object_targets(g);
            aim(pick)
        });
        offered
    };
    assert_eq!(kill(&mut g, "Disenchant", stone, ring), vec![ring]);
    assert_eq!(zone(&g, ring), Zone::Hand);
    // The Trawler itself (mana value 3): the Stone (2), not the Warhammer (3) or itself.
    assert_eq!(kill(&mut g, "Murder", trawler, stone), vec![stone]);
    assert_eq!(zone(&g, stone), Zone::Hand);
}

#[test]
fn necromantic_selection_takes_anyones_creature_as_a_black_zombie() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let spell = cast(&mut g, "Necromantic Selection", vec![Action::Pick(angel)]);
    assert_eq!(
        (zone(&g, mine), zone(&g, angel)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(g.obj(angel).controller, 0);
    assert!(g.has_subtype(angel, "Zombie") && g.has_subtype(angel, "Angel"));
    assert_eq!(g.colors_of(angel), [true, false, true, false, false]);
    assert_eq!(zone(&g, spell), Zone::Exile);
}

#[test]
fn rampant_rejuvenator_fetches_its_power_in_lands() {
    let mut g = game2();
    let r = cast(&mut g, "Rampant Rejuvenator", vec![]);
    assert_eq!((g.power(r), g.obj(r).counters), (2, 2));
    cast(&mut g, "Giant Growth", vec![aim(r)]);
    let before = g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    murder(&mut g, r, vec![]);
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    assert_eq!(lands.len(), before + 5);
    assert!(lands[before..].iter().all(|&x| !g.obj(x).tapped));
}

#[test]
fn suki_makes_one_ally_a_turn_on_your_turn() {
    let mut g = game2();
    let suki = put(&mut g, 0, "Suki, Courageous Rescuer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(suki), g.power(bear)), (2, 3));
    cast(&mut g, "Unsummon", vec![aim(bear)]);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
    let stone = put(&mut g, 0, "Mind Stone");
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1, "once each turn");
    turn_of(&mut g, 4, 1);
    let ally = tokens(&g, 0, "Ally")[0];
    act(&mut g, Action::PassPriority);
    murder(&mut g, ally, vec![]);
    assert!(tokens(&g, 0, "Ally").is_empty(), "not your turn");
    turn_of(&mut g, 5, 0);
    let stone = put(&mut g, 0, "Mind Stone");
    cast(&mut g, "Disenchant", vec![aim(stone)]);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
}

#[test]
fn murderous_rider_goes_to_the_bottom_of_the_library() {
    let mut g = game2();
    let rider = put(&mut g, 0, "Murderous Rider // Swift End");
    murder(&mut g, rider, vec![]);
    assert_eq!(zone(&g, rider), Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&rider));
}

#[test]
fn swift_end_kills_for_two_life_and_the_rider_follows() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let rider = hand(&mut g, 0, "Murderous Rider // Swift End");
    act(&mut g, Action::CastOmen(rider));
    run(&mut g, prefer(vec![aim(angel)]));
    assert_eq!((zone(&g, angel), zone(&g, rider)), (Zone::Graveyard, Zone::Exile));
    assert_eq!(life(&g), vec![38, 40]);
    act(&mut g, Action::Cast(rider));
    settle(&mut g);
    assert_eq!(zone(&g, rider), Zone::Battlefield);
}

#[test]
fn arnyn_drains_a_target_opponent_for_small_creatures() {
    let mut g = multi(4);
    put(&mut g, 0, "Arnyn, Deathbloom Botanist");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    murder(&mut g, bear, vec![seat(2)]);
    murder(&mut g, theirs, vec![seat(2)]);
    assert_eq!(life(&g), vec![40; 4]);
    murder(&mut g, elf, vec![seat(2)]);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn costume_closet_moves_counters_and_gets_them_back() {
    let mut g = game2();
    let closet = cast(&mut g, "Costume Closet", vec![]);
    assert_eq!(g.obj(closet).counters, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(closet, 0));
    run(&mut g, prefer(vec![aim(bear)]));
    assert_eq!((g.obj(closet).counters, g.obj(bear).counters), (1, 1));
    murder(&mut g, plain, vec![]);
    assert_eq!(g.obj(closet).counters, 1);
    cast(&mut g, "Unsummon", vec![aim(bear)]);
    assert_eq!(g.obj(closet).counters, 2, "it had a counter on it");
}

#[test]
fn galufs_final_act_leaves_its_power_behind() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    cast(&mut g, "Galuf's Final Act", vec![aim(angel)]);
    assert_eq!(g.power(angel), 5);
    let c = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    act(&mut g, aim(angel));
    let mut who = None;
    run(&mut g, |g| {
        who = Some(g.pending);
        aim(theirs)
    });
    assert_eq!(
        who,
        Some(Pending::ChooseTarget(1)),
        "the creature's controller controls it"
    );
    assert_eq!((g.obj(theirs).counters, g.obj(mine).counters), (5, 0));
}

#[test]
fn galufs_final_act_ends_with_the_turn() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    cast(&mut g, "Galuf's Final Act", vec![aim(a)]);
    turn_of(&mut g, 5, 0);
    murder(&mut g, a, vec![aim(b)]);
    assert_eq!(g.obj(b).counters, 0);
}

#[test]
fn jenova_makes_mutants_and_draws_for_them() {
    let mut g = game2();
    let jenova = put(&mut g, 0, "Jenova, Ancient Calamity");
    g.objects[jenova.0 as usize].counters = 1;
    let bear = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), vec![bear], "another creature");
    run(&mut g, prefer(vec![aim(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
    assert!(g.has_subtype(bear, "Mutant") && g.has_subtype(bear, "Bear"));
    let n = hand_len(&g, 0);
    murder(&mut g, bear, vec![]);
    assert_eq!(hand_len(&g, 0), n + 4);
    let other = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, other, vec![]);
    assert_eq!(hand_len(&g, 0), n + 4, "not a Mutant");
}

#[test]
fn kraven_hunts_the_greatest_of_each_opponent() {
    let mut g = multi(4);
    let kraven = put(&mut g, 0, "Kraven the Hunter");
    put(&mut g, 1, "Serra Angel");
    let (small, big) = (put(&mut g, 2, "Llanowar Elves"), put(&mut g, 2, "Grizzly Bears"));
    let n = hand_len(&g, 0);
    murder(&mut g, small, vec![]);
    assert_eq!((g.obj(kraven).counters, hand_len(&g, 0)), (0, n));
    murder(&mut g, big, vec![]);
    assert_eq!(
        (g.obj(kraven).counters, hand_len(&g, 0)),
        (1, n + 1),
        "among seat 2's only"
    );
}

#[test]
fn rabid_attack_draws_for_each_that_dies() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Rabid Attack");
    act(&mut g, Action::Cast(c));
    act(&mut g, aim(bears[0]));
    act(&mut g, aim(bears[1]));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(bears.iter().map(|&b| g.power(b)).collect::<Vec<_>>(), [3, 3, 2]);
    let n = hand_len(&g, 0);
    wrath(&mut g, vec![]);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn hunt_the_mark_pays_and_turns_into_yiazmat() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let quest = cast(
        &mut g,
        "Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark",
        vec![aim(theirs)],
    );
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    end_step(&mut g);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(!g.obj(quest).transformed);
    turn_of(&mut g, 7, 0);
    let mine = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, mine, vec![]);
    end_step(&mut g);
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        1,
        "only a creature of an opponent's counts"
    );
    turn_of(&mut g, 11, 0);
    let treasure = tokens(&g, 0, "Treasure")[0];
    let def = g.obj(treasure).def;
    g.add_card(0, def, Zone::Battlefield);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, theirs, vec![]);
    end_step(&mut g);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
    assert!(g.obj(quest).transformed);
    assert_eq!((g.power(quest), g.toughness(quest)), (5, 6));
    act(&mut g, Action::ActivateWith(quest, 0, treasure));
    settle(&mut g);
    assert_ne!(zone(&g, treasure), Zone::Battlefield);
    assert!(g.obj(quest).tapped && g.keywords(quest).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn thunderbolts_conspiracy_gives_villains_a_second_life() {
    let mut g = game2();
    put(&mut g, 0, "Thunderbolts Conspiracy");
    let kraven = put(&mut g, 0, "Kraven the Hunter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bear, vec![]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    murder(&mut g, kraven, vec![]);
    assert_eq!(zone(&g, kraven), Zone::Battlefield);
    assert!(g.obj(kraven).finality);
    assert!(g.has_subtype(kraven, "Hero") && g.has_subtype(kraven, "Villain"));
    murder(&mut g, kraven, vec![]);
    assert_eq!(zone(&g, kraven), Zone::Exile, "the finality counter");
}

#[test]
fn tom_bert_and_william_turn_to_stone() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tom, Bert, and William");
    let angel = put(&mut g, 0, "Serra Angel");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(t, 0, angel));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 4 - 1);
    murder(&mut g, t, vec![]);
    assert_eq!(zone(&g, t), Zone::Battlefield);
    let types = g.types_of(t);
    assert!(types.artifact && types.legendary && !types.creature);
    assert!(!g.has_subtype(t, "Troll"));
    cast(&mut g, "Disenchant", vec![aim(t)]);
    assert_eq!(zone(&g, t), Zone::Graveyard, "they weren't a creature");
}

#[test]
fn zero_point_ballad_returns_one_at_six() {
    for x in [2u8, 6] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 2, "Serra Angel");
        let c = hand(&mut g, 0, "Zero Point Ballad");
        act(&mut g, Action::CastX(c, x));
        run(&mut g, prefer(vec![Action::Pick(angel)]));
        assert_eq!(life(&g), vec![40 - x as i32, 40, 40, 40]);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!(g.obj(angel).controller, if x == 6 { 0 } else { 2 }, "toughness 4");
    }
}

#[test]
fn ghoulish_impetus_comes_back_on_another_creature() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let aura = cast(&mut g, "Ghoulish Impetus", vec![aim(bear)]);
    assert_eq!(g.power(bear), 3);
    assert!(g.keywords(bear).has(Keywords::DEATHTOUCH));
    assert!(g.is_goaded(bear));
    let (a, b) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 3, "Serra Angel"));
    murder(&mut g, bear, vec![]);
    assert_eq!(zone(&g, aura), Zone::Graveyard);
    end_step(&mut g);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(b)
    });
    assert_eq!(offered, vec![Action::Pick(a), Action::Pick(b)]);
    assert_eq!(g.obj(aura).attached_to.map(|t| t.0), Some(b));
    assert_eq!((g.obj(aura).controller, g.power(b)), (0, 5));
}

#[test]
fn ghoulish_impetus_stays_dead_with_nothing_to_enchant() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let aura = cast(&mut g, "Ghoulish Impetus", vec![aim(bear)]);
    murder(&mut g, bear, vec![]);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, aura), Zone::Graveyard);
}

#[test]
fn life_insurance_extorts_and_pays_for_every_nontoken_creature() {
    let mut g = multi(4);
    put(&mut g, 0, "Life Insurance");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let token = put_token(&mut g, 2, "Zombie");
    murder(&mut g, theirs, vec![Action::Yes]);
    // Extort: each opponent loses 1 and seat 0 gains 3; then the Bears: 1 life, a Treasure.
    assert_eq!(life(&g), vec![40 + 3 - 1, 39, 39, 39]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    murder(&mut g, token, vec![Action::No]);
    assert_eq!(life(&g), vec![42, 39, 39, 39]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn boggart_shenanigans_may_ping_for_each_of_your_other_goblins() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Boggart Shenanigans");
    let token = put_token(&mut g, 0, "Goblin");
    let theirs = put_token(&mut g, 2, "Goblin");
    murder(&mut g, theirs, vec![seat(2), Action::Yes]);
    assert_eq!(life(&g), vec![40; 4], "not yours");
    murder(&mut g, token, vec![seat(2), Action::Yes]);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    let token = put_token(&mut g, 0, "Goblin");
    murder(&mut g, token, vec![seat(2), Action::No]);
    assert_eq!(life(&g), vec![40, 40, 39, 40], "you may");
    cast(&mut g, "Disenchant", vec![aim(s), seat(2), Action::Yes]);
    assert_eq!(life(&g), vec![40, 40, 39, 40], "another Goblin");
}

// ---- the reader's faults (reviews/p1.md) ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Each opponent of seat 0 but `not` has `k` Diregraf Ghouls (Zombies).
fn ghouls(g: &mut Game, k: usize, not: usize) {
    for q in 1..g.n_players() {
        for _ in 0..k {
            if q != not {
                put(g, q, "Diregraf Ghoul");
            }
        }
    }
}

/// CR 101.4: "Then the actions happen simultaneously." Vengeful Dead, sacrificed by the active player,
/// sees the Zombies the others sacrifice, with or without a choice.
#[test]
fn each_player_sacrifices_at_once() {
    for n in [2, 4] {
        for choices in [false, true] {
            let mut g = multi(n);
            let dead = put(&mut g, 0, "Vengeful Dead");
            ghouls(&mut g, 1 + choices as usize, 0);
            if choices {
                cast(&mut g, "Fleshbag Marauder", vec![Action::Pick(dead)]); // one creature each
            } else {
                cast(&mut g, "Tergrid's Shadow", vec![]); // two each
            }
            assert_eq!(zone(&g, dead), Zone::Graveyard);
            let mut lives = vec![40 - n as i32; n];
            lives[0] = 40;
            assert_eq!(
                life(&g),
                lives,
                "itself and a Zombie of each opponent, choices: {choices}"
            );
        }
    }
}

/// The same for "each opponent": the first one's Vengeful Dead sees the other opponents' Zombies.
#[test]
fn each_opponent_sacrifices_at_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dead = put(&mut g, 1, "Vengeful Dead");
        ghouls(&mut g, 1, 1);
        let portal = hand(&mut g, 0, "Portal to Phyrexia");
        g.move_card(portal, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(zone(&g, dead), Zone::Graveyard);
        let mut lives = vec![40 - (n as i32 - 1); n];
        lives[1] = 40;
        assert_eq!(life(&g), lives);
    }
}

/// Death Cloud: "Each player loses X life, then discards X cards, then sacrifices X creatures of their
/// choice, then sacrifices X lands of their choice."
#[test]
fn death_cloud_sacrifices_at_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Vengeful Dead");
        ghouls(&mut g, 1, 0);
        let cloud = hand(&mut g, 0, "Death Cloud");
        act(&mut g, Action::CastX(cloud, 1));
        settle(&mut g);
        let mut lives = vec![40 - 1 - n as i32; n];
        lives[0] = 39;
        assert_eq!(life(&g), lives);
    }
}

/// Vile Mutilator: "each opponent sacrifices a nontoken enchantment of their choice, then sacrifices a
/// nontoken creature of their choice": two events. Hateful Eidolon went in the first, so it doesn't see
/// the enchanted creature of the second.
#[test]
fn what_comes_then_is_another_event() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let eidolon = put(&mut g, q, "Hateful Eidolon");
        let bear = put(&mut g, q, "Grizzly Bears");
        let aura = put(&mut g, q, "Pacifism");
        attach(&mut g, aura, bear);
        let before = hand_len(&g, q);
        let mutilator = hand(&mut g, 0, "Vile Mutilator");
        g.move_card(mutilator, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        run(&mut g, prefer(vec![Action::Pick(eidolon)]));
        assert_eq!(
            (zone(&g, eidolon), zone(&g, bear)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(hand_len(&g, q), before, "{n} seats");
    }
}

/// Seat 0's end step comes; how many Treasures Hunt the Mark made.
fn hunted(g: &mut Game) -> usize {
    end_step(g);
    settle(g);
    tokens(g, 0, "Treasure").len()
}

const HUNT: &str = "Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark";

/// CR 903.9a: a commander is put into the graveyard first, so an opponent's that goes to the command zone
/// died. One that would be exiled didn't.
#[test]
fn hunt_the_mark_counts_a_commander_that_died() {
    for n in [2, 4] {
        for (kill, treasures) in [("Murder", 1), ("Swords to Plowshares", 0)] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, HUNT);
            let c = g.commanders[q].expect("a commander");
            g.move_card(c, Zone::Battlefield);
            cast(&mut g, kill, vec![aim(c)]);
            assert_eq!(zone(&g, c), Zone::Command);
            assert_eq!(hunted(&mut g), treasures, "{n} seats, {kill}");
        }
        // Your own commander isn't an opponent's creature.
        let mut g = multi(n);
        put(&mut g, 0, HUNT);
        let c = g.commanders[0].expect("a commander");
        g.move_card(c, Zone::Battlefield);
        murder(&mut g, c, vec![]);
        assert_eq!(hunted(&mut g), 0, "{n} seats");
    }
}

/// CR 800.4i: what an opponent who has left the game did this turn still counts. (With two players the
/// game is over then: there the same without anyone leaving.)
#[test]
fn hunt_the_mark_counts_an_opponent_who_left() {
    for (n, q) in [(2, 1), (4, 1), (4, 2), (4, 3)] {
        for theirs in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, HUNT);
            let bear = put(&mut g, if theirs { q } else { 0 }, "Grizzly Bears");
            murder(&mut g, bear, vec![]);
            if n == 4 {
                g.players[q].life = 0;
            }
            assert_eq!(hunted(&mut g), theirs as usize, "seat {q} of {n}");
            assert_eq!(g.has_left(q), n == 4);
        }
    }
}

/// CR 614.12: what it is as it enters counts. Tom, Bert, and William come back as an artifact, not a
/// creature: no "creature enters", no riot, not tapped; but an artifact enters.
#[test]
fn tom_bert_and_william_enter_as_an_artifact_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        for name in ["Soul Warden", "Rhythm of the Wild", "Reckless Fireweaver"] {
            put(&mut g, 0, name);
        }
        for name in ["Soul Warden", "Authority of the Consuls"] {
            put(&mut g, q, name);
        }
        let t = put(&mut g, 0, "Tom, Bert, and William");
        murder(&mut g, t, vec![]);
        assert_eq!(zone(&g, t), Zone::Battlefield);
        assert!(g.types_of(t).artifact && !g.types_of(t).creature);
        let mut lives = vec![39; n]; // the Fireweaver
        lives[0] = 40;
        assert_eq!(life(&g), lives, "{n} seats");
        assert!(!g.obj(t).tapped);
        assert_eq!(g.obj(t).counters, 0, "no riot");
        assert!(!g.keywords(t).has(Keywords::HASTE));
    }
}

/// Containment Priest: "If a nontoken creature would enter and it wasn't cast, exile it instead."
#[test]
fn containment_priest_lets_an_artifact_in() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, q, "Containment Priest");
        let t = put(&mut g, 0, "Tom, Bert, and William");
        murder(&mut g, t, vec![]);
        assert_eq!(zone(&g, t), Zone::Battlefield, "{n} seats");
        assert!(!g.types_of(t).creature);
    }
}

/// A creature card can't leave the graveyard under Grafdigger's Cage. What comes back later, by another
/// card, is a creature.
#[test]
fn a_return_that_fails_changes_nothing_later() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let cage = put(&mut g, q, "Grafdigger's Cage");
        let t = put(&mut g, 0, "Tom, Bert, and William");
        murder(&mut g, t, vec![]);
        assert_eq!(zone(&g, t), Zone::Graveyard);
        cast(&mut g, "Disenchant", vec![aim(cage)]);
        cast(&mut g, "Reanimate", vec![aim(t)]);
        assert_eq!(zone(&g, t), Zone::Battlefield);
        assert!(g.types_of(t).creature, "{n} seats");
    }
}

/// CR 608.2k: "it" is the creature that attacked, also when the Aura has left or is on another creature as
/// the trigger resolves.
#[test]
fn ordeal_of_nylea_remembers_the_attacker() {
    for n in [2, 4] {
        for had in [0, 2] {
            for moved in [false, true] {
                let mut g = multi(n);
                let q = far(&g);
                let bear = put(&mut g, 0, "Grizzly Bears");
                let other = put(&mut g, 0, "Grizzly Bears");
                let ordeal = cast(&mut g, "Ordeal of Nylea", vec![aim(bear)]);
                g.objects[bear.0 as usize].counters = had;
                g.objects[other.0 as usize].counters = 3;
                let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
                let before = lands(&g);
                advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
                let attack = if n > 2 {
                    Action::AttackPlayer(bear, q)
                } else {
                    Action::Attack(bear)
                };
                act(&mut g, attack);
                act(&mut g, Action::FinishAttacks);
                assert_eq!(g.pending, Pending::Priority(0));
                assert_eq!(g.items.len(), 1, "the attack trigger");
                if moved {
                    attach(&mut g, ordeal, other);
                    settle(&mut g);
                } else {
                    cast(&mut g, "Disenchant", vec![aim(ordeal)]);
                }
                assert_eq!(g.obj(bear).counters, had + 1, "{n} seats, moved: {moved}");
                assert_eq!(g.obj(other).counters, 3);
                // Sacrificed only if it's there and the attacker has three.
                let sacrificed = moved && had == 2;
                assert_eq!(lands(&g) - before, if sacrificed { 2 } else { 0 });
                let there = zone(&g, ordeal) == Zone::Battlefield;
                assert_eq!(there, moved && !sacrificed);
            }
        }
    }
}

/// CR 800.4d: a triggered ability of a player who has left isn't put on the stack. The far seat had taken
/// seat 0's Ghoulish Impetus: it comes back for that player, or not at all.
#[test]
fn ghoulish_impetus_doesnt_return_for_a_player_who_left() {
    for (n, leaves) in [(2, false), (4, false), (4, true)] {
        let mut g = multi(n);
        let q = far(&g);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let aura = cast(&mut g, "Ghoulish Impetus", vec![aim(bear)]);
        g.objects[aura.0 as usize].controller = q;
        let angel = put(&mut g, 0, "Serra Angel");
        murder(&mut g, bear, vec![]);
        assert_eq!(zone(&g, aura), Zone::Graveyard);
        if leaves {
            g.players[q].life = 0;
        }
        end_step(&mut g);
        settle(&mut g);
        assert_eq!(g.has_left(q), leaves);
        if leaves {
            assert_eq!(zone(&g, aura), Zone::Graveyard);
        } else {
            assert_eq!(g.obj(aura).attached_to.map(|t| t.0), Some(angel), "{n} seats");
            assert_eq!(g.obj(aura).controller, q);
        }
    }
}

// ---- what the first tests left out ----

/// "Power or toughness 1 or less": either is enough.
#[test]
fn arnyn_asks_for_either_one() {
    for n in [2, 4] {
        for (name, drained) in [
            ("Fleshbag Marauder", 2),
            ("Wall of Omens", 2),
            ("Grizzly Bears", 0),
        ] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, "Arnyn, Deathbloom Botanist");
            let c = put(&mut g, 0, name); // 3/1, 0/4, 2/2
            murder(&mut g, c, vec![seat(q)]);
            assert_eq!(
                (life(&g)[0], life(&g)[q]),
                (40 + drained, 40 - drained),
                "{name}, {n} seats"
            );
        }
    }
}

/// Modified (CR 700.9): equipped, or enchanted by an Aura its controller controls.
#[test]
fn costume_closet_knows_every_kind_of_modified() {
    for n in [2, 4] {
        for (name, whose, more) in [
            ("Bonesplitter", 0, 1),
            ("Pacifism", 0, 1),
            ("Pacifism", n / 2, 0),
            ("Bonesplitter", n / 2, 1),
        ] {
            let mut g = multi(n);
            let closet = cast(&mut g, "Costume Closet", vec![]);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let on_it = put(&mut g, whose, name);
            attach(&mut g, on_it, bear);
            cast(&mut g, "Unsummon", vec![aim(bear)]);
            assert_eq!(
                g.obj(closet).counters,
                2 + more,
                "seat {whose}'s {name}, {n} seats"
            );
        }
    }
}

/// "Under its owner's control": a Villain you'd taken goes back to its owner.
#[test]
fn thunderbolts_conspiracy_returns_a_taken_villain_to_its_owner() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Thunderbolts Conspiracy");
        let kraven = put(&mut g, q, "Kraven the Hunter");
        g.objects[kraven.0 as usize].controller = 0;
        murder(&mut g, kraven, vec![]);
        assert_eq!(zone(&g, kraven), Zone::Battlefield);
        assert_eq!(g.obj(kraven).controller, q, "{n} seats");
        assert!(g.obj(kraven).finality && g.has_subtype(kraven, "Hero"));
    }
}
