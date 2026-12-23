//! Cards push 4 core, lane bugs10: every place that sacrifices a permanent announces it, once, for
//! the player who sacrificed it (CR 701.21a). Engine: bolt-core/src/game/w4c_bugs10.rs.
//! Helpers copied from tests/w4_c_dietrig.rs.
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

// ---- who heard what ----

/// Juri (+1/+1 counter "whenever you sacrifice a permanent") for every seat but `devil`, which has
/// Mayhem Devil ("whenever a player sacrifices a permanent": 1 damage, always aimed at its own
/// controller here).
struct Ears {
    juri: Vec<Option<ObjId>>,
    devil: ObjId,
    seat: usize,
    life: i32,
}

fn ears(g: &mut Game, devil: usize) -> Ears {
    let juri = (0..g.n_players())
        .map(|p| (p != devil).then(|| put(g, p, "Juri, Master of the Revue")))
        .collect();
    Ears {
        juri,
        devil: put(g, devil, "Mayhem Devil"),
        seat: devil,
        life: g.players[devil].life,
    }
}

impl Ears {
    /// How many sacrifices each seat's Juri heard (0 for the Devil's seat).
    fn juris(&self, g: &Game) -> Vec<i32> {
        self.juri
            .iter()
            .map(|j| j.map_or(0, |j| g.obj(j).counters))
            .collect()
    }

    /// How many sacrifices Mayhem Devil heard.
    fn devils(&self, g: &Game) -> i32 {
        self.life - g.players[self.seat].life
    }

    /// `who[p]` sacrifices by each seat `p`: every Juri heard her own seat's, the Devil all of them.
    fn check(&self, g: &Game, who: &[i32]) {
        let mut own = who.to_vec();
        own[self.seat] = 0;
        assert_eq!(self.juris(g), own, "{} seats: whose sacrifices", who.len());
        assert_eq!(
            self.devils(g),
            who.iter().sum::<i32>(),
            "{} seats: all",
            who.len()
        );
    }

    /// The answers that keep the listeners and aim the Devil at its own controller.
    fn want(&self, more: Vec<Action>) -> Vec<Action> {
        let mut v = more;
        v.push(Action::Target(Target::Player(self.seat)));
        v.push(Action::Pick(self.devil));
        v.extend(self.juri.iter().flatten().map(|&j| Action::Pick(j)));
        v
    }
}

/// Plays on until `done`, answering with the first of `want` that's legal, else `No`, else the first
/// legal action. Nobody attacks or blocks.
fn go(g: &mut Game, want: &[Action], done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => answer(g, want),
        };
        act(g, a);
    }
}

fn answer(g: &Game, want: &[Action]) -> Action {
    let l = g.legal_actions();
    want.iter()
        .copied()
        .find(|a| l.contains(a))
        .unwrap_or_else(|| no_or_first(g))
}

