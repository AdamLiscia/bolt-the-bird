//! Cards push 3, lane C_O (saddle). Scripts in src/scripts/w3_c_o.rs. Helpers copied
//! from tests/w2_l8.rs.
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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
fn every_lane_w3_c_o_card_is_supported() {
    // Cloudspire Coordinator: [needs:count] tokens equal to the Mounts and Vehicles that entered under your control this turn
    for name in bolt_cards::scripts::W3_C_O_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

/// Attacks `q` with each of `who`, then finishes declaring.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    to_attacks(g);
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn flies(g: &Game, c: ObjId) -> bool {
    g.keywords(c).has(Keywords::FLYING)
}

/// `m`'s saddle or crew ability.
fn riding(g: &Game, m: ObjId) -> usize {
    let a = &g.def_of(m).activated;
    a.iter()
        .position(|a| a.saddle > 0 || a.crew > 0)
        .expect("saddle or crew")
}

/// Activates `m`'s saddle or crew ability tapping `riders`, and leaves it on the stack.
fn ride_waiting(g: &mut Game, m: ObjId, riders: &[ObjId]) {
    let n = riding(g, m);
    act(g, Action::ActivateWith(m, n, riders[0]));
    for &r in &riders[1..] {
        act(g, Action::Pick(r));
    }
    if matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::Yes);
    }
}

fn ride(g: &mut Game, m: ObjId, riders: &[ObjId]) {
    ride_waiting(g, m, riders);
    settle(g);
}

/// A 2-seat game with `name` (there since before this turn) and a rider for any Saddle up to 4,
/// saddled by it or not.
fn mount(name: &str, saddled: bool) -> (Game, ObjId, ObjId) {
    let mut g = game2();
    let m = put(&mut g, 0, name);
    let r = put(&mut g, 0, "Alpine Grizzly"); // 4/2
    if saddled {
        ride(&mut g, m, &[r]);
        assert!(g.obj(r).tapped);
    }
    assert_eq!(g.is_saddled(m), saddled);
    (g, m, r)
}

/// `mount`, attacking the opponent; its trigger is answered with `f`.
fn mount_attacks(name: &str, saddled: bool, f: impl FnMut(&Game) -> Action) -> (Game, ObjId, ObjId) {
    let (mut g, m, r) = mount(name, saddled);
    attack(&mut g, &[m], 1);
    let waiting = !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_));
    assert_eq!(waiting, saddled, "{name}: the trigger");
    run(&mut g, f);
    (g, m, r)
}

