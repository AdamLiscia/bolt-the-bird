//! Push 4 core, lane dmgchange. Scripts in src/scripts/w4_c_dmgchange.rs. Helpers copied from
//! tests/w4_c_prevent2.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    put(g, p, "Mountain"); // other spells may have used the Mountains there are
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// Passes until `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::Priority(p));
}

/// Casts `card` with `target`, and leaves it on the stack.
fn cast_only(g: &mut Game, cast: Action, target: Option<Target>) {
    act(g, cast);
    if let Some(t) = target {
        act(g, Action::Target(t));
    }
    assert!(!g.items.is_empty());
}

/// Chooses these targets in this order and then no more; the first legal answer to anything else.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return l[0];
        }
        match left.next() {
            Some(t) => {
                assert!(l.contains(&Action::Target(t)), "{t:?} isn't offered");
                Action::Target(t)
            }
            None => Action::No,
        }
    }
}

/// Activates the first ability of `id`, whatever is offered for its cost first.
fn activate(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) => x == id,
            _ => false,
        })
        .expect("the ability can be activated");
    act(g, a);
    run(g, f);
}

/// Casts `card` with these mode pairs' number `mode`.
fn cast_mode(g: &mut Game, card: ObjId, mode: u8, want: Vec<Target>) {
    act(g, Action::CastModal(card, mode));
    run(g, only(want));
}

/// Deals 3 to `t` with seat `p`'s Lightning Bolt from an empty stack, whoever's turn it is.
fn bolt_from(g: &mut Game, p: usize, t: Target) {
    priority_to(g, p);
    bolt(g, p, t);
}

#[test]
fn every_lane_w4_c_dmgchange_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_DMGCHANGE_SCRIPTED {
        supported(name);
    }
}

/// Every test plays at two seats and at four.
const SEATS: [usize; 2] = [2, 4];

fn power(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn games_without_these_cards_stay_the_same() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "Bident of Thassa");
        let raptor = put(&mut g, 0, "Ripjaw Raptor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let before = hand_len(&g, 0);
        bolt(&mut g, 0, obj(raptor));
        assert_eq!(hand_len(&g, 0), before + 1, "enrage once");
        assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
        let life = lost(&mut g, 1, |g| fight(g, 1, &[bear], &[], yes_or_first));
        assert_eq!(life, 2);
        assert_eq!(hand_len(&g, 0), before + 2, "Bident once");
        assert!(!g.w4cct.on && !g.w4c_dmgmod.on);
    }
}

// ---- damage changes ----

/// Casts Sawhorn Nemesis and chooses seat `q`.
fn sawhorn(g: &mut Game, q: usize) {
    let card = hand(g, 0, "Sawhorn Nemesis");
    cast_with(g, card, |g: &Game| match g.decision {
        Some(Decision::ChooseEnterMode { .. }) => Action::Mode(u8::from(q == 0)),
        _ => Action::ChoosePlayer(q),
    });
}

#[test]
fn sawhorn_nemesis_doubles_damage_to_the_chosen_player_and_theirs() {
    for n in SEATS {
        let q = n - 1;
        let mut g = multi(n);
        sawhorn(&mut g, q);
        let angel = put(&mut g, q, "Serra Angel");
        let mine = put(&mut g, 0, "Serra Angel");
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 6);
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
        if n > 2 {
            assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
        }
        bolt(&mut g, 0, obj(mine));
        assert!(alive(&g, mine));
        bolt(&mut g, 0, obj(angel));
        assert!(!alive(&g, angel));
        assert_eq!(lost(&mut g, q, |g| fight(g, q, &[mine], &[], first)), 8);
    }
}

#[test]
fn sawhorn_nemesis_may_choose_its_controller() {
    for n in SEATS {
        let mut g = multi(n);
        sawhorn(&mut g, 0);
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 6);
        assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
    }
}

/// Another player gains control of `x`.
fn give(g: &mut Game, x: ObjId, to: usize) {
    g.objects[x.0 as usize].controller = to;
}

#[test]
fn sawhorn_nemesis_keeps_the_chosen_player_under_another_controller() {
    for n in SEATS {
        for q in [0, 1] {
            let mut g = multi(n);
            sawhorn(&mut g, q);
            let it = named(&g, 0, "Sawhorn Nemesis")[0];
            for to in [1, n - 1, 0] {
                give(&mut g, it, to);
                for p in 0..n {
                    let want = if p == q { 6 } else { 3 };
                    let got = lost(&mut g, p, |g| bolt(g, 0, Target::Player(p)));
                    assert_eq!(got, want, "seat {p}, {q} chosen, {to} controls it");
                }
            }
        }
    }
}

/// Answers "choose a player" with seat `q` for a creature of seat 0's.
fn choosing(q: usize) -> impl Fn(&Game) -> Option<Action> {
    move |g: &Game| match g.decision {
        Some(Decision::ChooseEnterMode { .. }) => Some(Action::Mode(u8::from(q == 0))),
        Some(Decision::ChooseOpponent { .. }) => Some(Action::ChoosePlayer(q)),
        _ => None,
    }
}

#[test]
fn sewer_nemesis_keeps_the_chosen_player_under_another_controller() {
    for n in SEATS {
        for q in [0, 1] {
            let mut g = multi(n);
            for p in 0..n {
                for _ in 0..=p {
                    graveyard(&mut g, p, "Plains");
                }
            }
            let it = hand(&mut g, 0, "Sewer Nemesis");
            let choice = choosing(q);
            cast_with(&mut g, it, |g: &Game| choice(g).unwrap_or_else(|| first(g)));
            assert_eq!(power(&g, it), (q as i32 + 1, q as i32 + 1));
            give(&mut g, it, 1);
            assert_eq!(power(&g, it), (q as i32 + 1, q as i32 + 1), "{q} is still chosen");
            // Seat 0 casts a spell: it mills only if it's the chosen player.
            let library = |g: &Game| -> Vec<usize> { (0..n).map(|p| g.players[p].library.len()).collect() };
            let mut want = library(&g);
            bolt(&mut g, 0, Target::Player(1));
            if q == 0 {
                want[0] -= 1;
            }
            assert_eq!(library(&g), want, "{n} seats, {q} chosen");
        }
    }
}

#[test]
fn sewer_nemesis_that_was_blinked_still_mills_for_the_spells_before() {
    for n in SEATS {
        let mut g = multi(n);
        for p in 0..n {
            graveyard(&mut g, p, "Plains");
        }
        let it = hand(&mut g, 0, "Sewer Nemesis");
        let you = choosing(0);
        cast_with(&mut g, it, |g: &Game| you(g).unwrap_or_else(|| first(g)));
        let before = g.players[0].library.len();
        // Cloudshift triggers it, and resolves before anything else once its trigger has.
        let blink = hand(&mut g, 0, "Cloudshift");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_only(&mut g, Action::Cast(bolt), Some(Target::Player(1)));
        cast_only(&mut g, Action::Cast(blink), Some(obj(it)));
        let opponent = choosing(1);
        run(&mut g, |g: &Game| opponent(g).unwrap_or_else(|| first(g)));
        assert!(alive(&g, it));
        assert_eq!(
            g.players[0].library.len(),
            before - 2,
            "one for each of the two spells"
        );
        assert_eq!(
            power(&g, it).0 as usize,
            g.players[1].graveyard.len(),
            "seat 1 is chosen now"
        );
    }
}