/// Everything on the stack resolves.
fn done_now(g: &mut Game, want: &[Action]) {
    run(g, |g| answer(g, want));
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Seat `q`'s first main phase, from seat 0's in turn 3; everything before it has resolved.
fn main_of(g: &mut Game, q: usize, want: &[Action]) {
    let turn = 3 + q as u32;
    go(g, want, |g| {
        (g.turn, g.active, g.step) == (turn, q, Step::Main1) && quiet(g)
    });
}

/// The turn after this one.
fn next_turn(g: &mut Game, want: &[Action]) {
    let turn = g.turn + 1;
    go(g, want, |g| g.turn == turn && g.step == Step::Main1 && quiet(g));
}

fn swing(g: &mut Game, c: ObjId, q: usize) {
    go(g, &[], |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

fn gone(g: &Game, c: ObjId) -> bool {
    g.obj(c).zone != Zone::Battlefield
}

/// `n` for seat `p`, 0 for the others.
fn only_seat(seats: usize, p: usize, n: i32) -> Vec<i32> {
    (0..seats).map(|q| if q == p { n } else { 0 }).collect()
}

/// A seat other than 0, and not the next one at four seats.
fn far(seats: usize) -> usize {
    if seats > 2 {
        2
    } else {
        1
    }
}

const SEATS: [usize; 2] = [2, 4];

// ---- places that already announce the sacrifice: still once ----

#[test]
fn an_announced_sacrifice_is_heard_once() {
    for seats in SEATS {
        // As a cost.
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let altar = put(&mut g, 0, "Ashnod's Altar");
        let bear = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::ActivateWith(altar, 0, bear));
        done_now(&mut g, &e.want(vec![]));
        e.check(&g, &only_seat(seats, 0, 1));
        // The choice between two creatures with the greatest power.
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let mut picks = Vec::new();
        for p in 1..seats {
            picks.push(Action::Pick(put(&mut g, p, "Serra Angel")));
            put(&mut g, p, "Serra Angel");
        }
        let doom = hand(&mut g, 0, "Crackling Doom");
        act(&mut g, Action::Cast(doom));
        done_now(&mut g, &e.want(picks));
        let who: Vec<i32> = (0..seats).map(|p| (p > 0) as i32).collect();
        e.check(&g, &who);
    }
}

// ---- F: delayed sacrifices ----

#[test]
fn f_mobilized_tokens_at_the_end_step() {
    for seats in SEATS {
        let mut g = multi(seats);
        let mut e = ears(&mut g, seats - 1);
        let voice = put(&mut g, 0, "Voice of Victory");
        swing(&mut g, voice, seats - 1);
        let want = e.want(vec![]);
        go(&mut g, &want, |g| g.step == Step::Main2);
        let warriors = tokens(&g, 0, "Warrior");
        assert_eq!(warriors.len(), 2);
        e.life = g.players[seats - 1].life; // after combat damage
        next_turn(&mut g, &want);
        assert!(warriors.iter().all(|&w| gone(&g, w)));
        e.check(&g, &only_seat(seats, 0, 2));
    }
}

#[test]
fn f_sneak_attack_at_the_end_step() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let sneak = put(&mut g, 0, "Sneak Attack");
        let angel = hand(&mut g, 0, "Serra Angel");
        act(&mut g, Action::Activate(sneak, 0));
        let want = e.want(vec![Action::Pick(angel)]);
        done_now(&mut g, &want);
        assert!(!gone(&g, angel));
        e.check(&g, &vec![0; seats]);
        next_turn(&mut g, &want);
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn f_decayed_at_the_end_of_combat() {
    for seats in SEATS {
        let mut g = multi(seats);
        let mut e = ears(&mut g, seats - 1);
        let demon = put(&mut g, 0, "Rot-Curse Rakshasa");
        swing(&mut g, demon, seats - 1);
        e.life -= g.power(demon); // combat damage
        let want = e.want(vec![]);
        go(&mut g, &want, |g| g.step == Step::Main2 && quiet(g));
        assert_eq!(g.obj(demon).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

// ---- H: a finished Saga (CR 714.4) ----

#[test]
fn h_a_finished_saga() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let saga = put(&mut g, q, "Phyrexian Scriptures");
        g.objects[saga.0 as usize].lore = 2;
        // A death in the same turn isn't a sacrifice.
        let bear = put(&mut g, q, "Grizzly Bears");
        let want = e.want(vec![]);
        murder(&mut g, bear, want.clone());
        e.check(&g, &vec![0; seats]);
        main_of(&mut g, q, &want);
        go(&mut g, &want, |g| g.step == Step::End);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, q, 1));
    }
}

// ---- B: the source itself ----

#[test]
fn b_a_creature_sacrificed_by_its_own_trigger() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let ball = put(&mut g, 0, "Ball Lightning");
        let want = e.want(vec![]);
        next_turn(&mut g, &want);
        assert_eq!(g.obj(ball).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, 0, 1));
        // On that same end step an opponent's own one is that opponent's sacrifice.
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let ball = put(&mut g, q, "Ball Lightning");
        let want = e.want(vec![]);
        next_turn(&mut g, &want);
        assert_eq!(g.obj(ball).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, q, 1));
    }
}

#[test]
fn b_evoke() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let drifter = hand(&mut g, 0, "Mulldrifter");
        act(&mut g, Action::CastAlternative(drifter));
        done_now(&mut g, &e.want(vec![]));
        assert_eq!(g.obj(drifter).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn b_uro_unless_it_escaped() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let uro = hand(&mut g, 0, "Uro, Titan of Nature's Wrath");
        act(&mut g, Action::Cast(uro));
        done_now(&mut g, &e.want(vec![]));
        assert_eq!(g.obj(uro).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn b_vanishing() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let knocks = put(&mut g, q, "Four Knocks");
        g.objects[knocks.0 as usize].time_counters = 1;
        main_of(&mut g, q, &e.want(vec![]));
        assert_eq!(g.obj(knocks).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, q, 1));
    }
}

#[test]
fn b_the_gitrog_monster_without_a_land() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        let frog = put(&mut g, q, "The Gitrog Monster");
        main_of(&mut g, q, &e.want(vec![]));
        assert_eq!(g.obj(frog).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, q, 1));
    }
}

// ---- C: an upkeep cost not paid ----

#[test]
fn c_an_upkeep_cost_not_paid() {
    for seats in SEATS {
        for (name, kataki) in [("Mystic Remora", false), ("Bonesplitter", true)] {
            let q = far(seats);
            let mut g = game_with(seats, 0);
            g.multi_combat = seats > 2;
            let e = ears(&mut g, 0);
            if kataki {
                put(&mut g, 0, "Kataki, War's Wage");
            }
            let owed = put(&mut g, q, name);
            main_of(&mut g, q, &e.want(vec![]));
            assert_eq!(g.obj(owed).zone, Zone::Graveyard, "{name}");
            e.check(&g, &only_seat(seats, q, 1));
        }
    }
}

// ---- A: costs ----

#[test]
fn a_two_others_as_a_cost() {
    for seats in SEATS {
        for (name, food) in [
            ("Zopandrel, Hunger Dominus", "Grizzly Bears"),
            ("Mondrak, Glory Dominus", "Mind Stone"),
        ] {
            let mut g = multi(seats);
            let e = ears(&mut g, seats - 1);
            let dominus = put(&mut g, 0, name);
            let (a, b) = (put(&mut g, 0, food), put(&mut g, 0, food));
            act(&mut g, Action::ActivateWith(dominus, 0, a));
            done_now(&mut g, &e.want(vec![Action::Pick(b)]));
            assert!(gone(&g, a) && gone(&g, b), "{name}");
            e.check(&g, &only_seat(seats, 0, 2));
        }
    }
}