/// Pays for `Ephemerate` or `Murder` on `c` with what's on the stack still waiting.
fn respond(g: &mut Game, spell: &str, c: ObjId) {
    let (s, n) = (hand(g, 0, spell), g.items.len());
    act(g, Action::Cast(s));
    act(g, Action::Target(Target::Object(c)));
    while g.items.len() > n {
        act(g, Action::PassPriority);
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

// ---- Attacks while saddled ----

#[test]
fn autarch_mammoth_makes_an_elephant_entering_and_attacking_saddled() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Autarch Mammoth");
    cast_with(&mut g, c, first);
    let e = tokens(&g, 0, "Elephant");
    assert_eq!(e.len(), 1);
    assert_eq!(pt(&g, e[0]), (3, 3));
    // Saddle 5: the new Elephant (summoning sick) and another creature together.
    let m = put(&mut g, 0, "Autarch Mammoth");
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = riding(&g, m);
    act(&mut g, Action::ActivateWith(m, n, e[0]));
    assert!(!g.legal_actions().contains(&Action::Yes), "3 power isn't 5");
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert!(g.is_saddled(m) && !g.is_saddled(c));
    attack(&mut g, &[m], 1);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Elephant").len(), 2);
    let (g, ..) = mount_attacks_no_rider("Autarch Mammoth");
    assert!(tokens(&g, 0, "Elephant").is_empty());
}

/// `name` attacking unsaddled: nothing triggers.
fn mount_attacks_no_rider(name: &str) -> (Game, ObjId, ObjId) {
    mount_attacks(name, false, first)
}

#[test]
fn lagorin_puts_counters_on_up_to_two_mounts_or_vehicles() {
    let (mut g, m, r) = mount("Lagorin, Soul of Alacria", true);
    let v = put(&mut g, 0, "Smuggler's Copter");
    let theirs = put(&mut g, 1, "Gilded Ghoda");
    attack(&mut g, &[m], 1);
    let offered = object_targets(&g);
    assert!([m, v, theirs].iter().all(|x| offered.contains(x)) && !offered.contains(&r));
    act(&mut g, Action::Target(Target::Object(v)));
    assert!(!object_targets(&g).contains(&v), "two different targets");
    act(&mut g, Action::Target(Target::Object(m)));
    settle(&mut g);
    assert_eq!(
        (g.obj(m).counters, g.obj(v).counters, g.obj(theirs).counters),
        (1, 1, 0)
    );
    // "Up to two": none is fine.
    let (g, m, _) = mount_attacks("Lagorin, Soul of Alacria", true, no_or_first);
    assert_eq!(g.obj(m).counters, 0);
    mount_attacks_no_rider("Lagorin, Soul of Alacria");
}

#[test]
fn brightfield_glider_grows_and_flies_until_end_of_turn() {
    let (mut g, m, _) = mount_attacks("Brightfield Glider", true, first);
    assert_eq!((pt(&g, m), flies(&g, m)), ((2, 3), true));
    turn_of(&mut g, 1);
    assert_eq!((pt(&g, m), flies(&g, m)), ((1, 1), false));
    let (g, m, _) = mount_attacks_no_rider("Brightfield Glider");
    assert_eq!((pt(&g, m), flies(&g, m)), ((1, 1), false));
}

#[test]
fn gilded_ghoda_makes_a_treasure() {
    let (g, ..) = mount_attacks("Gilded Ghoda", true, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let (g, ..) = mount_attacks_no_rider("Gilded Ghoda");
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn brightfield_mustang_untaps_with_a_counter() {
    let (g, m, _) = mount_attacks("Brightfield Mustang", true, first);
    assert_eq!((g.obj(m).tapped, g.obj(m).counters), (false, 1));
    let (g, m, _) = mount_attacks_no_rider("Brightfield Mustang");
    assert_eq!((g.obj(m).tapped, g.obj(m).counters), (true, 0));
}

#[test]
fn gloryheath_lynx_finds_a_basic_plains() {
    let (mut g, m, _) = mount("Gloryheath Lynx", true);
    let dual = g.add_card(0, cid("Sacred Foundry"), Zone::Library); // a nonbasic Plains
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    attack(&mut g, &[m], 1);
    let h = hand_len(&g, 0);
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(dual)) && !l.contains(&Action::Pick(forest)));
        asked = true;
        l.into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
            .expect("a Plains")
    });
    assert!(asked);
    assert_eq!(hand_len(&g, 0), h + 1);
    let found = *g.players[0].hand.last().unwrap();
    assert_eq!(g.def_of(found).name, "Plains");
    let (g, ..) = mount_attacks_no_rider("Gloryheath Lynx");
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn dracosaur_auxiliary_deals_two_to_any_target_at_2_and_4_seats() {
    for n in [2, 4] {
        for saddled in [true, false] {
            let mut g = multi(n);
            let m = put(&mut g, 0, "Dracosaur Auxiliary");
            let r = put(&mut g, 0, "Alpine Grizzly");
            if saddled {
                ride(&mut g, m, &[r]);
            }
            let mut want = life(&g);
            attack(&mut g, &[m], 1);
            run(&mut g, pick(vec![Target::Player(far(n))]));
            want[far(n)] -= 2 * saddled as i32;
            assert_eq!(life(&g), want, "{n} seats");
        }
    }
}