#[test]
fn torture_pit_adds_two_only_while_unlocked_and_to_players() {
    for n in SEATS {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 1, "Serra Angel");
        let room = hand(&mut g, 0, "Spiked Corridor // Torture Pit");
        cast_with(&mut g, room, first);
        assert_eq!(tokens(&g, 0, "Devil").len(), 3);
        assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3, "locked");
        act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Devil").len(), 3);
        assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 5);
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
        bolt(&mut g, 0, obj(angel));
        assert!(alive(&g, angel), "a permanent isn't an opponent");
        assert_eq!(lost(&mut g, 1, |g| fight(g, 1, &[bear], &[], first)), 2, "combat");
    }
}

#[test]
fn tornado_elemental_hits_fliers_and_may_ignore_blockers() {
    for n in SEATS {
        let mut g = multi(n);
        let fliers = [put(&mut g, 0, "Serra Angel"), put(&mut g, n - 1, "Serra Angel")];
        let bear = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Tornado Elemental");
        cast_with(&mut g, card, first);
        assert!(fliers.iter().all(|&x| !alive(&g, x)));
        assert!(alive(&g, bear));
        for (yes, want) in [(true, 6), (false, 0)] {
            let mut g = multi(n);
            let it = put(&mut g, 0, "Tornado Elemental");
            let bear = put(&mut g, 1, "Grizzly Bears");
            let answer = if yes { yes_or_first } else { no_or_first };
            let got = lost(&mut g, 1, |g| fight(g, 1, &[it], &[(bear, it)], answer));
            assert_eq!(got, want);
            assert_eq!(alive(&g, bear), yes);
        }
    }
}

#[test]
fn drogskol_reinforcements_gives_spirits_melee_and_prevents_noncombat_damage() {
    for n in SEATS {
        let mut g = multi(n);
        let it = put(&mut g, 0, "Drogskol Reinforcements");
        let spirit = put(&mut g, 0, "Selfless Spirit");
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Drogskol Reinforcements"); // another player's gives yours nothing
        bolt(&mut g, 0, obj(it));
        bolt(&mut g, 0, obj(spirit));
        assert!(alive(&g, it) && alive(&g, spirit));
        let got = lost(&mut g, 1, |g| fight(g, 1, &[it, spirit, bear], &[], first));
        assert_eq!(got, 3 + 3 + 2);
        assert_eq!(power(&g, spirit), (3, 2), "until end of turn");
        bolt(&mut g, 0, obj(bear));
        assert!(!alive(&g, bear));
    }
}

#[test]
fn gallifrey_falls_exiles_what_would_die_this_turn() {
    for n in SEATS {
        let mut g = multi(n);
        let bears = [
            put(&mut g, 0, "Grizzly Bears"),
            put(&mut g, n - 1, "Grizzly Bears"),
        ];
        let big = put(&mut g, 1, "Tornado Elemental");
        let card = hand(&mut g, 0, "Gallifrey Falls // No More");
        cast_with(&mut g, card, first);
        for b in bears {
            assert_eq!(g.obj(b).zone, Zone::Exile);
        }
        assert!(alive(&g, big));
        bolt(&mut g, 0, obj(big));
        assert_eq!(g.obj(big).zone, Zone::Exile, "later in the turn too");
    }
}

#[test]
fn no_more_phases_out_the_chosen_creatures_alone_or_fused() {
    for n in SEATS {
        for fused in [false, true] {
            let mut g = multi(n);
            let mine: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
            let theirs = put(&mut g, 1, "Grizzly Bears");
            let card = hand(&mut g, 0, "Gallifrey Falls // No More");
            let cast = if fused {
                Action::CastKicked(card)
            } else {
                Action::CastOmen(card)
            };
            act(&mut g, cast);
            assert!(!object_targets(&g).contains(&theirs));
            run(&mut g, only(vec![obj(mine[0]), obj(mine[1])]));
            assert!(g.phased_out_now(mine[0]) && g.phased_out_now(mine[1]));
            assert!(!g.phased_out_now(mine[2]));
            if fused {
                assert_eq!(g.obj(mine[2]).zone, Zone::Exile);
                assert_eq!(g.obj(theirs).zone, Zone::Exile);
            } else {
                assert!(alive(&g, mine[2]) && alive(&g, theirs));
            }
        }
    }
}

// ---- triggers an additional time ----

#[test]
fn felix_five_boots_doubles_combat_damage_triggers_of_your_permanents() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "Felix Five-Boots");
        put(&mut g, 0, "Bident of Thassa");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let raptor = put(&mut g, 0, "Ripjaw Raptor");
        let before = hand_len(&g, 0);
        bolt(&mut g, 0, obj(raptor));
        assert_eq!(hand_len(&g, 0), before + 1, "damage to a creature: once");
        fight(&mut g, 1, &[bear], &[], yes_or_first);
        assert_eq!(hand_len(&g, 0), before + 3, "Bident twice");
    }
}

#[test]
fn felix_five_boots_leaves_other_players_triggers_alone() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 1, "Felix Five-Boots");
        put(&mut g, 0, "Bident of Thassa");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let before = hand_len(&g, 0);
        fight(&mut g, 1, &[bear], &[], yes_or_first);
        assert_eq!(hand_len(&g, 0), before + 1);
    }
}

#[test]
fn wayta_doubles_enrage_and_not_combat_damage_to_players() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "Wayta, Trainer Prodigy");
        put(&mut g, 0, "Bident of Thassa");
        let raptor = put(&mut g, 0, "Ripjaw Raptor");
        let theirs = put(&mut g, 1, "Ripjaw Raptor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let (a, b) = (hand_len(&g, 0), hand_len(&g, 1));
        bolt(&mut g, 0, obj(raptor));
        bolt(&mut g, 0, obj(theirs));
        assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (a + 2, b + 1));
        fight(&mut g, 1, &[bear], &[], yes_or_first);
        assert_eq!(hand_len(&g, 0), a + 3, "Bident once");
    }
}

#[test]
fn waytas_fight_costs_two_less_with_two_of_your_creatures() {
    for n in SEATS {
        for (yours, left) in [(true, 2), (false, 0)] {
            let mut g = multi_with(n, 0);
            let forests: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Forest")).collect();
            let wayta = put(&mut g, 0, "Wayta, Trainer Prodigy");
            let raptor = put(&mut g, 0, "Ripjaw Raptor");
            let bear = put(&mut g, if yours { 0 } else { 1 }, "Grizzly Bears");
            let before = hand_len(&g, 0);
            activate(&mut g, wayta, only(vec![obj(raptor), obj(bear)]));
            assert!(!alive(&g, bear) && alive(&g, raptor));
            assert_eq!(hand_len(&g, 0), before + 2, "enrage twice");
            let untapped = forests.iter().filter(|&&f| !g.obj(f).tapped).count();
            assert_eq!(untapped, left);
        }
    }
}