#[test]
fn a_dread_returns_flashback() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let bears = [0; 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let dread = graveyard(&mut g, 0, "Dread Return");
        act(&mut g, Action::CastFlashback(dread));
        let mut more = vec![Action::Target(Target::Object(angel))];
        more.extend(bears.map(Action::Pick));
        done_now(&mut g, &e.want(more));
        assert!(!gone(&g, angel) && bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &only_seat(seats, 0, 3));
    }
}

// ---- D: a player's choice ----

#[test]
fn d_god_eternal_bontu() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Mind Stone"));
        let bontu = hand(&mut g, 0, "God-Eternal Bontu");
        act(&mut g, Action::Cast(bontu));
        // Any number: these two, then no more (keeping the listeners).
        let more = [
            Action::Pick(a),
            Action::Pick(b),
            Action::Target(Target::Player(e.seat)),
        ];
        done_now(&mut g, &more);
        assert!(gone(&g, a) && gone(&g, b));
        e.check(&g, &only_seat(seats, 0, 2));
    }
}

#[test]
fn d_braids_and_each_opponent() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        put(&mut g, 0, "Braids, Arisen Nightmare");
        let bears: Vec<ObjId> = (0..seats).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let want = e.want(bears.iter().map(|&b| Action::Pick(b)).collect());
        next_turn(&mut g, &want);
        assert!(bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &vec![1; seats]);
    }
}

#[test]
fn d_the_only_creature_with_the_greatest_power() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let angels: Vec<ObjId> = (1..seats).map(|p| put(&mut g, p, "Serra Angel")).collect();
        let doom = hand(&mut g, 0, "Crackling Doom");
        act(&mut g, Action::Cast(doom));
        done_now(&mut g, &e.want(vec![]));
        assert!(angels.iter().all(|&a| gone(&g, a)));
        let who: Vec<i32> = (0..seats).map(|p| (p > 0) as i32).collect();
        e.check(&g, &who);
    }
}

#[test]
fn d_plaguecrafter_with_a_single_creature_each() {
    for seats in SEATS {
        let mut g = multi(seats);
        let devil = put(&mut g, 0, "Mayhem Devil");
        let bears: Vec<ObjId> = (1..seats).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let crafter = hand(&mut g, 0, "Plaguecrafter");
        act(&mut g, Action::Cast(crafter));
        done_now(
            &mut g,
            &[Action::Pick(crafter), Action::Target(Target::Player(0))],
        );
        assert!(!gone(&g, devil) && gone(&g, crafter) && bears.iter().all(|&b| gone(&g, b)));
        assert_eq!(life(&g)[0], 40 - seats as i32, "{seats} seats");
    }
}

// ---- E: several at once ----

/// Each opponent of seat 0 with two Bears beside their Juri.
fn bears_for_opponents(g: &mut Game) -> Vec<ObjId> {
    (1..g.n_players())
        .flat_map(|p| [p, p])
        .map(|p| put(g, p, "Grizzly Bears"))
        .collect()
}

/// Two for each opponent of seat 0.
fn two_each(seats: usize) -> Vec<i32> {
    (0..seats).map(|p| if p > 0 { 2 } else { 0 }).collect()
}

#[test]
fn e_lilianas_ultimate() {
    for seats in SEATS {
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        let bears = bears_for_opponents(&mut g);
        let lili = put(&mut g, 0, "Liliana, Dreadhorde General");
        g.objects[lili.0 as usize].loyalty = 10;
        act(&mut g, Action::Loyalty(lili, 2));
        done_now(&mut g, &e.want(vec![]));
        assert!(bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &two_each(seats));
    }
}

#[test]
fn e_each_keeps_one_nonland_of_each_type() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bears = bears_for_opponents(&mut g);
        let hulk = hand(&mut g, 0, "Cataclysmic Gearhulk");
        act(&mut g, Action::Cast(hulk));
        done_now(&mut g, &e.want(vec![]));
        assert!(!gone(&g, hulk) && bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &two_each(seats));
    }
}

#[test]
fn e_mythos_of_snapdax_with_black_and_red() {
    for seats in SEATS {
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        for land in ["Plains", "Plains", "Swamp", "Mountain"] {
            put(&mut g, 0, land);
        }
        let e = ears(&mut g, 0);
        let bears = bears_for_opponents(&mut g);
        let mythos = hand(&mut g, 0, "Mythos of Snapdax");
        act(&mut g, Action::Cast(mythos));
        done_now(&mut g, &e.want(vec![]));
        assert!(bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &two_each(seats));
    }
}

#[test]
fn e_deadly_brew() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bears: Vec<ObjId> = (0..seats).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let brew = hand(&mut g, 0, "Deadly Brew");
        act(&mut g, Action::Cast(brew));
        done_now(&mut g, &e.want(bears.iter().map(|&b| Action::Pick(b)).collect()));
        assert!(bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &vec![1; seats]);
    }
}

#[test]
fn e_promise_of_loyalty() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bears = bears_for_opponents(&mut g);
        let promise = hand(&mut g, 0, "Promise of Loyalty");
        act(&mut g, Action::Cast(promise));
        done_now(&mut g, &e.want(vec![]));
        assert!(bears.iter().all(|&b| gone(&g, b)));
        e.check(&g, &two_each(seats));
    }
}