#[test]
fn bulwark_ox_puts_a_counter_and_shields_creatures_with_counters() {
    let (mut g, m, r) = mount("Bulwark Ox", true);
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[m], 1);
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.obj(bear).counters, g.obj(m).counters), (1, 0));
    act(&mut g, Action::Activate(m, 0));
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    settle(&mut g);
    let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
    assert!(g.keywords(bear).has(k) && !g.keywords(r).has(Keywords::HEXPROOF));
    let (g, m, r) = mount_attacks_no_rider("Bulwark Ox");
    assert_eq!((g.obj(m).counters, g.obj(r).counters), (0, 0));
}

#[test]
fn district_mascot_grows_and_trades_two_counters_for_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "District Mascot");
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(c).counters, pt(&g, c)), (1, (1, 1)));
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "one counter isn't two"
    );
    g.objects[c.0 as usize].since_turn = 0;
    let r = put(&mut g, 0, "Grizzly Bears");
    ride(&mut g, c, &[r]);
    attack(&mut g, &[c], 1);
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 2);
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Object(ring)));
    settle(&mut g);
    assert_eq!(
        (g.obj(ring).zone, g.obj(c).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    // Unsaddled it keeps its one counter.
    let mut g = game2();
    let c = put(&mut g, 0, "District Mascot");
    g.objects[c.0 as usize].counters = 1;
    attack(&mut g, &[c], 1);
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn guardian_sunmare_puts_a_cheap_nonland_permanent_onto_the_battlefield() {
    let (mut g, m, _) = mount("Guardian Sunmare", true);
    assert!(g.def_of(m).ward.is_some());
    let mut lib = |name: &str| g.add_card(0, cid(name), Zone::Library);
    let (bear, ring) = (lib("Grizzly Bears"), lib("Sol Ring"));
    let not = [lib("Murder"), lib("Serra Angel"), lib("Forest")];
    attack(&mut g, &[m], 1);
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(ring)) && l.contains(&Action::No));
        assert!(not.iter().all(|&x| !l.contains(&Action::Pick(x))));
        Action::Pick(bear)
    });
    assert_eq!((g.obj(bear).zone, g.obj(bear).tapped), (Zone::Battlefield, false));
    assert_eq!(g.obj(ring).zone, Zone::Library);
    let (mut g, m, _) = mount("Guardian Sunmare", false);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    attack(&mut g, &[m], 1);
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Library);
}

#[test]
fn guardian_sunmare_asks_what_a_found_aura_enters_attached_to() {
    // CR 303.4f: the player chooses among everything it could enchant.
    let (mut g, m, r) = mount("Guardian Sunmare", true);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let aura = g.add_card(0, cid("Pacifism"), Zone::Library);
    attack(&mut g, &[m], 1);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(aura)) {
            return Action::Pick(aura);
        }
        assert!([m, r, theirs].iter().all(|&x| l.contains(&Action::Pick(x))));
        Action::Pick(theirs)
    });
    assert_eq!(g.obj(aura).zone, Zone::Battlefield);
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(theirs));
}

#[test]
fn alacrian_jaguar_gets_plus_two_until_end_of_turn() {
    let (mut g, m, _) = mount_attacks("Alacrian Jaguar", true, first);
    assert_eq!(pt(&g, m), (6, 6));
    turn_of(&mut g, 1);
    assert_eq!(pt(&g, m), (4, 4));
    let (g, m, _) = mount_attacks_no_rider("Alacrian Jaguar");
    assert_eq!(pt(&g, m), (4, 4));
}

#[test]
fn unswerving_sloth_is_indestructible_and_untaps_your_creatures() {
    let (g, m, r) = mount_attacks("Unswerving Sloth", true, first);
    assert!(g.keywords(m).has(Keywords::INDESTRUCTIBLE) && !g.keywords(r).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.obj(m).tapped && !g.obj(r).tapped);
    let (g, m, _) = mount_attacks_no_rider("Unswerving Sloth");
    assert!(!g.keywords(m).has(Keywords::INDESTRUCTIBLE) && g.obj(m).tapped);
    // Killed in response, it still untaps the others.
    let (mut g, m, r) = mount("Unswerving Sloth", true);
    attack(&mut g, &[m], 1);
    respond(&mut g, "Murder", m);
    assert!(g.obj(m).zone == Zone::Graveyard && g.obj(r).tapped);
    settle(&mut g);
    assert!(!g.obj(r).tapped);
}

