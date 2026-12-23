//! Push 4 core, lane bugs52: what a copy's own trigger makes happen later is the copied card's still once
//! the copy has left; and Grip of Chaos finds the entry of the stack it triggered on, wherever it is now
//! (bolt-core/src/game/w4c_bugs52.rs).
//! Helpers copied from w4_c_bugs43.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, EmblemKind, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::game::{Chosen, StackItem, StackKind};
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
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- this lane's tests ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn which(g: &Game) -> Option<usize> {
    match &g.decision {
        Some(Decision::W3cPStackAbility { options, .. }) => Some(options.len()),
        _ => None,
    }
}

/// Answers with `f` (passing priority) until `done`.
fn run_until(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0 casts `clone` as a copy of `of`, and gets priority with it on the battlefield: its own
/// triggers are on the stack.
fn copying(g: &mut Game, clone: &str, of: ObjId, want: Vec<Action>) -> ObjId {
    supported(clone);
    let copy = hand(g, 0, clone);
    let mut w = vec![Action::Pick(of)];
    w.extend(want);
    let mut f = prefer(w);
    act(g, Action::Cast(copy));
    let mut guard = 0;
    while zone(g, copy) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert_eq!(g.def_of(copy).name, g.def_of(of).name);
    copy
}

// ---- fault 1: a trigger made by a copy's own trigger ----

/// CR 113.7a and 603.12: "When you do, destroy target nonland permanent" is the ability's, not the card's
/// that Spark Double is again by then.
#[test]
fn a_copied_skyfisher_spiders_when_you_do_still_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Skyfisher Spider");
        let spider = put(&mut g, 0, "Skyfisher Spider");
        let food = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let copy = copying(&mut g, "Spark Double", spider, vec![]);
        assert_eq!(g.items.len(), 1, "its enters trigger");
        murder(&mut g, copy, vec![Action::Pick(food), aim(theirs)]);
        assert_eq!(g.def_of(copy).name, "Spark Double");
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(zone(&g, food), Zone::Graveyard);
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

/// The copy stays: as before.
#[test]
fn a_copied_skyfisher_spider_that_stays_is_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let spider = put(&mut g, 0, "Skyfisher Spider");
        let food = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let copy = copying(&mut g, "Spark Double", spider, vec![]);
        run(&mut g, prefer(vec![Action::Pick(food), aim(theirs)]));
        assert_eq!(zone(&g, copy), Zone::Battlefield);
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

/// "Whenever a creature dies this turn": a delayed trigger. The Lions die of the first -1/-1, the Bears of
/// what that triggers.
#[test]
fn a_copied_massacre_girls_delayed_trigger_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Massacre Girl");
        let girl = put(&mut g, 0, "Massacre Girl");
        let lions = put(&mut g, q, "Savannah Lions");
        let bears = put(&mut g, q, "Grizzly Bears");
        let copy = copying(&mut g, "Spark Double", girl, vec![]);
        assert_eq!(g.items.len(), 1);
        murder(&mut g, copy, vec![]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(zone(&g, lions), Zone::Graveyard);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(g.toughness(girl), 1, "4, less one for each of three");
    }
}

/// A trigger given to another creature: the copy that gave it is gone before it happens.
#[test]
fn a_copied_perigee_beckoners_gift_works_without_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        supported("Perigee Beckoner");
        let q = far(&g);
        // Its original is an opponent's, so the only one of seat 0's to target is the Bears.
        let beckoner = put(&mut g, q, "Perigee Beckoner");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let copy = copying(&mut g, "Clever Impersonator", beckoner, vec![aim(bears)]);
        settle(&mut g);
        assert_eq!(g.power(bears), 4);
        murder(&mut g, copy, vec![]);
        assert_eq!(g.def_of(copy).name, "Clever Impersonator");
        let before = g.obj(bears).zcc;
        murder(&mut g, bears, vec![]);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(g.obj(bears).zcc, before + 2, "it died and came back");
        assert!(g.obj(bears).tapped);
    }
}

/// "You may discard a card. When you do, this creature deals 2 damage to any target."
#[test]
fn a_copied_tether_technicians_when_you_do_still_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Tether Technician");
        let technician = put(&mut g, 0, "Tether Technician");
        let copy = copying(&mut g, "Spark Double", technician, vec![]);
        assert_eq!(g.items.len(), 1);
        let card = hand(&mut g, 0, "Plains");
        murder(&mut g, copy, vec![Action::Discard(card), seat(q)]);
        assert_eq!(zone(&g, card), Zone::Graveyard);
        assert_eq!(life(&g)[q], 38);
    }
}