#[test]
fn e_emrakul_leaves() {
    for seats in SEATS {
        let mut g = multi(seats);
        let q = seats - 1;
        put(&mut g, q, "Mayhem Devil");
        let emrakul = put(&mut g, 0, "Emrakul, the World Anew");
        let mine = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        let theirs = put(&mut g, q, "Grizzly Bears");
        let altar = put(&mut g, 0, "Ashnod's Altar");
        act(&mut g, Action::ActivateWith(altar, 0, emrakul));
        done_now(&mut g, &[Action::Target(Target::Player(q))]);
        assert!(mine.iter().all(|&b| gone(&g, b)) && !gone(&g, theirs));
        assert_eq!(life(&g)[q], 40 - 1 - 2, "{seats} seats: Emrakul, then the two");
    }
}

#[test]
fn e_wave_of_vitriol() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        for p in 0..seats {
            put(&mut g, p, "Mind Stone");
            put(&mut g, p, "Glorious Anthem");
        }
        let wave = hand(&mut g, 0, "Wave of Vitriol");
        act(&mut g, Action::Cast(wave));
        done_now(&mut g, &e.want(vec![]));
        e.check(&g, &vec![2; seats]);
    }
}

// ---- G: as another permanent leaves ----

#[test]
fn g_the_creature_of_a_reanimating_aura() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let angel = graveyard(&mut g, 1, "Serra Angel");
        let aura = hand(&mut g, 0, "Animate Dead");
        act(&mut g, Action::Cast(aura));
        let want = e.want(vec![Action::Target(Target::Object(angel))]);
        done_now(&mut g, &want);
        assert_eq!((gone(&g, angel), g.obj(angel).controller), (false, 0));
        let disenchant = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(disenchant));
        done_now(&mut g, &e.want(vec![Action::Target(Target::Object(aura))]));
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        // Destroying the Aura isn't a sacrifice; the creature's end is.
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

// ---- "sacrifice this. If you do" / "When you do": only if it was sacrificed (CR 608.2c, 603.12) ----

/// Seat `q` takes `x`, for good.
fn take(g: &mut Game, x: ObjId, q: usize) {
    g.objects[x.0 as usize].controller = q;
}

/// Plays on until a trigger of `x` is on the stack and seat 0 has priority.
fn until_trigger(g: &mut Game, x: ObjId, want: &[Action]) {
    go(g, want, |g| {
        g.pending == Pending::Priority(0) && g.items.iter().any(|i| i.source == x)
    });
}

/// Seat 0 destroys `x` with Beast Within in response, then everything resolves.
fn destroy_in_response(g: &mut Game, x: ObjId, want: &[Action]) {
    let beast = hand(g, 0, "Beast Within");
    act(g, Action::Cast(beast));
    let mut w = vec![aim(x)];
    w.extend_from_slice(want);
    done_now(g, &w);
    assert_eq!(zone(g, x), Zone::Graveyard);
}

/// Seat 0 with Sanctum of Ugin and two Spellskites to find.
fn sanctum(seats: usize) -> (Game, Ears, ObjId, [ObjId; 2]) {
    let mut g = multi(seats);
    let e = ears(&mut g, seats - 1);
    let land = put(&mut g, 0, "Sanctum of Ugin");
    let skites = [0; 2].map(|_| g.add_card(0, cid("Spellskite"), Zone::Library));
    (g, e, land, skites)
}

fn found(g: &Game, cards: &[ObjId]) -> usize {
    cards.iter().filter(|&&c| zone(g, c) == Zone::Hand).count()
}