#[test]
fn venomsac_lagac_gets_three_toughness_until_end_of_turn() {
    let (mut g, m, _) = mount_attacks("Venomsac Lagac", true, first);
    assert_eq!(pt(&g, m), (2, 4));
    turn_of(&mut g, 1);
    assert_eq!(pt(&g, m), (2, 1));
    let (g, m, _) = mount_attacks_no_rider("Venomsac Lagac");
    assert_eq!(pt(&g, m), (2, 1));
}

#[test]
fn drover_grizzly_gives_your_creatures_trample() {
    let tramples = |g: &Game, c| g.keywords(c).has(Keywords::TRAMPLE);
    let (mut g, m, r) = mount("Drover Grizzly", true);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[m], 1);
    settle(&mut g);
    assert!(tramples(&g, m) && tramples(&g, r) && !tramples(&g, theirs));
    turn_of(&mut g, 1);
    assert!(!tramples(&g, m) && !tramples(&g, r));
    let (g, m, r) = mount_attacks_no_rider("Drover Grizzly");
    assert!(!tramples(&g, m) && !tramples(&g, r));
}

// ---- What "saddled" means (CR 702.171) ----

#[test]
fn saddled_ends_with_the_turn() {
    let (mut g, m, _) = mount("Gilded Ghoda", true);
    turn_of(&mut g, 1);
    assert!(!g.is_saddled(m));
    turn_of(&mut g, 0);
    attack(&mut g, &[m], 1);
    settle(&mut g);
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn saddled_ends_as_the_mount_leaves_the_battlefield() {
    let (mut g, m, _) = mount("Gilded Ghoda", true);
    respond(&mut g, "Ephemerate", m);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert!(!g.is_saddled(m), "it's a new object");
}

#[test]
fn a_mount_blinked_under_its_saddle_ability_isnt_saddled() {
    let mut g = game2();
    let m = put(&mut g, 0, "Gilded Ghoda");
    let r = put(&mut g, 0, "Grizzly Bears");
    ride_waiting(&mut g, m, &[r]);
    assert!(g.obj(r).tapped && !g.is_saddled(m), "not before it resolves");
    respond(&mut g, "Ephemerate", m);
    settle(&mut g);
    assert!(!g.is_saddled(m));
}

#[test]
fn the_trigger_outlives_the_mount() {
    // It's checked as attackers are declared; nothing afterwards stops it.
    let (mut g, m, _) = mount("Gilded Ghoda", true);
    attack(&mut g, &[m], 1);
    respond(&mut g, "Murder", m);
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // "It" is the Mount that attacked: one blinked in response gets nothing (CR 400.7).
    for name in ["Brightfield Mustang", "Alacrian Jaguar", "Brightfield Glider"] {
        let (mut g, m, _) = mount(name, true);
        let was = pt(&g, m);
        attack(&mut g, &[m], 1);
        respond(&mut g, "Ephemerate", m);
        settle(&mut g);
        assert_eq!(
            (g.obj(m).zone, g.obj(m).counters, pt(&g, m)),
            (Zone::Battlefield, 0, was),
            "{name}"
        );
    }
}

#[test]
fn saddle_is_a_sorcery_and_needs_the_power() {
    let mut g = game2();
    let m = put(&mut g, 0, "Venomsac Lagac"); // saddle 2
    let r = put(&mut g, 0, "Grizzly Bears");
    let n = riding(&g, m);
    assert!(g.legal_actions().contains(&Action::ActivateWith(m, n, r)));
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::ActivateWith(m, n, r)));
    let mut g = game2();
    let m = put(&mut g, 0, "Brightfield Glider"); // saddle 3
    let r = put(&mut g, 0, "Grizzly Bears");
    let n = riding(&g, m);
    assert!(!g.legal_actions().contains(&Action::ActivateWith(m, n, r)));
}