fn multi_with(n: usize, k: usize) -> Game {
    let mut g = game_with(n, k);
    g.multi_combat = n > 2;
    g
}

#[test]
fn wulfgar_doubles_attack_triggers_of_your_permanents() {
    for n in SEATS {
        let mut g = multi(n);
        let it = put(&mut g, 0, "Wulfgar of Icewind Dale");
        assert_eq!(
            lost(&mut g, 1, |g| fight(g, 1, &[it], &[], first)),
            4 + 2,
            "melee twice"
        );
        // Under an opponent's Wulfgar your attack triggers happen once.
        let mut g = multi(n);
        put(&mut g, 1, "Wulfgar of Icewind Dale");
        let it = put(&mut g, 0, "Drogskol Reinforcements");
        assert_eq!(lost(&mut g, 1, |g| fight(g, 1, &[it], &[], first)), 3);
    }
}

#[test]
fn melee_counts_each_opponent_attacked() {
    let mut g = multi(4);
    let it = put(&mut g, 0, "Wulfgar of Icewind Dale");
    put(&mut g, 0, "Drogskol Reinforcements");
    let spirit = put(&mut g, 0, "Selfless Spirit");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(it, 1));
    act(&mut g, Action::AttackPlayer(spirit, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(power(&g, it), (4 + 4, 4 + 4), "+2/+2 twice");
    assert_eq!(power(&g, spirit), (2 + 4, 1 + 4), "granted melee twice");
}

// ---- exchanged power, discards ----

#[test]
fn serene_master_exchanges_power_until_end_of_combat() {
    for n in SEATS {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let master = put(&mut g, 1, "Serene Master");
        fight(&mut g, 1, &[bear], &[(master, bear)], first);
        assert!(!alive(&g, bear) && alive(&g, master));
        assert_eq!(power(&g, master), (0, 2), "the combat is over");
        // A creature that lives has its own power back too.
        let mut g = multi(n);
        let raptor = put(&mut g, 0, "Ripjaw Raptor");
        let master = put(&mut g, 1, "Serene Master");
        declare(&mut g, 1, &[raptor]);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let (blocker, attacker) = (master, raptor);
        act(&mut g, Action::Block { blocker, attacker });
        act(&mut g, Action::FinishBlocks);
        settle(&mut g);
        assert_eq!((g.power(master), g.power(raptor)), (4, 0));
        advance(&mut g, |g| {
            g.step == Step::EndCombat && g.pending == Pending::Priority(0)
        });
        assert_eq!(
            (g.power(master), g.power(raptor)),
            (4, 0),
            "CR 511.2: until the combat phase ends"
        );
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(alive(&g, master));
        assert_eq!((g.power(master), g.power(raptor)), (0, 4));
    }
}

#[test]
fn serene_masters_exchange_ends_with_the_combat_phase_when_main_phases_are_skipped() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 1, "Fatespinner");
        let raptor = put(&mut g, 0, "Ripjaw Raptor");
        let master = put(&mut g, 1, "Serene Master");
        let turn = g.turn;
        advance(&mut g, |g| {
            g.turn > turn && g.active == 0 && g.pending == Pending::Decide(0) && g.step == Step::Upkeep
        });
        act(&mut g, Action::Mode(1)); // the main phases
        declare(&mut g, 1, &[raptor]);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let (blocker, attacker) = (master, raptor);
        act(&mut g, Action::Block { blocker, attacker });
        act(&mut g, Action::FinishBlocks);
        settle(&mut g);
        assert_eq!((g.power(master), g.power(raptor)), (4, 0));
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!((g.power(master), g.power(raptor)), (0, 4));
    }
}

#[test]
fn nantuko_cultivator_discards_the_chosen_lands() {
    for n in SEATS {
        for k in 0..=2 {
            let mut g = multi(n);
            let lands = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Island")];
            let bear = hand(&mut g, 0, "Grizzly Bears");
            let card = hand(&mut g, 0, "Nantuko Cultivator");
            let before = hand_len(&g, 0);
            let mut left = lands[..k].iter();
            cast_with(&mut g, card, |g: &Game| {
                let l = g.legal_actions();
                assert!(l.contains(&Action::No) && !l.contains(&Action::Discard(bear)));
                left.next().map_or(Action::No, |&c| Action::Discard(c))
            });
            assert_eq!(power(&g, card), (2 + k as i32, 2 + k as i32));
            assert_eq!(hand_len(&g, 0), before - 1, "as many drawn as discarded");
            for (i, &c) in lands.iter().enumerate() {
                assert_eq!(g.obj(c).zone == Zone::Graveyard, i < k);
            }
        }
    }
}

#[test]
fn fiery_encore_deals_the_discarded_nonland_cards_mana_value() {
    for n in SEATS {
        for (name, dies) in [("Serra Angel", true), ("Plains", false)] {
            let mut g = multi(n);
            let angel = put(&mut g, 1, "Serra Angel");
            let discard = hand(&mut g, 0, name);
            let card = hand(&mut g, 0, "Fiery Encore");
            let before = hand_len(&g, 0);
            cast_with(&mut g, card, |g: &Game| {
                let l = g.legal_actions();
                let want = [Action::Discard(discard), Action::Target(obj(angel))];
                want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            });
            assert_eq!(g.obj(discard).zone, Zone::Graveyard);
            assert_eq!(hand_len(&g, 0), before - 1, "one cast, one discarded, one drawn");
            assert_eq!(alive(&g, angel), !dies);
        }
    }
}

#[test]
fn fiery_encore_storms() {
    for n in SEATS {
        let mut g = multi(n);
        let bears = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
        bolt(&mut g, 0, Target::Player(1));
        let discards = [hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears")];
        let card = hand(&mut g, 0, "Fiery Encore");
        cast_with(&mut g, card, |g: &Game| {
            let l = g.legal_actions();
            let targets = bears.iter().map(|&b| Action::Target(obj(b)));
            let mut want = discards.iter().map(|&c| Action::Discard(c)).chain(targets);
            want.find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert!(bears.iter().all(|&b| !alive(&g, b)), "the spell and one copy");
    }
}

// ---- villainous choices ----

/// Answers seat `q`'s villainous choice with `mode(q)`, and everything else with the first answer.
fn villain(mode: impl Fn(usize) -> u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match (&g.decision, g.pending) {
        (Some(Decision::W4cP3Villainous), Pending::Decide(q)) => Action::Mode(mode(q)),
        _ => first(g),
    }
}

fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    // The last one added is the top card.
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

#[test]
fn the_dalek_emperor_asks_each_opponent_at_combat() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "The Dalek Emperor");
        let bears: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        // Seat 1 sacrifices, the others give you a Dalek.
        run(&mut g, villain(|q| u8::from(q != 1)));
        assert!(!alive(&g, bears[0]));
        assert!(bears[1..].iter().all(|&b| alive(&g, b)));
        let daleks = tokens(&g, 0, "Dalek");
        assert_eq!(daleks.len(), n - 2);
        for d in daleks {
            assert_eq!(power(&g, d), (3, 3));
            assert!(g.keywords(d).has(Keywords::HASTE) && g.keywords(d).has(Keywords::MENACE));
        }
    }
}