#[test]
fn sanctum_of_ugin_sacrificed_searches_once() {
    for seats in SEATS {
        let (mut g, e, land, skites) = sanctum(seats);
        let want = e.want(vec![
            Action::Yes,
            Action::Pick(skites[0]),
            Action::Pick(skites[1]),
        ]);
        let spell = hand(&mut g, 0, "Platinum Angel");
        act(&mut g, Action::Cast(spell));
        done_now(&mut g, &want);
        assert_eq!((zone(&g, land), found(&g, &skites)), (Zone::Graveyard, 1));
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn sanctum_of_ugin_already_gone_searches_nothing() {
    for seats in SEATS {
        let (mut g, e, land, skites) = sanctum(seats);
        let want = e.want(vec![
            Action::Yes,
            Action::Pick(skites[0]),
            Action::Pick(skites[1]),
        ]);
        let spell = hand(&mut g, 0, "Platinum Angel");
        act(&mut g, Action::Cast(spell));
        until_trigger(&mut g, land, &want);
        destroy_in_response(&mut g, land, &want);
        assert_eq!(found(&g, &skites), 0, "{seats} seats");
        e.check(&g, &vec![0; seats]);
    }
}

#[test]
fn sanctum_of_ugin_with_two_triggers_searches_once() {
    for seats in SEATS {
        let (mut g, e, land, skites) = sanctum(seats);
        put(&mut g, 0, "Vedalken Orrery");
        let want = e.want(vec![
            Action::Yes,
            Action::Pick(skites[0]),
            Action::Pick(skites[1]),
        ]);
        for _ in 0..2 {
            let spell = hand(&mut g, 0, "Platinum Angel");
            act(&mut g, Action::Cast(spell));
        }
        until_trigger(&mut g, land, &want);
        assert_eq!(g.items.iter().filter(|i| i.source == land).count(), 2);
        done_now(&mut g, &want);
        assert_eq!((zone(&g, land), found(&g, &skites)), (Zone::Graveyard, 1));
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn angelic_renewal_already_gone_returns_nothing() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let renewal = put(&mut g, 0, "Angelic Renewal");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let want = e.want(vec![Action::Yes]);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, aim(bear));
        until_trigger(&mut g, renewal, &want);
        destroy_in_response(&mut g, renewal, &want);
        assert_eq!(zone(&g, bear), Zone::Graveyard, "{seats} seats");
        e.check(&g, &vec![0; seats]);
    }
}

#[test]
fn angelic_renewal_returns_one_of_two_creatures() {
    for seats in SEATS {
        let mut g = multi(seats);
        let renewal = put(&mut g, 0, "Angelic Renewal");
        let bears = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        cast(&mut g, "Day of Judgment", vec![Action::Yes]);
        assert_eq!(zone(&g, renewal), Zone::Graveyard);
        assert_eq!(
            bears.iter().filter(|&&b| !gone(&g, b)).count(),
            1,
            "{seats} seats"
        );
    }
}

#[test]
fn angelic_renewal_somebody_else_took_returns_nothing() {
    for seats in SEATS {
        let mut g = multi(seats);
        let renewal = put(&mut g, 0, "Angelic Renewal");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, aim(bear));
        until_trigger(&mut g, renewal, &[]);
        take(&mut g, renewal, far(seats));
        done_now(&mut g, &[Action::Yes]);
        assert_eq!(
            (gone(&g, renewal), gone(&g, bear)),
            (false, true),
            "{seats} seats"
        );
    }
}

const CAPENNA: [&str; 5] = [
    "Brokers Hideout",
    "Cabaretti Courtyard",
    "Maestros Theater",
    "Obscura Storefront",
    "Riveteers Overlook",
];

/// Seat 0 plays `name` with one of each basic in the library, all of them wanted.
fn capenna(g: &mut Game, name: &str) -> (ObjId, Vec<Action>) {
    let mut want = vec![Action::Yes];
    for basic in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        want.push(Action::Pick(g.add_card(0, cid(basic), Zone::Library)));
    }
    let land = hand(g, 0, name);
    act(g, Action::PlayLand(land));
    (land, want)
}

#[test]
fn a_new_capenna_land_is_sacrificed_then_searches() {
    for seats in SEATS {
        for name in CAPENNA {
            let mut g = multi(seats);
            let e = ears(&mut g, seats - 1);
            let before = (g.permanents(0).count(), g.players[0].life);
            let (land, want) = capenna(&mut g, name);
            done_now(&mut g, &e.want(want));
            assert_eq!(zone(&g, land), Zone::Graveyard, "{name}");
            let now = (g.permanents(0).count(), g.players[0].life);
            assert_eq!(now, (before.0 + 1, before.1 + 1), "{name}");
            e.check(&g, &only_seat(seats, 0, 1));
        }
    }
}

#[test]
fn a_new_capenna_land_already_gone_does_nothing() {
    for seats in SEATS {
        for name in CAPENNA {
            let mut g = multi(seats);
            let e = ears(&mut g, seats - 1);
            let (land, want) = capenna(&mut g, name);
            let want = e.want(want);
            until_trigger(&mut g, land, &want);
            let before = (named(&g, 0, "Beast").len(), g.players[0].life);
            let lands = |g: &Game| g.permanents(0).filter(|&c| g.def_of(c).types.land).count();
            let n = lands(&g);
            destroy_in_response(&mut g, land, &want);
            assert_eq!(lands(&g), n - 1, "{name}: only the land itself is gone");
            assert_eq!(before, (0, g.players[0].life), "{name}: no life");
            e.check(&g, &vec![0; seats]);
        }
    }
}

#[test]
fn claim_the_kingdom_already_gone_gives_no_counter() {
    for (seats, respond) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let claim = put(&mut g, 0, "Claim the Kingdom");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[claim.0 as usize].kind_counters = 3;
        let want = e.want(vec![aim(bear)]);
        let forest = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(forest));
        until_trigger(&mut g, claim, &want); // the landfall trigger
        go(&mut g, &want, |g| g.obj(claim).kind_counters == 4);
        if respond {
            until_trigger(&mut g, claim, &want);
            destroy_in_response(&mut g, claim, &want);
        } else {
            done_now(&mut g, &want);
        }
        assert_eq!(zone(&g, claim), Zone::Graveyard);
        assert_eq!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE), !respond);
        e.check(&g, &only_seat(seats, 0, i32::from(!respond)));
    }
}