/// "You may pay {E}{E}{E}. When you do, put two +1/+1 counters ... on target attacking creature": the
/// reflexive trigger is named inside another effect.
#[test]
fn a_copied_guide_of_souls_when_you_do_still_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Guide of Souls");
        let guide = put(&mut g, q, "Guide of Souls");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let copy = copying(&mut g, "Clever Impersonator", guide, vec![]);
        settle(&mut g);
        g.players[0].energy = 3;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let a = if g.multi_combat {
            Action::AttackPlayer(bears, q)
        } else {
            Action::Attack(bears)
        };
        act(&mut g, a);
        act(&mut g, Action::FinishAttacks);
        assert_eq!(g.items.len(), 1, "whenever you attack");
        murder(&mut g, copy, vec![Action::Yes, aim(bears)]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(g.players[0].energy, 0);
        assert_eq!(g.obj(bears).counters, 2);
        assert!(g.keywords(bears).has(Keywords::FLYING));
    }
}

/// Rad counters stay when what gave them has gone: "At the beginning of your precombat main phase, if you
/// have one or more rad counters, mill that many cards."
#[test]
fn a_copied_mirelurk_queens_rad_counters_still_mill() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Mirelurk Queen");
        let queen = put(&mut g, 0, "Mirelurk Queen");
        let copy = copying(&mut g, "Spark Double", queen, vec![seat(q)]);
        settle(&mut g);
        murder(&mut g, copy, vec![]);
        assert_eq!(grave_len(&g, q), 0);
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(grave_len(&g, q), 2);
    }
}

/// "At the beginning of that player's next end step, you draw a card if they didn't attack you that turn."
#[test]
fn a_copied_faramirs_end_step_trigger_still_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Faramir, Prince of Ithilien");
        let faramir = put(&mut g, q, "Faramir, Prince of Ithilien");
        let copy = copying(&mut g, "Clever Impersonator", faramir, vec![]);
        settle(&mut g);
        end_step(&mut g);
        assert_eq!(g.items.len(), 1, "choose an opponent");
        let choose = Action::ChoosePlayer(q);
        murder(&mut g, copy, vec![choose]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        advance(&mut g, |g| g.active == q && g.step == Step::End);
        let before = hand_len(&g, 0);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), before + 1);
    }
}

/// "When this dies, you may exile it. When you do, for each opponent, exile up to one target creature": both
/// triggers are the Balrog's, whatever Irma is by then.
#[test]
fn irma_dying_as_the_balrog_exiles_for_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Irma, Part-Time Mutant");
        supported("The Balrog of Moria");
        let irma = put(&mut g, 0, "Irma, Part-Time Mutant");
        let balrog = put(&mut g, 0, "The Balrog of Moria");
        let theirs = put(&mut g, q, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        run(&mut g, prefer(vec![aim(balrog)]));
        assert_eq!(g.power(irma), g.power(balrog) + 1, "a copy, with a counter");
        murder(&mut g, irma, vec![Action::Yes, aim(theirs)]);
        assert_eq!(zone(&g, irma), Zone::Exile);
        assert_eq!(zone(&g, theirs), Zone::Exile);
        assert_eq!(zone(&g, balrog), Zone::Battlefield);
    }
}

/// "When this creature dies, each opponent gets a number of rad counters equal to its power": the rad trigger
/// is named inside another effect, by a number that's another trigger of Irma's own.
#[test]
fn irma_dying_as_feral_ghoul_gives_rad_counters_that_mill() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        supported("Feral Ghoul");
        let irma = put(&mut g, 0, "Irma, Part-Time Mutant");
        let ghoul = put(&mut g, 0, "Feral Ghoul");
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        run(&mut g, prefer(vec![aim(ghoul)]));
        let power = g.power(irma);
        assert_eq!(power, g.power(ghoul) + 1, "a copy, with a counter");
        murder(&mut g, irma, vec![]);
        assert_eq!(zone(&g, irma), Zone::Graveyard);
        assert_eq!(grave_len(&g, q), 0);
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(grave_len(&g, q), power as usize);
    }
}

// ---- fault 2: Grip of Chaos and entries that have moved ----

/// A game with this seed and Grip of Chaos out.
fn grip(n: usize, seed: u64) -> Game {
    supported("Grip of Chaos");
    let mut g = game_seeded(n, 12, seed);
    g.multi_combat = n > 2;
    put(&mut g, 0, "Grip of Chaos");
    g
}

fn targets_of(g: &Game, i: usize) -> Chosen {
    assert_eq!(g.items[i].targets.len(), 1);
    g.items[i].targets[0]
}

fn differ(all: &[Chosen]) -> bool {
    all.iter().any(|c| *c != all[0])
}