// ---- Effects that saddle a Mount or animate a Vehicle ----

#[test]
fn kolodin_saddles_entering_mounts_and_animates_entering_vehicles() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kolodin, Triumph Caster");
    let (m, v) = (
        hand(&mut g, 0, "Gilded Ghoda"),
        hand(&mut g, 0, "Smuggler's Copter"),
    );
    cast_with(&mut g, m, first);
    cast_with(&mut g, v, first);
    assert!(g.is_saddled(m) && !g.is_saddled(v) && !g.is_saddled(k));
    let t = g.types_of(v);
    assert!(t.creature && t.artifact);
    assert_eq!(pt(&g, v), (3, 3));
    let haste = |g: &Game, c| g.keywords(c).has(Keywords::HASTE);
    assert!(haste(&g, m) && haste(&g, v) && !haste(&g, k));
    // Both attack the turn they entered; the Mount attacks saddled.
    attack(&mut g, &[m, v], 1);
    run(&mut g, no_or_first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    turn_of(&mut g, 1);
    assert!(!g.is_saddled(m) && !g.types_of(v).creature && g.types_of(v).artifact);
    // Not an opponent's.
    let o = hand(&mut g, 1, "Gilded Ghoda");
    cast_with(&mut g, o, first);
    assert!(!g.is_saddled(o) && !haste(&g, o));
}

#[test]
fn guidelight_matrix_saddles_a_mount_or_animates_a_vehicle() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Guidelight Matrix");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h, "drew a card");
    let (m, v) = (
        put(&mut g, 0, "Gilded Ghoda"),
        put(&mut g, 0, "Cultivator's Caravan"),
    );
    let theirs = put(&mut g, 1, "Gilded Ghoda");
    act(&mut g, Action::Activate(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&m) && !offered.contains(&v) && !offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(m)]));
    assert!(g.is_saddled(m) && g.obj(c).tapped);
    untap(&mut g, c);
    // The Vehicle's at instant speed, the Mount's not.
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
    act(&mut g, Action::Activate(c, 1));
    assert_eq!(object_targets(&g), vec![v]);
    run(&mut g, pick(vec![Target::Object(v)]));
    assert!(g.types_of(v).creature && g.types_of(v).artifact);
    assert_eq!(pt(&g, v), (5, 5));
    untap(&mut g, v); // its own mana may have paid
    attack(&mut g, &[m, v], 1);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    turn_of(&mut g, 1);
    assert!(!g.types_of(v).creature);
}

#[test]
fn a_mount_saddled_by_an_effect_has_no_riders() {
    let mut g = game2();
    let c = put(&mut g, 0, "Guidelight Matrix");
    let m = put(&mut g, 0, "The Gitrog, Ravenous Ride");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(m)]));
    assert!(g.is_saddled(m));
    assert!(!g.saddled.iter().any(|e| e.0 == m), "nothing saddled it");
}