#[test]
fn death_to_our_enemies_already_gone_deals_no_damage() {
    for (seats, respond) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let q = far(seats);
        let plan = put(&mut g, 0, "Death to Our Enemies");
        g.objects[plan.0 as usize].kind_counters = 3;
        // Seat 0 has the Devil: its own damage goes to itself, the seven to seat `q`.
        let life = g.players[q].life;
        let mut done = false;
        let mut want = vec![Action::Amount(7)];
        want.extend(e.want(vec![]));
        let bauble = hand(&mut g, 0, "Mishra's Bauble");
        act(&mut g, Action::Cast(bauble));
        go(&mut g, &want, |g| g.obj(plan).kind_counters == 4);
        if respond {
            until_trigger(&mut g, plan, &want);
            destroy_in_response(&mut g, plan, &want);
        } else {
            run(&mut g, |g| {
                let l = g.legal_actions();
                let ours = g.choosing.as_ref().is_some_and(|c| c.item.source == plan);
                if ours && !done && l.contains(&seat(q)) {
                    done = true;
                    return seat(q);
                }
                if ours && l.contains(&Action::No) {
                    return Action::No; // one target only
                }
                answer(g, &want)
            });
        }
        assert_eq!(zone(&g, plan), Zone::Graveyard);
        assert_eq!(
            g.players[q].life,
            life - if respond { 0 } else { 7 },
            "{seats} seats"
        );
        e.check(&g, &only_seat(seats, 0, i32::from(!respond)));
    }
}

// ---- a permanent somebody else has taken (CR 701.21a) ----

#[test]
fn a_delayed_sacrifice_leaves_a_permanent_you_no_longer_control() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, if seats > 2 { 3 } else { 1 });
        let sneak = put(&mut g, 0, "Sneak Attack");
        let (angel, mine) = (hand(&mut g, 0, "Serra Angel"), hand(&mut g, 0, "Serra Angel"));
        for c in [angel, mine] {
            act(&mut g, Action::Activate(sneak, 0));
            done_now(&mut g, &[Action::Pick(c)]);
        }
        take(&mut g, angel, q);
        let want = e.want(vec![]);
        next_turn(&mut g, &want);
        assert_eq!((gone(&g, angel), g.obj(angel).controller), (false, q));
        assert!(gone(&g, mine));
        // The next end step only: it stays for good, even back with seat 0.
        take(&mut g, angel, 0);
        next_turn(&mut g, &want);
        assert!(!gone(&g, angel));
        e.check(&g, &only_seat(seats, 0, 1));
    }
}

#[test]
fn a_decayed_attacker_taken_during_combat_stays() {
    for seats in SEATS {
        let mut g = multi(seats);
        let demon = put(&mut g, 0, "Rot-Curse Rakshasa");
        swing(&mut g, demon, seats - 1);
        take(&mut g, demon, seats - 1);
        go(&mut g, &[], |g| g.step == Step::Main2 && quiet(g));
        assert!(!gone(&g, demon), "{seats} seats");
    }
}

#[test]
fn a_tokens_own_sacrifice_ability_is_its_new_controllers() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bear = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, "Electroduplicate", vec![aim(bear)]);
        let copy = tokens(&g, 0, "Grizzly Bears")[0];
        take(&mut g, copy, q);
        next_turn(&mut g, &e.want(vec![]));
        assert!(gone(&g, copy));
        e.check(&g, &only_seat(seats, q, 1));
    }
}

#[test]
fn cauldron_dances_creature_is_sacrificed_by_its_new_controller() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let angel = hand(&mut g, 0, "Serra Angel");
        let attacker = put(&mut g, 0, "Grizzly Bears");
        swing(&mut g, attacker, seats - 1); // "Cast this spell only during combat"
        assert_eq!(g.pending, Pending::Priority(0));
        let dance = hand(&mut g, 0, "Cauldron Dance");
        act(&mut g, Action::Cast(dance));
        done_now(&mut g, &e.want(vec![aim(bear), Action::Pick(angel)]));
        assert!(!gone(&g, angel));
        take(&mut g, angel, q);
        next_turn(&mut g, &e.want(vec![]));
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        e.check(&g, &only_seat(seats, q, 1));
    }
}

// ---- "can't be sacrificed" ----

#[test]
fn lilianas_ultimate_respects_sigarda() {
    for seats in SEATS {
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        let q = far(seats);
        let sigarda = put(&mut g, q, "Sigarda, Host of Herons");
        let bears = bears_for_opponents(&mut g);
        let lili = put(&mut g, 0, "Liliana, Dreadhorde General");
        g.objects[lili.0 as usize].loyalty = 10;
        act(&mut g, Action::Loyalty(lili, 2));
        done_now(&mut g, &e.want(vec![]));
        for &b in &bears {
            assert_eq!(gone(&g, b), g.obj(b).owner != q, "{seats} seats");
        }
        assert!(!gone(&g, sigarda));
        let mut who = two_each(seats);
        who[q] = 0;
        e.check(&g, &who);
    }
}

#[test]
fn ball_lightning_taken_with_its_trigger_on_the_stack_stays() {
    for seats in SEATS {
        for taken in [false, true] {
            let q = far(seats);
            let mut g = multi(seats);
            let e = ears(&mut g, 0);
            let ball = put(&mut g, 0, "Ball Lightning");
            let want = e.want(vec![]);
            until_trigger(&mut g, ball, &want);
            if taken {
                take(&mut g, ball, q);
            }
            done_now(&mut g, &want);
            assert_eq!(gone(&g, ball), !taken, "{seats} seats");
            e.check(&g, &only_seat(seats, 0, i32::from(!taken)));
            // Its new controller's own trigger, at the next end step.
            next_turn(&mut g, &want);
            next_turn(&mut g, &want);
            assert!(gone(&g, ball));
            e.check(&g, &only_seat(seats, if taken { q } else { 0 }, 1));
        }
    }
}

