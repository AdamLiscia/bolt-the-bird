//! Cards push 4, lane BUGS77: protection from a player asks who last controlled a source that has left
//! (Absolute Virtue, Eon Frolicker). Helpers copied from w4_c_grants3.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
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

fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

fn cast_at(g: &mut Game, p: usize, name: &str, at: &[ObjId]) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(obj(t)));
    }
    run(g, first);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    /// "You have protection from each of your opponents."
    Virtue,
    /// "Until your next turn, you and planeswalkers you control gain protection from that player."
    Frolicker,
}

/// Seat 0 has a planeswalker, and protection from seat `q` (with Absolute Virtue: from every opponent).
fn guarded(n: usize, q: usize, by: By) -> (Game, ObjId) {
    let mut g = multi(n);
    let garruk = put(&mut g, 0, "Garruk Wildspeaker");
    g.objects[garruk.0 as usize].loyalty = 5;
    match by {
        By::Virtue => {
            put(&mut g, 0, "Absolute Virtue");
        }
        By::Frolicker => {
            let c = hand(&mut g, 0, "Eon Frolicker");
            cast_with(&mut g, c, pick(vec![Target::Player(q)]));
            assert_eq!(g.extra_turns, [q]);
        }
    }
    (g, garruk)
}

/// `name` of `owner`, under `controller`'s control.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let c = put(g, owner, name);
    g.objects[c.0 as usize].controller = controller;
    c
}

const ALL: [(usize, By); 4] = [
    (2, By::Virtue),
    (4, By::Virtue),
    (2, By::Frolicker),
    (4, By::Frolicker),
];

/// The other player of a stolen creature: one seat 0 has no protection from.
fn other(n: usize, by: By) -> usize {
    if n == 4 && by == By::Frolicker {
        3
    } else {
        0
    }
}