#[test]
fn the_dalek_emperor_costs_less_for_each_dalek() {
    for n in SEATS {
        let mut g = multi_with(n, 0);
        for _ in 0..5 {
            put(&mut g, 0, "Swamp");
        }
        put(&mut g, 0, "Mountain");
        let card = hand(&mut g, 0, "The Dalek Emperor");
        assert!(!g.legal_actions().contains(&Action::Cast(card)));
        put(&mut g, 0, "The Dalek Emperor");
        assert!(
            g.legal_actions().contains(&Action::Cast(card)),
            "six mana for {{4}}{{B}}{{R}}"
        );
    }
}

#[test]
fn ensnared_by_the_mara_casts_a_card_or_deals_the_total() {
    for n in SEATS {
        let mut g = multi(n);
        let top = on_top(&mut g, 1, &["Plains", "Grizzly Bears", "Serra Angel"]);
        if n > 2 {
            on_top(
                &mut g,
                2,
                &["Grizzly Bears", "Plains", "Serra Angel", "Grizzly Bears"],
            );
        }
        let card = hand(&mut g, 0, "Ensnared by the Mara");
        let before = life(&g);
        // Seat 1: exile until a nonland card; seat 2: four cards; seat 3: four Plains.
        cast_with(&mut g, card, villain(|q| u8::from(q != 1)));
        assert_eq!(g.obj(top[0]).zone, Zone::Exile);
        assert_eq!(g.obj(top[1]).zone, Zone::Exile);
        assert_eq!(g.obj(top[2]).zone, Zone::Library);
        let mut after = before.clone();
        if n > 2 {
            after[2] -= 2 + 5 + 2;
        }
        assert_eq!(life(&g), after);
        assert_eq!(g.pending, Pending::FreeCast(0));
        act(&mut g, Action::Cast(top[1]));
        settle(&mut g);
        assert!(alive(&g, top[1]));
        assert_eq!(g.obj(top[1]).controller, 0);
    }
}

#[test]
fn ensnared_by_the_mara_hits_seat_one_for_four_cards() {
    for n in SEATS {
        let mut g = multi(n);
        on_top(
            &mut g,
            1,
            &["Serra Angel", "Plains", "Grizzly Bears", "Plains", "Serra Angel"],
        );
        let card = hand(&mut g, 0, "Ensnared by the Mara");
        let got = lost(&mut g, 1, |g| cast_with(g, card, villain(|_| 1)));
        assert_eq!(got, 5 + 2);
    }
}

#[test]
fn hunted_by_the_family_asks_each_creatures_controller() {
    for n in SEATS {
        let mut g = multi(n);
        let angels = [put(&mut g, 1, "Serra Angel"), put(&mut g, n - 1, "Serra Angel")];
        let mine = put(&mut g, 0, "Serra Angel");
        let card = hand(&mut g, 0, "Hunted by The Family");
        act(&mut g, Action::Cast(card));
        assert!(!object_targets(&g).contains(&mine));
        let mut target = only(vec![obj(angels[0]), obj(angels[1])]);
        let mut asked = Vec::new();
        run(&mut g, |g: &Game| match (&g.decision, g.pending) {
            (Some(Decision::W4cP3Villainous), Pending::Decide(q)) => {
                asked.push(q);
                Action::Mode(u8::from(asked.len() == 2)) // the first becomes a Human
            }
            _ => target(g),
        });
        assert_eq!(asked, [1, n - 1]);
        assert_eq!(power(&g, angels[0]), (1, 1));
        assert!(!g.keywords(angels[0]).has(Keywords::FLYING) && g.has_subtype(angels[0], "Human"));
        assert_eq!(power(&g, angels[1]), (4, 4));
        let copies = tokens(&g, 0, "Serra Angel");
        assert_eq!(copies.len(), 1);
        assert!(g.keywords(copies[0]).has(Keywords::FLYING));
        assert_eq!(g.colors_of(angels[0]), [true, false, false, false, false]);
        // It stays a Human after the turn.
        let turn = g.turn;
        advance(&mut g, |g| g.turn > turn && g.step == Step::Main1);
        assert_eq!(power(&g, angels[0]), (1, 1));
        assert!(!g.keywords(angels[0]).has(Keywords::FLYING) && g.has_subtype(angels[0], "Human"));
    }
}

/// CR 701.55d: one player at a time in APNAP order, whatever the order of the targets; one player's
/// creatures in the targets' order.
#[test]
fn hunted_by_the_family_asks_in_turn_order() {
    for n in SEATS {
        let mut g = multi(n);
        let q = n - 1;
        let theirs = [put(&mut g, q, "Serra Angel"), put(&mut g, q, "Ripjaw Raptor")];
        let bear = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Hunted by The Family");
        act(&mut g, Action::Cast(card));
        let mut target = only(vec![obj(theirs[1]), obj(theirs[0]), obj(bear)]);
        let mut asked = Vec::new();
        run(&mut g, |g: &Game| match (&g.decision, g.pending) {
            (Some(Decision::W4cP3Villainous), Pending::Decide(p)) => {
                let humans = theirs.iter().filter(|&&x| g.has_subtype(x, "Human"));
                asked.push((p, humans.count()));
                // The first and the last asked about become Humans.
                Action::Mode(u8::from(asked.len() == 2))
            }
            _ => target(g),
        });
        if n > 2 {
            assert_eq!(asked, [(1, 0), (3, 0), (3, 0)]);
            assert!(g.has_subtype(bear, "Human"), "seat 1 was asked first");
            assert_eq!(tokens(&g, 0, "Ripjaw Raptor").len(), 1);
            assert_eq!(power(&g, theirs[0]), (1, 1));
        } else {
            assert_eq!(asked, [(1, 0), (1, 1), (1, 1)]);
            assert_eq!(power(&g, theirs[1]), (1, 1), "the first target");
            assert_eq!(tokens(&g, 0, "Serra Angel").len(), 1);
            assert_eq!(power(&g, bear), (1, 1));
        }
    }
}

// ---- steps and phases ----

/// The steps of the turn being played, from here to its end.
fn steps(g: &mut Game) -> Vec<Step> {
    let turn = g.turn;
    let mut v = vec![g.step];
    advance_noting(g, &mut v, |g| g.turn != turn);
    v
}