#[test]
fn a_token_taken_with_its_own_sacrifice_trigger_on_the_stack_stays() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let bear = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, "Electroduplicate", vec![aim(bear)]);
        let copy = *tokens(&g, 0, "Grizzly Bears").last().expect("the copy");
        let want = e.want(vec![]);
        until_trigger(&mut g, copy, &want);
        take(&mut g, copy, q);
        done_now(&mut g, &want);
        assert!(!gone(&g, copy), "{seats} seats");
        e.check(&g, &vec![0; seats]);
        next_turn(&mut g, &want);
        next_turn(&mut g, &want);
        assert!(
            gone(&g, copy),
            "its new controller's trigger, at the next end step"
        );
        e.check(&g, &only_seat(seats, q, 1));
    }
}

// ---- Necromancy at instant speed: the next cleanup step ----

#[test]
fn necromancy_at_instant_speed_lasts_until_the_cleanup_step() {
    for seats in SEATS {
        let mut g = multi(seats);
        let e = ears(&mut g, seats - 1);
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let turn = g.turn;
        go(&mut g, &[], |g| {
            g.step == Step::End && g.pending == Pending::Priority(0)
        });
        let nec = hand(&mut g, 0, "Necromancy");
        act(&mut g, Action::Cast(nec));
        let want = e.want(vec![aim(angel)]);
        done_now(&mut g, &want);
        assert!(!gone(&g, angel) && !gone(&g, nec), "cast in the end step");
        go(&mut g, &want, |g| g.turn != turn || gone(g, nec));
        assert_eq!(
            (g.turn, g.step),
            (turn, Step::Cleanup),
            "{seats} seats: this turn's cleanup"
        );
        next_turn(&mut g, &want);
        assert!(gone(&g, angel) && gone(&g, nec));
        // The enchantment, then the creature.
        e.check(&g, &only_seat(seats, 0, 2));
    }
}

#[test]
fn necromancy_at_instant_speed_is_still_there_in_the_end_step() {
    for seats in SEATS {
        let mut g = multi(seats);
        let angel = graveyard(&mut g, 0, "Serra Angel");
        go(&mut g, &[], |g| {
            (g.active, g.step, g.pending == Pending::Priority(0)) == (1, Step::Main1, true)
        });
        let nec = hand(&mut g, 0, "Necromancy");
        act(&mut g, Action::Cast(nec));
        done_now(&mut g, &[aim(angel)]);
        go(&mut g, &[], |g| {
            g.step == Step::End && g.pending == Pending::Priority(0)
        });
        assert!(!gone(&g, angel) && !gone(&g, nec), "{seats} seats");
        next_turn(&mut g, &[]);
        assert!(gone(&g, angel) && gone(&g, nec));
    }
}

#[test]
fn necromancy_as_a_sorcery_stays() {
    for seats in SEATS {
        let mut g = multi(seats);
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let nec = cast(&mut g, "Necromancy", vec![aim(angel)]);
        next_turn(&mut g, &[]);
        assert!(!gone(&g, angel) && !gone(&g, nec), "{seats} seats");
    }
}

#[test]
fn evoke_and_uro_taken_with_the_trigger_on_the_stack_stay() {
    for seats in SEATS {
        for (name, evoked) in [("Mulldrifter", true), ("Uro, Titan of Nature's Wrath", false)] {
            let q = far(seats);
            let mut g = multi(seats);
            let e = ears(&mut g, 0);
            let c = hand(&mut g, 0, name);
            act(
                &mut g,
                if evoked {
                    Action::CastAlternative(c)
                } else {
                    Action::Cast(c)
                },
            );
            let want = e.want(vec![]);
            go(&mut g, &want, |g| !gone(g, c));
            until_trigger(&mut g, c, &want);
            take(&mut g, c, q);
            done_now(&mut g, &want);
            assert_eq!((gone(&g, c), g.obj(c).controller), (false, q), "{name}");
            e.check(&g, &vec![0; seats]);
        }
    }
}

#[test]
fn phantasmal_image_taken_with_its_trigger_on_the_stack_stays() {
    for seats in SEATS {
        for taken in [false, true] {
            let q = far(seats);
            let mut g = multi(seats);
            let e = ears(&mut g, 0);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let image = cast(&mut g, "Phantasmal Image", vec![Action::Pick(bear)]);
            assert_eq!(g.def_of(image).name, "Grizzly Bears");
            let growth = hand(&mut g, 0, "Giant Growth");
            act(&mut g, Action::Cast(growth));
            act(&mut g, aim(image));
            let want = e.want(vec![]);
            until_trigger(&mut g, image, &want);
            if taken {
                take(&mut g, image, q);
            }
            done_now(&mut g, &want);
            assert_eq!(gone(&g, image), !taken, "{seats} seats");
            e.check(&g, &only_seat(seats, 0, i32::from(!taken)));
        }
    }
}