/// CR 702.16k: "All damage that would be dealt to such a permanent or player by sources controlled by
/// the specified player or owned by that player but not controlled by another player is prevented." CR
/// 608.2h: "if it's no longer in that zone ... the effect uses the object's last known information".
#[test]
fn a_dead_source_is_its_last_controllers() {
    for (n, by) in ALL {
        let (q, w) = (far(n), other(n, by));
        let (mut g, _) = guarded(n, q, by);
        // "When this creature dies, it deals 1 damage to each creature and each player."
        let theirs = stolen(&mut g, w, q, "Plague Spitter");
        let owned = stolen(&mut g, q, w, "Plague Spitter");
        let mut h = g.clone();
        cast_at(&mut h, 0, "Murder", &[theirs]);
        assert_eq!(h.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(
            (life(&h)[0], life(&h)[1]),
            (40, 39),
            "{by:?} {n}: q controlled it"
        );
        cast_at(&mut g, 0, "Murder", &[owned]);
        assert_eq!(g.obj(owned).zone, Zone::Graveyard);
        assert_eq!((life(&g)[0], life(&g)[1]), (39, 39), "{by:?} {n}: q only owns it");
    }
}

/// The ability was on the stack before its source left.
#[test]
fn a_source_that_dies_in_response_is_its_last_controllers() {
    for (n, by) in ALL {
        let (q, w) = (far(n), other(n, by));
        let (mut g, _) = guarded(n, q, by);
        // "{T}: This creature deals 1 damage to each opponent."
        let crew = stolen(&mut g, w, q, "Lobber Crew");
        until_priority(&mut g, q);
        act(&mut g, Action::Activate(crew, 0));
        until_priority(&mut g, 0);
        assert_eq!(g.items.len(), 1);
        cast_at(&mut g, 0, "Murder", &[crew]);
        assert_eq!(g.obj(crew).zone, Zone::Graveyard);
        for p in 0..n {
            let hit = p != 0 && p != q;
            assert_eq!(life(&g)[p], 40 - i32::from(hit), "{by:?} {n}: seat {p}");
        }
    }
}

/// CR 702.16k: "can't be targeted by spells or abilities the specified player controls".
#[test]
fn a_dead_creatures_trigger_targets_as_its_last_controllers() {
    for (n, by) in ALL {
        let (q, w) = (far(n), other(n, by));
        let (mut g, garruk) = guarded(n, q, by);
        // "When this creature dies, it deals 1 damage to any target."
        let theirs = stolen(&mut g, w, q, "Munitions Enthusiast");
        let owned = stolen(&mut g, q, w, "Munitions Enthusiast");
        let you = Action::Target(Target::Player(0));
        let walker = Action::Target(obj(garruk));
        let dies = |x: ObjId, chooser: usize| {
            let mut h = g.clone();
            let murder = hand(&mut h, 0, "Murder");
            act(&mut h, Action::Cast(murder));
            act(&mut h, Action::Target(obj(x)));
            while h.pending != Pending::ChooseTarget(chooser) {
                act(&mut h, Action::PassPriority);
            }
            h
        };
        let l = dies(theirs, q).legal_actions();
        assert!(!l.contains(&you) && l.contains(&Action::Target(Target::Player(q))));
        // Only the Frolicker protects planeswalkers.
        assert_eq!(l.contains(&walker), by == By::Virtue, "{n}");
        let mut h = dies(owned, w);
        let l = h.legal_actions();
        assert!(l.contains(&you) && l.contains(&walker), "{by:?} {n}");
        act(&mut h, walker);
        settle(&mut h);
        assert_eq!(h.obj(garruk).loyalty, 4, "{by:?} {n}: and it's dealt the damage");
    }
}

/// A copy of a spell is its own controller's, also when the original is yours.
#[test]
fn a_copy_of_your_spell_is_its_controllers() {
    for (n, by) in ALL {
        let q = far(n);
        let (mut g, _) = guarded(n, q, by);
        // "Boltwave deals 3 damage to each opponent."
        let wave = hand(&mut g, 0, "Boltwave");
        act(&mut g, Action::Cast(wave));
        until_priority(&mut g, q);
        cast_at(&mut g, q, "Twincast", &[wave]);
        for p in 0..n {
            let want = if p == 0 {
                40
            } else if p == q {
                37
            } else {
                34
            };
            assert_eq!(life(&g)[p], want, "{by:?} {n}: seat {p}");
        }
    }
}

/// The change of each player's life as `f` runs.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// "If a source you control would deal damage ...": a creature that died was controlled by whoever last
/// controlled it (CR 608.2h), not by its owner.
#[test]
fn a_dead_sources_damage_is_multiplied_for_its_last_controller() {
    // The card, and by how much it multiplies damage to an opponent and to yourself.
    let cards = [
        ("Fiery Emancipation", 3, 3),
        ("City on Fire", 3, 3),
        ("Twinflame Tyrant", 2, 1),
        ("Solphim, Mayhem Dominus", 2, 1),
    ];
    for n in [2, 4] {
        let q = far(n);
        for (name, others, you) in cards {
            // "When this creature dies, it deals 1 damage to each creature and each player."
            let mut g = multi(n);
            put(&mut g, 0, name);
            let mine = stolen(&mut g, q, 0, "Plague Spitter");
            let c = change(&mut g, |g| cast_at(g, 0, "Murder", &[mine]));
            let want: Vec<i32> = (0..n).map(|p| if p == 0 { -you } else { -others }).collect();
            assert_eq!(c, want, "{name}, {n} seats: you controlled it");
            let mut g = multi(n);
            put(&mut g, 0, name);
            let theirs = stolen(&mut g, 0, q, "Plague Spitter");
            let c = change(&mut g, |g| cast_at(g, 0, "Murder", &[theirs]));
            assert_eq!(c, vec![-1; n], "{name}, {n} seats: you only own it");
        }
    }
}

/// A copy of a spell is a source its own controller controls.
#[test]
fn a_copied_spells_damage_is_multiplied_for_the_copys_controller() {
    for n in [2, 4] {
        let q = far(n);
        for tripled in [0, q] {
            let mut g = multi(n);
            put(&mut g, tripled, "Fiery Emancipation");
            // "Boltwave deals 3 damage to each opponent."
            let wave = hand(&mut g, 0, "Boltwave");
            let c = change(&mut g, |g| {
                act(g, Action::Cast(wave));
                until_priority(g, q);
                cast_at(g, q, "Twincast", &[wave]);
            });
            let from = |p: usize| if p == tripled { 9 } else { 3 };
            let want: Vec<i32> = (0..n)
                .map(|p| {
                    let original = if p == 0 { 0 } else { from(0) };
                    let copy = if p == q { 0 } else { from(q) };
                    -(original + copy)
                })
                .collect();
            assert_eq!(c, want, "{n} seats, tripled for seat {tripled}");
        }
    }
}

/// Obscuring Haze: "Prevent all damage that would be dealt this turn by creatures your opponents
/// control."
#[test]
fn obscuring_haze_asks_who_last_controlled_a_dead_creature() {
    for n in [2, 4] {
        let q = far(n);
        for (owner, controller) in [(q, 0), (0, q)] {
            let mut g = multi(n);
            let spitter = stolen(&mut g, owner, controller, "Plague Spitter");
            cast_at(&mut g, 0, "Obscuring Haze", &[]);
            let c = change(&mut g, |g| cast_at(g, 0, "Murder", &[spitter]));
            assert_eq!(g.obj(spitter).zone, Zone::Graveyard);
            let want = if controller == 0 { -1 } else { 0 };
            assert_eq!(
                c,
                vec![want; n],
                "{n} seats: owner {owner}, controller {controller}"
            );
        }
    }
}

/// Torbran, Thane of Red Fell: "If a red source you control would deal damage to an opponent or a
/// permanent an opponent controls, it deals that much damage plus 2 instead."
#[test]
fn torbran_asks_who_last_controlled_a_red_source() {
    for n in [2, 4] {
        let q = far(n);
        for (owner, controller) in [(q, 0), (0, q)] {
            let mut g = multi(n);
            put(&mut g, 0, "Torbran, Thane of Red Fell");
            // "{T}: This creature deals 1 damage to each opponent." It dies in response.
            let crew = stolen(&mut g, owner, controller, "Lobber Crew");
            let c = change(&mut g, |g| {
                until_priority(g, controller);
                act(g, Action::Activate(crew, 0));
                until_priority(g, 0);
                cast_at(g, 0, "Murder", &[crew]);
            });
            assert_eq!(g.obj(crew).zone, Zone::Graveyard);
            let hit = if controller == 0 { -3 } else { -1 };
            let want: Vec<i32> = (0..n).map(|p| if p == controller { 0 } else { hit }).collect();
            assert_eq!(c, want, "{n} seats: owner {owner}, controller {controller}");
        }
    }
}

/// Energy Field: "Prevent all damage that would be dealt to you by sources you don't control."
#[test]
fn energy_field_asks_who_last_controlled_the_source() {
    for n in [2, 4] {
        let q = far(n);
        // Seat q's own source, which seat 0 owns: "it deals 1 damage to each creature and each player".
        let mut g = multi(n);
        let field = put(&mut g, q, "Energy Field");
        let spitter = stolen(&mut g, 0, q, "Plague Spitter");
        let c = change(&mut g, |g| cast_at(g, 0, "Murder", &[spitter]));
        assert_eq!(c, vec![-1; n], "{n} seats: a source seat {q} controlled");
        assert_eq!(g.obj(field).zone, Zone::Battlefield);
        // Seat 0's source, which seat q owns. Exiled in response, so no card goes to q's graveyard.
        let mut g = multi(n);
        let field = put(&mut g, q, "Energy Field");
        let crew = stolen(&mut g, q, 0, "Lobber Crew");
        act(&mut g, Action::Activate(crew, 0));
        let power = g.power(crew);
        let c = change(&mut g, |g| cast_at(g, 0, "Swords to Plowshares", &[crew]));
        assert_eq!(g.obj(crew).zone, Zone::Exile);
        assert_eq!(g.obj(field).zone, Zone::Battlefield);
        let want: Vec<i32> = (0..n)
            .map(|p| match p {
                0 => power,
                p if p == q => 0,
                _ => -1,
            })
            .collect();
        assert_eq!(c, want, "{n} seats: a source seat 0 controlled");
    }
}
