//! Push 3 core, lane Y: "whenever another artifact you control enters" (bolt-core's game/w3c_y.rs) and
//! its cards (src/scripts/w3_c_y.rs). Helpers from lane S18's tests/w3_s18.rs.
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
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, StackItem,
    StackKind, Step, Target, Trigger, When, Who, Zone,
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
    game_from(n, k, set("CMD").unwrap().defs.clone())
}

/// `game_n` with `edit` applied to the card definitions.
fn game_edited(n: usize, edit: impl Fn(&mut Vec<CardDef>)) -> Game {
    let mut defs: Vec<CardDef> = (*set("CMD").unwrap().defs).clone();
    edit(&mut defs);
    game_from(n, 5, Arc::new(defs))
}

fn game_from(n: usize, k: usize, defs: Arc<Vec<CardDef>>) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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

#[test]
fn every_lane_c_y_card_is_supported() {
    // Parked, one line per card:
    // Mechan Assembler: [needs:token=2/2 colorless Robot artifact creature] robot_2_2_artifact isn't in this lane's base; its trigger is ready (see mechan_assemblers_trigger_makes_one_token_a_turn)
    for &name in bolt_cards::scripts::W3_C_Y_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// How many triggers of `source` are waiting or on the stack.
fn waiting(g: &Game, source: ObjId) -> usize {
    let of_it = |i: &&StackItem| i.source == source && matches!(i.kind, StackKind::Trigger(_));
    g.items.iter().chain(&g.triggered).filter(of_it).count()
}

/// Casts `card` from player 0's hand, answering with `f` up to its resolution, and stops once it has
/// left the stack with its triggers waiting.
fn cast_and_stop(g: &mut Game, card: ObjId, kicked: bool, f: impl FnMut(&Game) -> Action) {
    let cast = if kicked {
        Action::CastKicked(card)
    } else {
        Action::Cast(card)
    };
    act_and_stop(g, card, cast, f);
}

/// `cast_and_stop`, casting `card` with `cast`.
fn act_and_stop(g: &mut Game, card: ObjId, cast: Action, mut f: impl FnMut(&Game) -> Action) {
    act(g, cast);
    while !matches!(g.obj(card).zone, Zone::Battlefield | Zone::Graveyard) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Player 0 casts Big Score (discarding a card): two Treasure tokens at once.
fn two_treasures(g: &mut Game) {
    let bears = hand(g, 0, "Grizzly Bears");
    let score = hand(g, 0, "Big Score");
    act_and_stop(g, score, Action::CastWith(score, bears), first);
    assert_eq!(tokens(g, 0, "Treasure").len(), 2);
}

fn cast_new(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    cast_and_stop(g, c, false, first);
    c
}

/// `game_n` with Rook Turret's ability edited to gain 1 life, once each turn.
fn limited(n: usize) -> Game {
    let effects = vec![Effect::GainLife { who: Who::You, n: 1 }];
    game_edited(n, move |defs| {
        let d = &mut defs[cid("Rook Turret")];
        d.triggers = vec![once_each_turn(effects.clone())];
    })
}

fn once_each_turn(effects: Vec<Effect>) -> Trigger {
    Trigger {
        when: When::W3cYAnotherArtifactYouControlEnters { once_each_turn: true },
        ability: Ability::new(vec![], effects),
    }
}

#[test]
fn rook_turret_may_loot_for_another_artifact_of_yours() {
    let mut g = game2();
    let rook = hand(&mut g, 0, "Rook Turret");
    cast_with(&mut g, rook, |g| panic!("asked {:?}: not for itself", g.decision));
    assert!(g.keywords(rook).has(Keywords::FLYING));
    let mut h = g.clone();
    let ring = hand(&mut g, 0, "Sol Ring");
    let n = hand_len(&g, 0);
    let grave = g.players[0].graveyard.len();
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(hand_len(&g, 0), n - 1, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), grave + 1);
    // Declined: neither.
    let ring = hand(&mut h, 0, "Sol Ring");
    cast_with(&mut h, ring, no_or_first);
    assert_eq!(hand_len(&h, 0), n - 1);
    assert_eq!(h.players[0].graveyard.len(), grave);
    // A creature that isn't an artifact.
    cast_new(&mut h, "Grizzly Bears");
    assert_eq!(waiting(&h, rook), 0);
}

#[test]
fn rook_turret_loots_though_the_artifact_has_left() {
    let mut g = game2();
    let rook = put(&mut g, 0, "Rook Turret");
    let ring = cast_new(&mut g, "Sol Ring");
    assert_eq!(waiting(&g, rook), 1);
    let kill = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(kill));
    act(&mut g, Action::Target(Target::Object(ring)));
    let n = g.players[0].library.len();
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), n - 1, "drew");
}

#[test]
fn rook_turrets_see_artifacts_entering_with_them_at_four_seats() {
    // Open the Vaults, the Turret first, between or last among its owner's cards.
    for at in 0..3 {
        let mut g = game_n(4);
        let mut mine = Vec::new();
        for i in 0..3 {
            let name = if i == at { "Rook Turret" } else { "Sol Ring" };
            mine.push(graveyard(&mut g, 0, name));
        }
        // Seat 1's, not seat 2's: Open the Vaults returns only seats 0 and 1's cards (game/lp_t.rs).
        graveyard(&mut g, 1, "Sol Ring");
        let theirs = graveyard(&mut g, 1, "Rook Turret");
        let bystander = put(&mut g, 2, "Rook Turret");
        cast_new(&mut g, "Open the Vaults");
        assert!(mine.iter().all(|&c| g.obj(c).zone == Zone::Battlefield));
        assert_eq!(waiting(&g, mine[at]), 2, "its owner's other two, at {at}");
        assert_eq!(waiting(&g, theirs), 1, "seat 1's Ring");
        assert_eq!(waiting(&g, bystander), 0, "nothing of seat 2's entered");
        let ring = hand(&mut g, 2, "Sol Ring");
        g.move_card(ring, Zone::Battlefield);
        assert_eq!(waiting(&g, bystander), 1, "seat 2's own");
        assert_eq!((waiting(&g, mine[at]), waiting(&g, theirs)), (2, 1), "not theirs");
    }
}