fn advance_noting(g: &mut Game, v: &mut Vec<Step>, done: impl Fn(&Game) -> bool) {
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
        if !done(g) && v.last() != Some(&g.step) {
            v.push(g.step);
        }
    }
}

#[test]
fn fatespinner_skips_what_the_active_player_chose() {
    for n in SEATS {
        for (mode, gone) in [
            (0, vec![Step::Draw]),
            (1, vec![Step::Main1, Step::Main2]),
            (
                2,
                vec![Step::BeginCombat, Step::DeclareAttackers, Step::EndCombat],
            ),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Fatespinner");
            advance(&mut g, |g| {
                g.active == 1 && matches!(g.pending, Pending::Decide(_))
            });
            assert_eq!(g.pending, Pending::Decide(1), "that player chooses");
            act(&mut g, Action::Mode(mode));
            let seen = steps(&mut g);
            let all = [Step::Draw, Step::Main1, Step::BeginCombat, Step::Main2, Step::End];
            for s in all {
                assert_eq!(seen.contains(&s), !gone.contains(&s), "{mode}: {s:?} in {seen:?}");
            }
            // Your own turn isn't changed.
            if n == 2 {
                advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
                let mine = steps(&mut g);
                assert!(mine.contains(&Step::BeginCombat) && mine.contains(&Step::Main2));
            }
        }
    }
}

#[test]
fn mandate_of_peace_ends_the_combat_phase() {
    for n in SEATS {
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Mandate of Peace");
        assert!(
            !g.legal_actions().contains(&Action::Cast(card)),
            "only during combat"
        );
        let bear = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, 1, &[bear]);
        let before = life(&g);
        cast_with(&mut g, card, first);
        assert_eq!(g.step, Step::Main2);
        assert_eq!(life(&g), before);
        assert_eq!(g.obj(card).zone, Zone::Exile);
        let theirs = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::PassPriority);
        assert!(!g.legal_actions().contains(&Action::Cast(theirs)));
    }
}

/// Seat 0 attacks with a Grizzly Bears, seat 1 casts Lightning Bolt at seat 0, and seat 0 has priority.
fn attack_and_bolt(g: &mut Game) -> (ObjId, ObjId) {
    let bear = put(g, 0, "Grizzly Bears");
    declare(g, 1, &[bear]);
    act(g, Action::PassPriority);
    let theirs = hand(g, 1, "Lightning Bolt");
    cast_only(g, Action::Cast(theirs), Some(Target::Player(0)));
    while g.pending != Pending::Priority(0) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    (bear, theirs)
}

/// CR 725.2: every object on the stack is exiled, and what had triggered before never gets there.
#[test]
fn ending_the_combat_phase_exiles_the_stack_and_drops_waiting_triggers() {
    for n in SEATS {
        for (name, end) in [
            ("Mandate of Peace", true),
            ("Merciful Mandate", true),
            ("Merciful Mandate", false),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Mesmeric Orb");
            let card = hand(&mut g, 0, name);
            let (bear, theirs) = attack_and_bolt(&mut g);
            let (before, library) = (life(&g), g.players[0].library.len());
            cast_with(&mut g, card, if end { yes_or_first } else { no_or_first });
            assert_eq!(g.step == Step::Main2, end, "{name}");
            let bolted = if end { 0 } else { 3 };
            assert_eq!(before[0] - life(&g)[0], bolted, "{name}");
            let there = if end { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(g.obj(theirs).zone, there, "{name}");
            // The Orb's trigger for the creature Merciful Mandate untapped.
            let milled = library - g.players[0].library.len();
            assert_eq!(milled, usize::from(!end), "{name}");
            assert_eq!(g.obj(bear).tapped, name == "Mandate of Peace");
        }
    }
}

#[test]
fn merciful_mandate_untaps_and_may_end_the_combat_phase() {
    for n in SEATS {
        for end in [true, false] {
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let card = hand(&mut g, 0, "Merciful Mandate");
            declare(&mut g, 1, &[bear]);
            assert!(g.obj(bear).tapped);
            let answer = if end { yes_or_first } else { no_or_first };
            cast_with(&mut g, card, answer);
            assert!(!g.obj(bear).tapped);
            assert_eq!(g.step == Step::Main2, end);
            let want = if end { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(g.obj(card).zone, want);
        }
        // Outside combat nobody is asked.
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Merciful Mandate");
        cast_with(&mut g, card, |g: &Game| panic!("{:?}", g.decision));
        assert_eq!(g.step, Step::Main1);
        assert_eq!(g.obj(card).zone, Zone::Graveyard);
    }
}

#[test]
fn the_ninth_doctor_gives_another_upkeep_when_untapped() {
    for n in SEATS {
        for tapped in [true, false] {
            let mut g = multi(n);
            let doctor = put(&mut g, 0, "The Ninth Doctor");
            put(&mut g, 0, "Fatespinner"); // no question in your own upkeeps
            g.objects[doctor.0 as usize].tapped = tapped;
            let turn = g.turn + n as u32;
            advance(&mut g, |g| g.turn == turn && g.step == Step::Main1);
            assert_eq!(g.active, 0);
            assert_eq!(g.upkeeps_this_turn, (turn, if tapped { 2 } else { 1 }));
        }
    }
}

// ---- counters, more discards ----

#[test]
fn raphael_doubles_damage_of_your_creatures_with_counters() {
    for n in SEATS {
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Raphael, the Muscle");
        cast_with(&mut g, card, first);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 1);
        let (with, without) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
        g.objects[with.0 as usize].counters = 1;
        let got = lost(&mut g, 1, |g| fight(g, 1, &[with, without], &[], first));
        assert_eq!(got, 6 + 2);
        assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
    }
}

/// "With counters on them": of any kind, in combat and out of it.
#[test]
fn raphael_counts_every_kind_of_counter() {
    type Put = fn(&mut bolt_core::game::Object);
    let kinds: [(&str, Put); 10] = [
        ("+1/+1", |o| o.counters = 1),
        ("shield", |o| o.shield_counters = 1),
        ("its own kind", |o| o.kind_counters = 1),
        ("quest", |o| o.quest = 1),
        ("time", |o| o.time_counters = 1),
        ("slime", |o| o.slime = 1),
        ("lore", |o| o.lore = 1),
        ("corpse", |o| o.corpse_counter = true),
        ("stun", |o| o.stun = 1),
        ("keyword", |o| o.keyword_counters = Keywords::VIGILANCE),
    ];
    for n in SEATS {
        for (kind, put_one) in kinds {
            let mut g = multi(n);
            put(&mut g, 0, "Raphael, the Muscle");
            let bear = put(&mut g, 0, "Grizzly Bears");
            put_one(&mut g.objects[bear.0 as usize]);
            let each = g.power(bear);
            let got = lost(&mut g, 1, |g| fight(g, 1, &[bear], &[], first));
            assert_eq!(got, 2 * each, "{kind}, combat");
            let mut g = multi(n);
            put(&mut g, 0, "Raphael, the Muscle");
            let archer = put(&mut g, 0, "Goblin Sharpshooter");
            for want in [1, 2] {
                g.objects[archer.0 as usize].tapped = false;
                let got = lost(&mut g, 1, |g| activate(g, archer, pick(vec![Target::Player(1)])));
                assert_eq!(got, want, "{kind}, noncombat");
                put_one(&mut g.objects[archer.0 as usize]);
            }
        }
    }
}

#[test]
fn loamcrafter_faun_returns_up_to_as_many_as_discarded() {
    for n in SEATS {
        for k in 0..=2 {
            let mut g = multi(n);
            let lands = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Island")];
            let cards: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
            let spell = graveyard(&mut g, 0, "Lightning Bolt");
            let card = hand(&mut g, 0, "Loamcrafter Faun");
            let mut left = lands[..k].iter();
            let mut targets = 0;
            cast_with(&mut g, card, |g: &Game| {
                let l = g.legal_actions();
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    assert!(!object_targets(g).contains(&spell) && !object_targets(g).contains(&lands[0]));
                    targets += 1;
                    return l[0];
                }
                left.next().map_or(Action::No, |&c| Action::Discard(c))
            });
            assert_eq!(targets, k);
            let back = cards.iter().filter(|&&c| g.obj(c).zone == Zone::Hand).count();
            assert_eq!(back, k);
        }
    }
}