/// Night's Whisper, and Lightning Bolt above it, for which Grip of Chaos has triggered. The Whisper is
/// countered: the Bolt is one place lower, and still gets a random target. (Counterspell gets one too, so
/// only the games count in which it ends up on the Whisper.)
#[test]
fn grip_of_chaos_finds_a_spell_after_one_below_it_has_left() {
    for n in [2, 4] {
        let mut picks = Vec::new();
        for seed in 0..60 {
            let mut g = grip(n, seed);
            let q = far(&g);
            let whisper = hand(&mut g, 0, "Night's Whisper");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            let counter = hand(&mut g, 0, "Counterspell");
            act(&mut g, Action::Cast(whisper));
            act(&mut g, Action::Cast(bolt));
            act(&mut g, seat(q));
            advance(&mut g, |g| g.items.len() == 3);
            act(&mut g, Action::Cast(counter));
            act(&mut g, aim(whisper));
            advance(&mut g, |g| g.items.len() == 5);
            advance(&mut g, |g| g.items.len() == 4);
            advance(&mut g, |g| g.items.len() < 4);
            assert_eq!(g.items.len(), 2, "one spell and the Bolt's Grip");
            if g.items[0].source != bolt {
                continue;
            }
            assert_eq!(targets_of(&g, 0), Chosen::Player(q));
            advance(&mut g, |g| g.items.len() == 1);
            assert_eq!(g.items[0].source, bolt);
            picks.push(targets_of(&g, 0));
        }
        assert!(picks.len() > 10, "{}", picks.len());
        assert!(differ(&picks), "{picks:?}");
    }
}

/// Two triggers of one Blood Artist, with a Grip of Chaos trigger for each. The lower one is countered: its
/// Grip does nothing, and the upper one's still finds it.
#[test]
fn grip_of_chaos_leaves_another_ability_of_the_source_alone() {
    for n in [2, 4] {
        supported("Volcanic Fallout");
        let mut picks = Vec::new();
        for seed in 0..100 {
            let mut g = grip(n, seed);
            let q = far(&g);
            let artist = put(&mut g, 0, "Blood Artist");
            g.objects[artist.0 as usize].counters = 3;
            put(&mut g, q, "Savannah Lions");
            put(&mut g, q, "Grizzly Bears");
            let fallout = hand(&mut g, 0, "Volcanic Fallout");
            let stifle = hand(&mut g, 0, "Stifle");
            act(&mut g, Action::Cast(fallout));
            // The first trigger is aimed at seat 0, the second at seat `q`.
            let mut aimed = 0;
            let mut guard = 0;
            while g.items.len() != 4 || g.pending != Pending::Priority(0) {
                guard += 1;
                assert!(guard < 100, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::ChooseTarget(_) => {
                        aimed += 1;
                        seat(if aimed == 1 { 0 } else { q })
                    }
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(aimed, 2);
            assert_eq!((g.items[0].source, g.items[1].source), (artist, artist));
            let upper = Chosen::Player(q);
            assert_eq!(targets_of(&g, 1), upper);
            act(&mut g, Action::Cast(stifle));
            run_until(&mut g, prefer(vec![aim(artist)]), |g| g.items.len() == 6);
            advance(&mut g, |g| g.items.len() == 5);
            advance(&mut g, |g| g.items.len() < 5);
            assert_eq!(g.items.len(), 3, "Stifle took one of the four");
            let lower_left = g.items[1].source != artist && targets_of(&g, 0) == upper;
            if g.items[0].source != artist || !lower_left {
                continue;
            }
            advance(&mut g, |g| g.items.len() == 2);
            let picked = targets_of(&g, 0);
            advance(&mut g, |g| g.items.len() == 1);
            assert_eq!(targets_of(&g, 0), picked, "seed {seed}: not chosen for this one");
            picks.push(picked);
        }
        assert!(picks.len() > 10, "{}", picks.len());
        assert!(differ(&picks), "{picks:?}");
    }
}

/// A player leaves the game, and their spell with them (CR 800.4a): what was above it is found.
#[test]
fn grip_of_chaos_finds_a_spell_after_a_player_has_left() {
    let mut picks = Vec::new();
    for seed in 0..30 {
        let mut g = grip(4, seed);
        let opt = hand(&mut g, 1, "Opt");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        pass_to(&mut g, 1);
        act(&mut g, Action::Cast(opt));
        pass_to(&mut g, 0);
        assert_eq!(g.items.len(), 1);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, seat(2));
        advance(&mut g, |g| g.items.len() == 3);
        g.players[1].life = 0;
        advance(&mut g, |g| g.items.len() == 2);
        assert_eq!(g.items[0].source, bolt, "the Opt has gone");
        advance(&mut g, |g| g.items.len() == 1);
        assert_eq!(g.items[0].source, bolt);
        assert_ne!(targets_of(&g, 0), Chosen::Player(1));
        picks.push(targets_of(&g, 0));
    }
    assert!(differ(&picks), "{picks:?}");
}