#[test]
fn rook_turret_copies_made_together_see_each_other() {
    for (kicked, doubled) in [(true, false), (false, true)] {
        let mut g = game_n(2);
        let rook = put(&mut g, 0, "Rook Turret");
        if doubled {
            put(&mut g, 0, "Anointed Procession");
        }
        let made = if kicked { 5 } else { 2 };
        let rite = hand(&mut g, 0, "Rite of Replication");
        cast_and_stop(&mut g, rite, kicked, pick(vec![Target::Object(rook)]));
        let copies = tokens(&g, 0, "Rook Turret");
        assert_eq!(copies.len(), made);
        assert_eq!(waiting(&g, rook), made);
        for c in copies {
            assert_eq!(waiting(&g, c), made - 1, "every copy but itself");
        }
    }
}

#[test]
fn oreplate_pangolin_may_pay_for_each_artifact() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Oreplate Pangolin");
    cast_with(&mut g, p, |g| panic!("asked {:?}: not for itself", g.decision));
    // Two Treasure tokens at once: two questions. Pay for the first only.
    two_treasures(&mut g);
    assert_eq!(waiting(&g, p), 2);
    let mut asked = 0;
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            asked += 1;
            if asked == 1 {
                return Action::Yes;
            }
        }
        no_or_first(g)
    });
    assert_eq!((asked, counters(&g, p)), (2, 1));
    // An opponent's artifact isn't yours.
    let theirs = hand(&mut g, 1, "Sol Ring");
    g.move_card(theirs, Zone::Battlefield);
    assert_eq!(waiting(&g, p), 0);
}

#[test]
fn a_countered_trigger_still_was_its_one_this_turn() {
    let mut g = limited(2);
    let rook = put(&mut g, 0, "Rook Turret");
    cast_new(&mut g, "Sol Ring");
    assert_eq!(waiting(&g, rook), 1);
    let stifle = hand(&mut g, 0, "Stifle");
    cast_with(&mut g, stifle, first);
    assert_eq!((waiting(&g, rook), life(&g)[0]), (0, 40), "countered");
    cast_new(&mut g, "Mind Stone");
    assert_eq!(waiting(&g, rook), 0, "a second artifact this turn");
    // The next turn, the opponent's, and yours after it: one each.
    turn_of(&mut g, 4, 1);
    let stone = hand(&mut g, 0, "Mind Stone");
    g.move_card(stone, Zone::Battlefield);
    assert_eq!(waiting(&g, rook), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g)[0], 41);
    for name in ["Sol Ring", "Mind Stone"] {
        cast_new(&mut g, name);
        settle(&mut g);
    }
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn the_limit_is_per_object_and_counts_only_real_triggers() {
    // Two Treasures at once: one trigger each for two Turrets.
    let mut g = limited(2);
    let a = put(&mut g, 0, "Rook Turret");
    let b = put(&mut g, 0, "Rook Turret");
    two_treasures(&mut g);
    assert_eq!((waiting(&g, a), waiting(&g, b)), (1, 1));
    // Doorkeeper Thrull stops the trigger, so it hasn't triggered this turn.
    let mut g = limited(2);
    let rook = put(&mut g, 0, "Rook Turret");
    let thrull = put(&mut g, 1, "Doorkeeper Thrull");
    cast_new(&mut g, "Sol Ring");
    assert_eq!(waiting(&g, rook), 0);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(thrull)]));
    assert_eq!(g.obj(thrull).zone, Zone::Graveyard);
    cast_new(&mut g, "Mind Stone");
    assert_eq!(waiting(&g, rook), 1);
}

#[test]
fn torpor_orb_stops_only_creatures_entering_with_it() {
    // The Ring entering makes the Turret trigger; the Orb stops only what the creature causes.
    let mut g = game2();
    put(&mut g, 1, "Torpor Orb");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Ornithopter");
    let rook = graveyard(&mut g, 0, "Rook Turret");
    cast_new(&mut g, "Open the Vaults");
    assert_eq!(waiting(&g, rook), 1);
}

/// Mechan Assembler's ability on its own card, making the pool's Thopter artifact creature token
/// (its Robot isn't in this lane's base): the token is another artifact entering, and doesn't
/// trigger it again.
#[test]
fn mechan_assemblers_trigger_makes_one_token_a_turn() {
    let mut g = game_edited(2, |defs| {
        let thopter = defs
            .iter()
            .position(|d| d.token && d.name == "Thopter" && d.types.artifact && d.types.creature)
            .expect("a Thopter token");
        let make = Effect::CreateToken {
            who: Who::You,
            def: thopter,
            n: 1,
        };
        defs[cid("Mechan Assembler")].triggers = vec![once_each_turn(vec![make])];
    });
    let c = hand(&mut g, 0, "Mechan Assembler");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 0, "not for itself");
    for name in ["Sol Ring", "Mind Stone"] {
        let a = hand(&mut g, 0, name);
        cast_with(&mut g, a, first);
        assert_eq!(tokens(&g, 0, "Thopter").len(), 1, "{name}");
    }
    turn_of(&mut g, 5, 0);
    let a = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, a, first);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 2, "a new turn");
}