#[test]
fn the_gitrog_monster_taken_with_its_trigger_on_the_stack_stays() {
    // With no land to sacrifice, and with one its controller won't sacrifice.
    for (seats, lands) in [(2, 0), (2, 1), (4, 0), (4, 1)] {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        for _ in 0..lands {
            put(&mut g, q, "Forest");
        }
        let frog = put(&mut g, q, "The Gitrog Monster");
        let want = e.want(vec![]);
        until_trigger(&mut g, frog, &want);
        assert_eq!((g.active, g.step), (q, Step::Upkeep));
        take(&mut g, frog, 0);
        done_now(&mut g, &want);
        assert!(!gone(&g, frog), "{seats} seats, {lands} lands");
        e.check(&g, &vec![0; seats]);
    }
}

#[test]
fn a_permanent_taken_with_its_upkeep_cost_on_the_stack_stays() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        let remora = put(&mut g, q, "Mystic Remora");
        let want = e.want(vec![]);
        until_trigger(&mut g, remora, &want);
        take(&mut g, remora, 0);
        done_now(&mut g, &want); // not paid
        assert!(!gone(&g, remora), "{seats} seats");
        e.check(&g, &vec![0; seats]);
    }
}

// ---- "sacrifice this unless", taken meanwhile: the older places ----

/// A seat's `name` triggers in its upkeep, seat 0 takes it with that on the stack, and nothing is
/// paid: it stays, and nobody sacrificed anything. `hear`: with this lane's listeners (creatures).
fn taken_in_its_upkeep(name: &str, hear: bool) {
    for seats in SEATS {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = hear.then(|| ears(&mut g, 0));
        let want = e.as_ref().map_or(Vec::new(), |e| e.want(vec![]));
        let x = put(&mut g, q, name);
        until_trigger(&mut g, x, &want);
        assert_eq!((g.active, g.step), (q, Step::Upkeep), "{name}");
        take(&mut g, x, 0);
        done_now(&mut g, &want);
        assert_eq!(
            (gone(&g, x), g.obj(x).controller),
            (false, 0),
            "{name}, {seats} seats"
        );
        if let Some(e) = e {
            e.check(&g, &vec![0; seats]);
        }
    }
}

/// Seat 0 plays the land `name`, another seat takes it with its trigger on the stack, and no land is
/// returned: it stays.
fn taken_as_it_entered(name: &str) {
    for seats in SEATS {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, seats - 1);
        let want = e.want(vec![]);
        let x = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(x));
        until_trigger(&mut g, x, &want);
        take(&mut g, x, q);
        done_now(&mut g, &want);
        assert_eq!(
            (gone(&g, x), g.obj(x).controller),
            (false, q),
            "{name}, {seats} seats"
        );
        e.check(&g, &vec![0; seats]);
    }
}

#[test]
fn a_lair_taken_meanwhile_stays() {
    taken_as_it_entered("Rith's Grove");
}

#[test]
fn karoo_taken_meanwhile_stays() {
    taken_as_it_entered("Karoo");
}

#[test]
fn braid_of_fire_taken_meanwhile_stays() {
    taken_in_its_upkeep("Braid of Fire", true);
}

#[test]
fn herald_of_leshrac_taken_meanwhile_stays() {
    taken_in_its_upkeep("Herald of Leshrac", true);
}

#[test]
fn glacial_chasm_taken_meanwhile_stays() {
    taken_in_its_upkeep("Glacial Chasm", true);
}

#[test]
fn eldrazi_monument_taken_meanwhile_stays() {
    taken_in_its_upkeep("Eldrazi Monument", false); // its controller has no creature to sacrifice
}

#[test]
fn echo_taken_meanwhile_stays() {
    taken_in_its_upkeep("Mogg War Marshal", true);
}

#[test]
fn an_artifact_kataki_taxes_taken_meanwhile_stays() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = game_with(seats, 0);
        g.multi_combat = seats > 2;
        let e = ears(&mut g, 0);
        let kataki = put(&mut g, 0, "Kataki, War's Wage");
        let tool = put(&mut g, q, "Bonesplitter");
        let want = e.want(vec![]);
        go(&mut g, &want, |g| {
            g.active == q && g.pending == Pending::Priority(0) && g.items.iter().any(|i| i.source == kataki)
        });
        take(&mut g, tool, 0);
        done_now(&mut g, &want);
        assert_eq!(
            (gone(&g, tool), g.obj(tool).controller),
            (false, 0),
            "{seats} seats"
        );
        e.check(&g, &vec![0; seats]);
    }
}

#[test]
fn phyrexian_soulgorger_taken_meanwhile_stays() {
    taken_in_its_upkeep("Phyrexian Soulgorger", true);
}

#[test]
fn egon_god_of_death_taken_meanwhile_stays() {
    taken_in_its_upkeep("Egon, God of Death // Throne of Death", true);
}

#[test]
fn gilded_drake_taken_meanwhile_stays() {
    for seats in SEATS {
        let q = far(seats);
        let mut g = multi(seats);
        let e = ears(&mut g, 0);
        let want = e.want(vec![]);
        let drake = hand(&mut g, 0, "Gilded Drake");
        act(&mut g, Action::Cast(drake));
        go(&mut g, &want, |g| !gone(g, drake));
        until_trigger(&mut g, drake, &want); // no target
        take(&mut g, drake, q);
        done_now(&mut g, &want);
        assert_eq!(
            (gone(&g, drake), g.obj(drake).controller),
            (false, q),
            "{seats} seats"
        );
        e.check(&g, &vec![0; seats]);
    }
}