// ---- The Valeyard: additional votes and villainous choices ----

const VALEYARD: &str = "The Valeyard";

/// Casts `name` for seat 0. The decisions are answered in this order, by these seats; the first legal
/// answer to any after them.
fn cast_voting(g: &mut Game, name: &str, answers: &[(usize, Action)]) {
    let card = hand(g, 0, name);
    let mut left = answers.iter();
    cast_with(g, card, |g: &Game| {
        let Pending::Decide(q) = g.pending else {
            return first(g);
        };
        let Some(&(seat, a)) = left.next() else {
            return first(g);
        };
        assert_eq!(q, seat, "asked {:?}, not {a:?}", g.decision);
        assert!(g.legal_actions().contains(&a), "{a:?} to {:?}", g.decision);
        a
    });
    assert!(left.next().is_none(), "every answer was asked for");
}

/// `mine`, then the same answer `a` from each other seat.
fn then_others(n: usize, mine: &[(usize, Action)], a: Action) -> Vec<(usize, Action)> {
    let others = (1..n).map(|q| (q, a));
    mine.iter().cloned().chain(others).collect()
}

fn extra_turns(g: &Game, p: usize) -> usize {
    g.extra_turns.iter().filter(|&&q| q == p).count()
}

fn owned_by(g: &Game, controller: usize, owner: usize) -> usize {
    g.permanents(controller)
        .filter(|&x| g.obj(x).owner == owner)
        .count()
}

#[test]
fn the_valeyard_votes_again_for_expropriate() {
    use Action::{No, Yes};
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        // Time, and time again; the others money.
        let votes = then_others(n, &[(0, Yes), (0, Yes), (0, Yes)], No);
        cast_voting(&mut g, "Expropriate", &votes);
        assert_eq!(extra_turns(&g, 0), 2);
        for q in 1..n {
            assert_eq!(owned_by(&g, 0, q), 1);
        }
        // "You may": declined.
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        cast_voting(&mut g, "Expropriate", &then_others(n, &[(0, Yes), (0, No)], Yes));
        assert_eq!(extra_turns(&g, 0), n);
        // Someone else's: only they vote again, the last voter too.
        let mut g = multi(n);
        let q = n - 1;
        put(&mut g, q, VALEYARD);
        let mut votes = then_others(n, &[(0, Yes)], No);
        votes.extend([(q, Yes), (q, No)]);
        cast_voting(&mut g, "Expropriate", &votes);
        assert_eq!(extra_turns(&g, 0), 1);
        assert_eq!(owned_by(&g, 0, q), 2);
    }
}

#[test]
fn the_valeyard_votes_again_for_selvalas_stampede() {
    use Action::{No, Yes};
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        on_top(&mut g, 0, &["Grizzly Bears"; 7]);
        // Wild, then free; the others wild.
        let votes = then_others(n, &[(0, Yes), (0, Yes), (0, No)], Yes);
        cast_voting(&mut g, "Selvala's Stampede", &votes);
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), n);
    }
}

#[test]
fn an_additional_vote_decides_a_will_of_the_council() {
    use Action::{Mode, No, Yes};
    // The Valeyard's, or Tivit's, which counts in every vote.
    for (n, who) in SEATS
        .into_iter()
        .flat_map(|n| [(n, VALEYARD), (n, "Tivit, Seller of Secrets")])
    {
        // Half the votes are for time without the additional one: knowledge wins a tie.
        let rest: Vec<(usize, Action)> = (1..n).map(|q| (q, Mode(u8::from(q >= n / 2)))).collect();
        for again in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, who);
            let mut votes = vec![(0, Mode(0))];
            if again {
                votes.extend([(0, Yes), (0, Mode(0))]);
            } else {
                votes.push((0, No));
            }
            votes.extend(rest.iter().cloned());
            cast_voting(&mut g, "Plea for Power", &votes);
            assert_eq!(extra_turns(&g, 0), usize::from(again), "{who} at {n}");
        }
    }
}

#[test]
fn the_valeyard_votes_again_in_secret() {
    use Action::{ChoosePlayer, Mode, Pick, Yes};
    for n in SEATS {
        // Truth twice, and consequences from the others.
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        let (cards, total) = (hand_len(&g, 0), life(&g).iter().sum::<i32>());
        let votes = then_others(n, &[(0, Mode(0)), (0, Yes), (0, Mode(0))], Mode(1));
        cast_voting(&mut g, "Truth or Consequences", &votes);
        assert_eq!(hand_len(&g, 0), cards + 2);
        assert_eq!(total - life(&g).iter().sum::<i32>(), 3 * (n as i32 - 1));
        // Seat 1 votes for itself twice.
        let mut g = multi(n);
        put(&mut g, 1, VALEYARD);
        let cards = hand_len(&g, 1);
        let mut votes = vec![
            (0, ChoosePlayer(0)),
            (1, ChoosePlayer(1)),
            (1, Yes),
            (1, ChoosePlayer(1)),
        ];
        votes.extend((2..n).map(|q| (q, ChoosePlayer(0))));
        cast_voting(&mut g, "C\u{ed}rdan the Shipwright", &votes);
        assert_eq!(hand_len(&g, 1), cards + 2);
        // Two fellowship votes: a creature for each.
        let mut g = multi(n);
        put(&mut g, 1, VALEYARD);
        let bears = [0; 2].map(|_| put(&mut g, 1, "Grizzly Bears"));
        let mut votes = vec![(0, Mode(1)), (1, Mode(0)), (1, Yes), (1, Mode(0))];
        votes.extend((2..n).map(|q| (q, Mode(1))));
        votes.extend(bears.map(|b| (1, Pick(b))));
        cast_voting(&mut g, "Elrond of the White Council", &votes);
        assert!(bears.iter().all(|&b| g.obj(b).controller == 0));
    }
}