#[test]
fn alacrian_armory_saddles_or_animates_at_combat() {
    let setup = || {
        let mut g = game2();
        put(&mut g, 0, "Alacrian Armory");
        let m = put(&mut g, 0, "Gilded Ghoda");
        let v = put(&mut g, 0, "Cultivator's Caravan");
        let theirs = put(&mut g, 1, "Gilded Ghoda");
        assert_eq!((pt(&g, m), pt(&g, theirs)), ((2, 3), (2, 2)));
        assert!(g.keywords(m).has(Keywords::VIGILANCE) && !g.keywords(theirs).has(Keywords::VIGILANCE));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        let offered = object_targets(&g);
        assert!(offered.contains(&m) && offered.contains(&v) && !offered.contains(&theirs));
        (g, m, v)
    };
    let (mut g, m, v) = setup();
    act(&mut g, Action::Target(Target::Object(m)));
    settle(&mut g);
    assert!(g.is_saddled(m) && !g.types_of(v).creature);
    attack(&mut g, &[m], 1);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(!g.obj(m).tapped, "vigilance");
    let (mut g, m, v) = setup();
    act(&mut g, Action::Target(Target::Object(v)));
    settle(&mut g);
    assert!(!g.is_saddled(m) && !g.is_saddled(v) && g.types_of(v).creature);
    assert_eq!(pt(&g, v), (5, 6), "a creature you control now");
    let (mut g, m, v) = setup();
    act(&mut g, Action::No); // "up to one"
    settle(&mut g);
    assert!(!g.is_saddled(m) && !g.types_of(v).creature);
}

// ---- Riders ----

#[test]
fn interface_ace_rides_with_its_toughness_and_untaps_once_each_turn() {
    let mut g = game2();
    let ace = put(&mut g, 0, "Interface Ace"); // 0/4
    let sloth = put(&mut g, 0, "Unswerving Sloth"); // saddle 4
    let ghoda = put(&mut g, 0, "Gilded Ghoda"); // saddle 1
    ride(&mut g, sloth, &[ace]);
    assert!(g.is_saddled(sloth) && !g.obj(ace).tapped, "untapped");
    ride(&mut g, ghoda, &[ace]);
    assert!(g.is_saddled(ghoda) && g.obj(ace).tapped, "only once each turn");
    // Not on another player's turn; there it still crews with its toughness.
    let v = put(&mut g, 0, "Cultivator's Caravan"); // crew 3
    turn_of(&mut g, 1);
    untap(&mut g, ace);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    ride(&mut g, v, &[ace]);
    assert!(g.types_of(v).creature && g.obj(ace).tapped);
    // On your next turn it triggers again.
    turn_of(&mut g, 0);
    assert!(!g.obj(ace).tapped);
    ride(&mut g, ghoda, &[ace]);
    assert!(!g.obj(ace).tapped);
}

#[test]
fn canyon_vaulter_gives_what_it_rides_flying() {
    let mut g = game2();
    let c = put(&mut g, 0, "Canyon Vaulter");
    let m = put(&mut g, 0, "Brightfield Mustang");
    let v = put(&mut g, 0, "Cultivator's Caravan"); // crew 3
    ride_waiting(&mut g, m, &[c]);
    assert_eq!(g.items.len(), 2, "its trigger, above the saddle ability");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert!(flies(&g, m) && !g.is_saddled(m), "the trigger resolves first");
    settle(&mut g);
    assert!(g.is_saddled(m));
    untap(&mut g, c);
    ride(&mut g, v, &[c]);
    assert!(g.types_of(v).creature && flies(&g, v) && !flies(&g, c));
    turn_of(&mut g, 1);
    assert!(!flies(&g, m) && !flies(&g, v));
    // Outside its controller's main phase it doesn't trigger, on their turn or another's.
    turn_of(&mut g, 0);
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    ride(&mut g, v, &[c]);
    assert!(g.types_of(v).creature && !flies(&g, v));
    turn_of(&mut g, 1);
    untap(&mut g, c);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::Main1);
    ride(&mut g, v, &[c]);
    assert!(g.types_of(v).creature && !flies(&g, v), "not your main phase");
}

#[test]
fn reckless_velocitaur_pumps_what_it_rides() {
    let mut g = game2();
    let c = put(&mut g, 0, "Reckless Velocitaur");
    let v = put(&mut g, 0, "Cultivator's Caravan");
    ride(&mut g, v, &[c]);
    assert_eq!(pt(&g, v), (7, 5));
    assert!(g.keywords(v).has(Keywords::TRAMPLE));
    turn_of(&mut g, 1);
    assert_eq!(pt(&g, v), (5, 5));
    assert!(!g.keywords(v).has(Keywords::TRAMPLE));
}

#[test]
fn a_second_rider_that_triggers_can_ride_along() {
    // "Tap any number of": one rider is enough, but another may ride for its trigger.
    let setup = || {
        let mut g = game2();
        let a = put(&mut g, 0, "Reckless Velocitaur");
        let b = put(&mut g, 0, "Reckless Velocitaur");
        let m = put(&mut g, 0, "Gilded Ghoda"); // 2/2, saddle 1
        let n = riding(&g, m);
        act(&mut g, Action::ActivateWith(m, n, a));
        let l = g.legal_actions();
        for x in [Action::Pick(b), Action::Yes, Action::No] {
            assert!(l.contains(&x), "{x:?} in {l:?}");
        }
        (g, a, b, m)
    };
    let (mut g, a, b, m) = setup();
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((pt(&g, m), g.is_saddled(m)), ((6, 2), true));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    let (mut g, a, b, m) = setup();
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((pt(&g, m), g.is_saddled(m)), ((4, 2), true));
    assert!(g.obj(a).tapped && !g.obj(b).tapped);
    let (mut g, a, b, m) = setup();
    act(&mut g, Action::No); // not saddled after all
    settle(&mut g);
    assert_eq!((pt(&g, m), g.is_saddled(m)), ((2, 2), false));
    assert!(!g.obj(a).tapped && !g.obj(b).tapped);
}

#[test]
fn cloudspire_captain_pumps_mounts_and_vehicles_once_and_rides_with_two_more() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cloudspire Captain"); // 2/3
    let m = put(&mut g, 0, "Unswerving Sloth"); // 5/5, saddle 4
    let v = put(&mut g, 0, "Cultivator's Caravan");
    let theirs = put(&mut g, 1, "Gilded Ghoda");
    assert_eq!((pt(&g, c), pt(&g, m), pt(&g, theirs)), ((2, 3), (6, 6), (2, 2)));
    ride(&mut g, m, &[c]);
    assert!(g.is_saddled(m), "2 power saddles as 4");
    untap(&mut g, c);
    ride(&mut g, v, &[c]);
    assert_eq!(pt(&g, v), (6, 6));
    // Something that's both a Mount and a Vehicle gets it once.
    g.objects[v.0 as usize].extra_subtypes.push("Mount");
    assert!(g.has_subtype(v, "Mount") && g.has_subtype(v, "Vehicle"));
    assert_eq!(pt(&g, v), (6, 6));
}

// ---- The hooks and existing cards ----

/// A game of random existing cards (none of this lane's) played by a seeded picker, with this
/// lane's gate as it is (`on` false) or forced open; what was offered and done at each step.
fn played(n: usize, seed: u64, on: bool) -> Vec<String> {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W3_C_O_SCRIPTED;
    let cards: Vec<usize> = (0..pool.defs.len())
        .filter(|&i| pool.supported[i] && !pool.defs[i].token && !mine.contains(&pool.defs[i].name.as_str()))
        .collect();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(cid);
    let mut x = seed;
    let mut roll = |k: usize| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) as usize % k
    };
    let decks: Vec<Vec<usize>> = (0..n)
        .map(|_| {
            (0..99)
                .map(|i| {
                    if i % 5 < 2 {
                        lands[roll(5)]
                    } else {
                        cards[roll(cards.len())]
                    }
                })
                .collect()
        })
        .collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let cmd = vec![vec![cid("Bello, Bard of the Brambles")]; n];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(pool.defs.clone(), &decks, &cmd, options, seed, 0);
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            put(&mut g, p, land);
            put(&mut g, p, land);
        }
    }
    assert!(!g.w3co.on, "no existing card opens the gate");
    g.w3co.on = on;
    let mut log = Vec::new();
    while !g.is_over() && log.len() < 700 {
        let l = g.legal_actions();
        // Rather act than pass, or the game is all passing.
        let mut a = l[roll(l.len())];
        if a == Action::PassPriority {
            a = l[roll(l.len())];
        }
        log.push(format!("{:?} {:?} {l:?} {a:?} {:?}", g.pending, g.step, life(&g)));
        if g.apply(a).is_err() {
            log.push("refused".into()); // an unpayable announcement, rolled back
        }
    }
    log
}