#[test]
fn the_valeyard_votes_again_for_mob_verdict() {
    use Action::{ChoosePlayer, Yes};
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        let (cards, before) = (hand_len(&g, 0), life(&g));
        let mine = [(0, ChoosePlayer(1)), (0, Yes), (0, ChoosePlayer(1))];
        cast_voting(&mut g, "Mob Verdict", &then_others(n, &mine, ChoosePlayer(0)));
        assert_eq!(life(&g)[1], before[1] - 4);
        assert_eq!(life(&g)[0], before[0]);
        assert_eq!(hand_len(&g, 0), cards + n - 1);
    }
}

#[test]
fn the_valeyard_votes_again_for_travel_through_caradhras() {
    use Action::{No, Yes};
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        for _ in 0..3 {
            graveyard(&mut g, 0, "Shock");
        }
        let votes = then_others(n, &[(0, No), (0, Yes), (0, No)], Yes);
        cast_voting(&mut g, "Travel Through Caradhras", &votes);
        let hand = &g.players[0].hand;
        assert_eq!(hand.iter().filter(|&&c| g.def_of(c).name == "Shock").count(), 2);
    }
}

#[test]
fn additional_votes_add_up_in_tivits_vote() {
    use Action::{No, Yes};
    for n in SEATS {
        // Tivit and The Valeyard: three votes for evidence.
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        let votes = then_others(n, &[(0, Yes), (0, Yes), (0, Yes), (0, Yes), (0, Yes)], No);
        cast_voting(&mut g, "Tivit, Seller of Secrets", &votes);
        assert_eq!(tokens(&g, 0, "Clue").len(), 3);
        assert_eq!(tokens(&g, 0, "Treasure").len(), n - 1);
        // An opponent's Valeyard, and Tivit's own additional vote declined.
        let mut g = multi(n);
        put(&mut g, 1, VALEYARD);
        let mut votes = vec![(0, Yes), (0, No), (1, No), (1, Yes), (1, No)];
        votes.extend((2..n).map(|q| (q, No)));
        cast_voting(&mut g, "Tivit, Seller of Secrets", &votes);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1);
        assert_eq!(tokens(&g, 0, "Treasure").len(), n);
    }
}

#[test]
fn the_valeyards_opponents_face_sycorax_commanders_choice_twice() {
    use Action::{No, Yes};
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, VALEYARD);
        for q in 1..n {
            for _ in 0..3 {
                hand(&mut g, q, "Shock");
            }
        }
        let (before, cards) = (life(&g), hand_len(&g, 1));
        // Discard and draw one fewer, then damage for the cards there are now.
        let choices: Vec<(usize, Action)> = (1..n).flat_map(|q| [(q, Yes), (q, No)]).collect();
        cast_voting(&mut g, "Sycorax Commander", &choices);
        assert_eq!(hand_len(&g, 1), cards - 1);
        for q in 1..n {
            assert_eq!(before[q] - life(&g)[q], hand_len(&g, q) as i32);
        }
    }
}

#[test]
fn the_valeyards_opponents_face_every_villainous_choice_twice() {
    for n in SEATS {
        // Yours: each opponent twice.
        let mut g = multi(n);
        put(&mut g, 0, "The Dalek Emperor");
        put(&mut g, 0, VALEYARD);
        for q in 1..n {
            for _ in 0..3 {
                put(&mut g, q, "Grizzly Bears");
            }
        }
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        run(&mut g, villain(|q| u8::from(q != 1)));
        assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
        assert_eq!(tokens(&g, 0, "Dalek").len(), 2 * (n - 2));
        // Seat 1's: its opponents (not itself) face your choice twice.
        let mut g = multi(n);
        put(&mut g, 0, "The Dalek Emperor");
        put(&mut g, 1, VALEYARD);
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        run(&mut g, villain(|_| 1));
        assert_eq!(tokens(&g, 0, "Dalek").len(), 1 + 2 * (n - 2));
    }
}

// ---- a player leaves during a vote ----