#[test]
fn existing_cards_play_the_same_with_the_hooks_on() {
    for n in [2, 4] {
        for seed in 1..=6 {
            let (off, on) = (played(n, seed, false), played(n, seed, true));
            assert!(off.len() > 100, "{n} seats, seed {seed}: {}", off.len());
            for (i, (a, b)) in off.iter().zip(&on).enumerate() {
                assert_eq!(a, b, "{n} seats, seed {seed}, step {i}");
            }
            assert_eq!(off.len(), on.len());
        }
    }
}

#[test]
fn existing_mounts_and_vehicles_ride_the_same_with_the_hooks_on() {
    // Every hook on existing cards: entering, saddling with one and two riders, crewing (the Pilot
    // bonus too), attacking saddled, The Gitrog's riders.
    let log = |on: bool| {
        let mut g = game2();
        assert!(!g.w3co.on);
        g.w3co.on = on;
        let mut log = Vec::new();
        let m = put(&mut g, 0, "The Gitrog, Ravenous Ride"); // saddle 1
        let v = put(&mut g, 0, "Cultivator's Caravan"); // crew 3
        let copter = hand(&mut g, 0, "Smuggler's Copter"); // crew 1
        let [bear, lions, big] =
            ["Grizzly Bears", "Savannah Lions", "Alpine Grizzly"].map(|n| put(&mut g, 0, n));
        let defs = &set("CMD").unwrap().defs;
        let pilot = defs
            .iter()
            .position(|d| d.zones.crews_as_power_plus == 2 && d.token);
        let pilot = g.add_card(0, pilot.expect("the Pilot token"), Zone::Battlefield);
        let riders = [bear, lions, pilot, big];
        cast_with(&mut g, copter, first);
        untap(&mut g, v); // its own mana may have paid
        let n = riding(&g, m);
        log.push(format!("{:?}", g.legal_actions()));
        act(&mut g, Action::ActivateWith(m, n, riders[0])); // enough alone: not asked for more
        log.push(format!("{:?} {:?} {:?}", g.pending, g.decision, g.items));
        settle(&mut g);
        for (what, who) in [(v, &riders[1..3]), (copter, &riders[3..4])] {
            let n = riding(&g, what);
            act(&mut g, Action::ActivateWith(what, n, who[0]));
            log.push(format!(
                "{:?} {:?} {:?}",
                g.pending,
                g.decision,
                g.legal_actions()
            ));
            if matches!(g.pending, Pending::Decide(_)) {
                act(&mut g, Action::Pick(who[1]));
                act(&mut g, Action::Yes);
            }
            settle(&mut g);
        }
        attack(&mut g, &[m, v], 1);
        log.push(format!("{:?} {:?} {:?}", g.pending, g.items, g.triggered));
        for _ in 0..80 {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                _ => first(&g),
            };
            log.push(format!(
                "{:?} {:?} {:?} {:?}",
                g.pending,
                g.step,
                g.legal_actions(),
                life(&g)
            ));
            act(&mut g, a);
        }
        log.push(format!("{:?} {:?}", g.saddled, g.crewed));
        log
    };
    assert_eq!(log(false), log(true));
}

#[test]
fn only_this_lanes_cards_open_its_gate() {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W3_C_O_SCRIPTED;
    let mut g = game_with(2, 0);
    for i in (0..pool.defs.len()).filter(|&i| !mine.contains(&pool.defs[i].name.as_str())) {
        g.add_card(0, i, Zone::Library);
    }
    assert!(!g.w3co.on);
    g.add_card(0, cid(mine[0]), Zone::Library);
    assert!(g.w3co.on);
}