/// Whether a vote is being asked (`Some(false)`), or whether to vote an additional time.
fn asked_to_vote(g: &Game) -> Option<bool> {
    match g.decision.as_ref()? {
        Decision::ExpropriateVote { .. } | Decision::WildOrFreeVote { .. } => Some(false),
        Decision::LpPbAsk { why, .. } => match why {
            LpPbWhy::GrPdEvidence | LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer => Some(false),
            LpPbWhy::GrPdVoteAgain => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Seat 0's card with a vote, everyone's vote, and how many of those votes the result counts.
type Vote = (&'static str, Action, fn(&Game) -> usize);

const VOTES: [Vote; 5] = [
    ("Expropriate", Action::Yes, |g| extra_turns(g, 0)),
    ("Selvala's Stampede", Action::Yes, |g| {
        named(g, 0, "Grizzly Bears").len()
    }),
    ("Tivit, Seller of Secrets", Action::No, |g| {
        tokens(g, 0, "Treasure").len()
    }),
    ("Travel Through Caradhras", Action::No, |g| {
        let shock = |c: &&ObjId| g.def_of(**c).name == "Shock";
        g.players[0].hand.iter().filter(shock).count()
    }),
    ("C\u{ed}rdan the Shipwright", Action::ChoosePlayer(0), |g| {
        hand_len(g, 0)
    }),
];

/// Seat 0 casts `vote`'s card. The first time `at` is asked (`true`: whether to vote again), `leaver`
/// concedes. Who was asked, once for each question.
fn leaves(g: &mut Game, vote: &Vote, at: (usize, bool), leaver: usize) -> Vec<(usize, bool)> {
    on_top(g, 0, &["Grizzly Bears"; 7]);
    for _ in 0..7 {
        graveyard(g, 0, "Shock");
    }
    while let Some(&c) = g.players[0].hand.first() {
        g.players[0].hand.remove(0);
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[0].library.insert(0, c);
    }
    let card = hand(g, 0, vote.0);
    act(g, Action::Cast(card));
    let (mut asked, mut left) = (Vec::new(), false);
    let mut guard = 0;
    while !g.is_over()
        && (!g.items.is_empty()
            || !g.triggered.is_empty()
            || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)))
    {
        guard += 1;
        assert!(
            guard < 500,
            "{}: stuck at {:?} {:?}",
            vote.0,
            g.pending,
            g.decision
        );
        let a = match (g.pending, asked_to_vote(g)) {
            (Pending::Decide(q), Some(again)) => {
                if (q, again) == at && !left {
                    left = true;
                    g.concede(leaver);
                    if leaver == q {
                        asked.push(at);
                    }
                    continue;
                }
                asked.push((q, again));
                if again {
                    Action::No
                } else {
                    vote.1
                }
            }
            (Pending::Priority(_), _) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert!(left, "{}: {at:?} was never asked", vote.0);
    asked
}

/// The questions in a four-player vote for seat 0, without the seats in `gone`. Tivit's controller may
/// vote again.
fn questions(vote: &Vote, gone: &[usize]) -> Vec<(usize, bool)> {
    let mut v: Vec<(usize, bool)> = (0..4).filter(|q| !gone.contains(q)).map(|q| (q, false)).collect();
    if vote.0.starts_with("Tivit") {
        v.insert(1, (0, true));
    }
    v
}

#[test]
fn a_voter_who_concedes_casts_no_vote_and_the_others_still_do() {
    for vote in &VOTES {
        for q in 1..4 {
            let mut g = multi(4);
            let asked = leaves(&mut g, vote, (q, false), q);
            assert_eq!(asked, questions(vote, &[]), "{}: seat {q} left", vote.0);
            assert_eq!((vote.2)(&g), 3, "{}: seat {q} left", vote.0);
        }
        // Two players: the game is over.
        let mut g = multi(2);
        leaves(&mut g, vote, (1, false), 1);
        assert!(g.is_over());
    }
}

#[test]
fn a_voter_who_concedes_instead_of_voting_again_keeps_the_vote_they_cast() {
    for vote in &VOTES {
        for q in 1..4 {
            let mut g = multi(4);
            put(&mut g, q, VALEYARD);
            let asked = leaves(&mut g, vote, (q, true), q);
            let mut want = questions(vote, &[]);
            let i = want.iter().position(|&e| e == (q, false)).unwrap();
            want.insert(i + 1, (q, true));
            assert_eq!(asked, want, "{}: seat {q} left", vote.0);
            assert_eq!((vote.2)(&g), 4, "{}: seat {q} left", vote.0);
        }
        let mut g = multi(2);
        put(&mut g, 1, VALEYARD);
        leaves(&mut g, vote, (1, true), 1);
        assert!(g.is_over());
    }
}

#[test]
fn a_player_who_left_before_their_turn_to_vote_is_passed_over() {
    for vote in &VOTES {
        for gone in [2, 3] {
            let mut g = multi(4);
            let asked = leaves(&mut g, vote, (1, false), gone);
            assert_eq!(asked, questions(vote, &[gone]), "{}: seat {gone} left", vote.0);
            assert_eq!((vote.2)(&g), 3, "{}: seat {gone} left", vote.0);
        }
    }
}

/// CR 800.4a: the spell or ability leaves with its controller.
#[test]
fn a_vote_ends_when_its_caster_leaves() {
    for vote in &VOTES {
        for (at, again) in [(0, false), (1, false), (1, true)] {
            let mut g = multi(4);
            if again {
                put(&mut g, 1, VALEYARD);
            }
            let asked = leaves(&mut g, vote, (at, again), 0);
            assert!(asked.iter().all(|e| e.0 <= at), "{}: {asked:?}", vote.0);
            assert_eq!(extra_turns(&g, 0), 0);
            let next = g.pending.player().expect("the game goes on");
            assert!(next != 0 && !g.is_over(), "{}", vote.0);
            assert!(g.resolving.is_none(), "{}", vote.0);
        }
    }
}

// ---- Panoptic Projektor ----

/// Seat `p` (with priority) casts `name` face down for the mana it costs then; the mana it paid.
fn cast_face_down(g: &mut Game, p: usize, name: &str) -> (ObjId, usize) {
    let untapped = |g: &Game| g.permanents(p).filter(|&x| !g.obj(x).tapped).count();
    let c = hand(g, p, name);
    let before = untapped(g);
    act(g, Action::CastAlternative(c));
    let paid = before - untapped(g);
    settle(g);
    assert!(g.obj(c).face_down && alive(g, c), "{name}");
    (c, paid)
}

#[test]
fn panoptic_projektor_makes_the_next_face_down_spell_cheaper() {
    for n in SEATS {
        let mut g = multi(n);
        let projektor = put(&mut g, 0, "Panoptic Projektor");
        act(&mut g, Action::Activate(projektor, 0));
        settle(&mut g);
        // Neither a face-up creature spell nor another face-down one after it.
        let lands = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        let before = lands(&g);
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert_eq!(lands(&g), before + 2);
        assert_eq!(cast_face_down(&mut g, 0, "Hidden Dragonslayer").1, 0);
        assert_eq!(cast_face_down(&mut g, 0, "Hidden Dragonslayer").1, 3);
    }
}

#[test]
fn panoptic_projektors_discount_is_for_this_turn_only() {
    for n in SEATS {
        let mut g = multi(n);
        let projektor = put(&mut g, 0, "Panoptic Projektor");
        act(&mut g, Action::Activate(projektor, 0));
        settle(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(cast_face_down(&mut g, 0, "Hidden Dragonslayer").1, 3);
    }
}

#[test]
fn panoptic_projektor_doubles_what_turning_up_triggers() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "Panoptic Projektor");
        put(&mut g, 0, "Secret Plans");
        let big = [0; 2].map(|_| put(&mut g, n - 1, "Fire Elemental"));
        let (c, _) = cast_face_down(&mut g, 0, "Hidden Dragonslayer");
        let before = hand_len(&g, 0);
        act(&mut g, Action::Activate(c, 0));
        assert!(!g.obj(c).face_down);
        // Its own ability twice (a target each) and Secret Plans twice.
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let t = big.iter().map(|&b| Action::Target(obj(b)));
            t.rev()
                .find(|a| l.contains(a) && alive_target(g, a))
                .unwrap_or(l[0])
        });
        assert_eq!(hand_len(&g, 0), before + 2);
        assert!(big.iter().all(|&b| !alive(&g, b)));
        assert_eq!(power(&g, c), (3, 2), "one megamorph counter");
    }
}

/// Whether nothing on the stack targets it yet.
fn alive_target(g: &Game, a: &Action) -> bool {
    let Action::Target(Target::Object(x)) = *a else {
        return true;
    };
    let chosen = bolt_core::Chosen::Object(x, g.obj(x).zcc);
    !g.items.iter().any(|i| i.targets.contains(&chosen))
}

#[test]
fn panoptic_projektor_is_for_your_permanents_alone() {
    for n in SEATS {
        // An opponent's Projektor does nothing for your triggers.
        let mut g = multi(n);
        put(&mut g, 1, "Panoptic Projektor");
        put(&mut g, 0, "Secret Plans");
        let (c, _) = cast_face_down(&mut g, 0, "Hidden Dragonslayer");
        let before = hand_len(&g, 0);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), before + 1);
        // Two of them: two additional times. A spell's draw isn't doubled.
        let mut g = multi(n);
        put(&mut g, 0, "Panoptic Projektor");
        put(&mut g, 0, "Panoptic Projektor");
        put(&mut g, 0, "Secret Plans");
        let (c, _) = cast_face_down(&mut g, 0, "Hidden Dragonslayer");
        let before = hand_len(&g, 0);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), before + 3);
    }
}
