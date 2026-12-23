//! Cards push 4, core lane trek: the last Star Trek and Reality Fracture cards. Scripts in
//! src/scripts/w4_c_trek.rs. Helpers copied from tests/w3_c_h.rs.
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
use bolt_core::{Color, ManaSource, W4cTrekAsk as Ask};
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
            // A goaded creature has to attack.
            Pending::DeclareAttackers(_) if !can(g, Action::FinishAttacks) => first(g),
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The lane's question being asked.
fn asked(g: &Game) -> Option<Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cTrekPick(a),
            ..
        }) => Some(a),
        _ => None,
    }
}

/// Answers the lane's questions from the list, each entry once and in order; the first legal action
/// to anything else. A question that isn't next in the list, or an illegal answer, fails.
fn answers(list: Vec<(Ask, Action)>) -> impl FnMut(&Game) -> Action {
    let mut left = list.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        let Some(q) = asked(g) else { return l[0] };
        let (want, a) = left.next().unwrap_or_else(|| panic!("not expected: {q:?} {l:?}"));
        assert_eq!(q, want);
        assert!(l.contains(&a), "{a:?} isn't among {l:?}");
        a
    }
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let library = &mut g.players[p].library;
    library.retain(|&x| x != id);
    library.push(id);
    id
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tap_lands(g: &mut Game, p: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, p, land) {
            g.objects[id.0 as usize].tapped = true;
        }
    }
}

fn attach(g: &mut Game, equipment: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[equipment.0 as usize].attached_to = Some((to, zcc));
}

/// To the active player's attack declaration.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The seats `c` may attack now.
fn may_attack(g: &Game, c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn every_lane_w4_c_trek_card_is_supported() {
    // Parked:
    // Lieutenant Nyota Uhura: [needs:zone-cast] cast one of an opponent's exiled cards free, an
    // Adventure's or Omen's instant or sorcery half included, with the rest going to that library
    // Optimization Annex: [needs:counters] `kind_counters` doesn't say which kind it counts, so
    // charge counters can't be told from others (taken by lane counters2)
    // Ambulatory Reactor: [needs:cost] an artifact creature with a mana ability of its own (Myr
    // Convert pays life, Goldhound is sacrificed, Codsworth's mana is restricted) must have both,
    // and a payment source is one ability or the other: needs granted activated abilities
    // Waiting for a merge, still claimed: Valorous Stance (p11), Pavel Chekov, First Posting
    // (replace), Gift of Perfection (control, asl), Chronomantic Escape (restrict), U.S.S.
    // Stargazer, Here and There (tokens, addcost), Ginger, Queen of Sweets (restrict, tokens)
    for name in bolt_cards::scripts::W4_C_TREK_SCRIPTED {
        supported(name);
    }
}

// ---- cards on existing pieces ----

#[test]
fn deliver_from_chaos_makes_borgs_for_the_exiled_permanents_mana_value() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let dragon = put(&mut g, 1, "Shivan Dragon");
        zap(&mut g, "Deliver from Chaos", dragon, first);
        assert_eq!(zone(&g, dragon), Zone::Exile);
        let borgs = tokens(&g, 0, "Borg");
        assert_eq!(borgs.len(), 6);
        assert!(borgs.iter().all(|&b| g.types_of(b).artifact && g.power(b) == 1));
        let land = named(&g, 1, "Forest")[0];
        let spell = hand(&mut g, 0, "Deliver from Chaos");
        put(&mut g, 1, "Sol Ring");
        untap_basics(&mut g);
        act(&mut g, Action::Cast(spell));
        assert!(!object_targets(&g).contains(&land));
    }
}

#[test]
fn kes_draws_for_her_counters_and_goes_at_nine() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let kes = put(&mut g, 0, "Kes, Evolving Telepath");
        g.objects[kes.0 as usize].time_counters = 1;
        drive(&mut g, Step::End, first);
        assert_eq!(g.obj(kes).time_counters, 2);
        assert_eq!((g.players[0].hand.len(), zone(&g, kes)), (2, Zone::Battlefield));

        let mut g = multi(seats);
        let kes = put(&mut g, 0, "Kes, Evolving Telepath");
        g.objects[kes.0 as usize].time_counters = 8;
        drive(&mut g, Step::End, first);
        assert_eq!((g.players[0].hand.len(), zone(&g, kes)), (9, Zone::Graveyard));
    }
}

#[test]
fn kes_gone_in_response_draws_for_the_counters_she_had() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let kes = put(&mut g, 0, "Kes, Evolving Telepath");
        g.objects[kes.0 as usize].time_counters = 3;
        let swords = hand(&mut g, 0, "Swords to Plowshares");
        advance(&mut g, |g| {
            g.step == Step::End && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(swords));
        run(&mut g, pick(vec![obj(kes)]));
        assert_eq!(zone(&g, kes), Zone::Exile);
        assert_eq!(
            g.players[0].hand.len(),
            3,
            "CR 608.2h: no counter was put, three were there"
        );
    }
}

fn copy_of(of: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    }
}

#[test]
fn clone_master_is_as_big_as_your_different_lands() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let akroma = put(&mut g, 0, "Akroma, Angel of Wrath");
        let c = cast(&mut g, "Colossal Clone Master", copy_of(akroma));
        assert_eq!((g.power(c), g.toughness(c)), (5, 5), "five basic land names");
        assert!(g.keywords(c).has(Keywords::FLYING) && !g.types_of(c).legendary);
        assert_eq!(zone(&g, akroma), Zone::Battlefield, "no legend rule");
        put(&mut g, 0, "Darksteel Citadel");
        assert_eq!((g.power(c), g.toughness(c)), (6, 6));
        put(&mut g, 0, "Darksteel Citadel");
        assert_eq!(g.power(c), 6, "a name counts once");
    }
}

#[test]
fn clone_master_doesnt_copy_another_cards_star() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        graveyard(&mut g, 1, "Sol Ring");
        graveyard(&mut g, 1, "Lightning Bolt");
        let goyf = put(&mut g, 1, "Tarmogoyf");
        assert_eq!((g.power(goyf), g.toughness(goyf)), (2, 3));
        let c = cast(&mut g, "Colossal Clone Master", copy_of(goyf));
        assert_eq!((g.power(c), g.toughness(c)), (5, 5), "CR 707.9d");
    }
}

/// The same for a "*" over a printed toughness or beside a printed power, and for "1+*" (CR 707.9d).
#[test]
fn clone_master_drops_only_what_counts_a_star() {
    for n in [2, 4] {
        for (name, power, toughness) in [
            ("Adeline, Resplendent Cathar", 1, 4),
            ("Wintermoor Commander", 2, 1),
            ("Lhurgoyf", 1, 2),
            ("Nighthawk Scavenger", 2, 3),
            ("Crackling Drake", 0, 4),
        ] {
            let mut g = multi(n);
            graveyard(&mut g, n - 1, "Savannah Lions");
            let of = put(&mut g, 0, name);
            assert_eq!((g.power(of), g.toughness(of)), (power, toughness), "{name}");
            let c = cast(&mut g, "Colossal Clone Master", copy_of(of));
            assert_eq!(g.def_of(c).name, name);
            assert_eq!((g.power(c), g.toughness(c)), (5, 5), "{n} seats: {name}");
        }
    }
}

/// "Gets +1/+1 for each ..." isn't characteristic-defining: the copy has it on top.
#[test]
fn clone_master_keeps_a_bonus_that_counts() {
    for n in [2, 4] {
        // A 0/0 Construct: "This token gets +1/+1 for each artifact you control."
        let mut g = multi(n);
        cast(&mut g, "Urza, Lord High Artificer", first);
        let construct = tokens(&g, 0, "Construct")[0];
        assert_eq!(g.power(construct), 1);
        let c = cast(&mut g, "Colossal Clone Master", copy_of(construct));
        assert_eq!((g.power(c), g.toughness(c)), (7, 7), "{n} seats: two artifacts");
        assert_eq!((g.power(construct), g.toughness(construct)), (2, 2));
        // "This creature gets +1/+1 for each poison counter your opponents have."
        let mut g = multi(n);
        g.players[n - 1].poison = 3;
        let fiend = put(&mut g, 0, "Mycosynth Fiend");
        let c = cast(&mut g, "Colossal Clone Master", copy_of(fiend));
        assert_eq!((g.power(c), g.toughness(c)), (8, 8), "{n} seats");
        // "This creature gets +1/+1 for each creature card in your graveyard."
        let mut g = multi(n);
        graveyard(&mut g, 0, "Savannah Lions");
        let artisan = put(&mut g, 0, "Fiend Artisan");
        let c = cast(&mut g, "Colossal Clone Master", copy_of(artisan));
        assert_eq!((g.power(c), g.toughness(c)), (6, 6), "{n} seats");
    }
}

/// Live cards whose copies have a set power and toughness use the same helper.
#[test]
fn applied_geometrys_fractal_is_a_0_0_whatever_it_copies() {
    for n in [2, 4] {
        for (name, bonus) in [("Haughty Djinn", 0), ("Mycosynth Fiend", 3)] {
            let mut g = multi(n);
            g.players[n - 1].poison = 3;
            graveyard(&mut g, 0, "Lightning Bolt"); // the Djinn's power counts it
            let of = put(&mut g, 0, name);
            zap(&mut g, "Applied Geometry", of, first);
            let t = tokens(&g, 0, name)[0];
            assert_eq!(
                (g.power(t), g.toughness(t)),
                (6 + bonus, 6 + bonus),
                "{n} seats: {name}"
            );
        }
    }
}

#[test]
fn beacon_adds_a_mana_for_each_opponent_attacked_at_four_seats() {
    let mut g = multi(4);
    let beacon = put(&mut g, 0, "The Beacon of Kahless");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Bear Cub"));
    let c = put(&mut g, 0, "Savannah Lions");
    combat(&mut g, &[(a, 2), (b, 2), (c, 3)], first);
    let red = |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(3)) {
            Action::Mode(3)
        } else {
            l[0]
        }
    };
    activate(&mut g, beacon, 0, red);
    assert_eq!(g.players[0].pool, vec![ManaSource::of(&[Color::Red]); 2]);
    assert!(g.obj(beacon).tapped);
}

#[test]
fn beacon_adds_one_mana_at_two_seats() {
    let mut g = multi(2);
    let beacon = put(&mut g, 0, "The Beacon of Kahless");
    let who = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Bear Cub")];
    combat(&mut g, &[(who[0], 1), (who[1], 1)], first);
    activate(&mut g, beacon, 0, |g| {
        if can(g, Action::Mode(3)) {
            Action::Mode(3)
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].pool, vec![ManaSource::of(&[Color::Red]); 1]);
}

#[test]
fn kor_trades_another_creature_for_a_card_and_two_two() {
    for seats in [2, 4] {
        for sacrifice in [true, false] {
            let mut g = multi(seats);
            let kor = put(&mut g, 0, "Kor, Cause of Vengeance");
            let elf = put(&mut g, 0, "Elvish Warrior");
            let bear = put(&mut g, 0, "Grizzly Bears");
            let lions = put(&mut g, 0, "Savannah Lions");
            attack(&mut g, &[(kor, 1)], |g| {
                let l = g.legal_actions();
                assert!(!l.contains(&Action::Pick(kor)), "another creature");
                if sacrifice {
                    Action::Pick(bear)
                } else {
                    Action::No
                }
            });
            let n = i32::from(sacrifice);
            assert_eq!(g.players[0].hand.len(), n as usize);
            assert_eq!(zone(&g, bear) == Zone::Graveyard, sacrifice);
            assert_eq!((g.power(kor), g.power(elf)), (4 + 2 * n, 2 + 2 * n));
            assert_eq!(g.power(lions), 2);
        }
    }
}

#[test]
fn conquest_mission_makes_two_from_the_sixth_counter_on() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let mission = put(&mut g, 0, "Conquest Mission");
        g.objects[mission.0 as usize].quest = 4;
        cast(&mut g, "Sol Ring", first);
        assert_eq!((g.obj(mission).quest, tokens(&g, 0, "Borg").len()), (5, 1));
        cast(&mut g, "Memnite", first);
        assert_eq!((g.obj(mission).quest, tokens(&g, 0, "Borg").len()), (6, 3));
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(g.obj(mission).quest, 6);
    }
}

#[test]
fn supplementation_node_grows_artifact_creatures_that_hit_a_player() {
    let mut g = multi(4);
    let node = put(&mut g, 0, "Supplementation Node");
    let (memnite, bear) = (put(&mut g, 0, "Memnite"), put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 2, "Memnite");
    combat(&mut g, &[(node, 3), (memnite, 2), (bear, 2)], first);
    let n = |x| g.obj(x).counters;
    assert_eq!((n(node), n(memnite), n(bear), n(theirs)), (1, 1, 0, 0));
    assert_eq!(life(&g), [40, 40, 37, 38]);
}

#[test]
fn supplementation_node_at_two_seats() {
    let mut g = multi(2);
    let node = put(&mut g, 0, "Supplementation Node");
    let (memnite, bear) = (put(&mut g, 0, "Memnite"), put(&mut g, 0, "Grizzly Bears"));
    combat(&mut g, &[(node, 1), (memnite, 1), (bear, 1)], first);
    let n = |x| g.obj(x).counters;
    assert_eq!((n(node), n(memnite), n(bear)), (1, 1, 0));
    assert_eq!(life(&g), [40, 35]);
}

#[test]
fn spot_makes_food_for_legends_and_spends_it_on_artifacts() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let spot = cast(&mut g, "Spot, Felis catus", first);
        assert_eq!(tokens(&g, 0, "Food").len(), 1);
        cast(&mut g, "Sundial, Dawn Tyrant", first);
        assert_eq!(tokens(&g, 0, "Food").len(), 2);
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(tokens(&g, 0, "Food").len(), 2);
        let ring = put(&mut g, 1, "Sol Ring");
        untap_basics(&mut g);
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == spot))
            .expect("Spot's ability");
        act(&mut g, a);
        run(&mut g, pick(vec![obj(ring)]));
        assert_eq!(
            (zone(&g, ring), tokens(&g, 0, "Food").len()),
            (Zone::Graveyard, 1)
        );
    }
}

// ---- discarding ----

#[test]
fn thirst_for_knowledge_takes_one_artifact_or_two_cards() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let (memnite, bear) = (hand(&mut g, 0, "Memnite"), hand(&mut g, 0, "Grizzly Bears"));
        let list = vec![(Ask::DiscardUnlessArtifact, Action::Discard(memnite))];
        cast(&mut g, "Thirst for Knowledge", answers(list));
        assert_eq!(zone(&g, memnite), Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), 4);

        let lions = hand(&mut g, 0, "Savannah Lions");
        let list = vec![
            (Ask::DiscardUnlessArtifact, Action::Discard(bear)),
            (Ask::Discard, Action::Discard(lions)),
        ];
        cast(&mut g, "Thirst for Knowledge", answers(list));
        assert_eq!(
            (zone(&g, bear), zone(&g, lions)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(g.players[0].hand.len(), 4 + 1 + 3 - 2);
    }
}

#[test]
fn seven_of_nine_charges_an_artifact_when_a_nonland_card_is_discarded() {
    for seats in [2, 4] {
        for (name, charged) in [("Grizzly Bears", 2), ("Forest", 0)] {
            let mut g = multi(seats);
            let seven = put(&mut g, 0, "Seven of Nine, Tertiary Adjunct");
            let ship = put(&mut g, 0, "Starship Enterprise");
            let card = hand(&mut g, 0, name);
            act(&mut g, Action::Activate(seven, 0));
            run(&mut g, |g| match asked(g) {
                Some(q) => {
                    assert_eq!(q, Ask::Discard);
                    Action::Discard(card)
                }
                None => {
                    let to = Action::Target(obj(ship));
                    assert!(g.legal_actions().contains(&to));
                    to
                }
            });
            assert_eq!((zone(&g, card), g.players[0].hand.len()), (Zone::Graveyard, 1));
            assert_eq!(g.obj(ship).kind_counters, charged, "{name}");
        }
    }
}

#[test]
fn occult_epiphany_makes_a_spirit_for_each_type_discarded() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let (a, b) = (hand(&mut g, 0, "Memnite"), hand(&mut g, 0, "Lightning Bolt"));
        let spell = hand(&mut g, 0, "Occult Epiphany");
        act(&mut g, Action::CastX(spell, 2));
        let list = vec![
            (Ask::Discard, Action::Discard(a)),
            (Ask::Discard, Action::Discard(b)),
        ];
        run(&mut g, answers(list));
        let made = tokens(&g, 0, "Spirit");
        assert_eq!(made.len(), 3, "artifact, creature, instant");
        assert!(made
            .iter()
            .all(|&t| g.power(t) == 1 && g.keywords(t).has(Keywords::FLYING)));
        assert!(made
            .iter()
            .all(|&t| g.colors_of(t) == [true, false, false, false, false]));
        assert_eq!(g.players[0].hand.len(), 2);

        let spell = hand(&mut g, 0, "Occult Epiphany");
        untap_basics(&mut g);
        act(&mut g, Action::CastX(spell, 0));
        run(&mut g, answers(vec![]));
        assert_eq!(tokens(&g, 0, "Spirit").len(), 3, "X is 0");
    }
}

// ---- counters ----

#[test]
fn kehleyrs_parley_counts_every_players_nonland_card_at_four_seats() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Ambassador K'Ehleyr");
    let mine = top(&mut g, 0, "Grizzly Bears");
    let theirs = top(&mut g, 2, "Shivan Dragon");
    let before = hands(&g);
    drive(&mut g, Step::BeginCombat, first);
    assert_eq!(g.obj(k).counters, 2);
    let after: Vec<usize> = before.iter().map(|n| n + 1).collect();
    assert_eq!(hands(&g), after);
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Hand, Zone::Hand));
}

#[test]
fn kehleyrs_parley_at_two_seats() {
    let mut g = multi(2);
    let k = put(&mut g, 0, "Ambassador K'Ehleyr");
    top(&mut g, 0, "Grizzly Bears"); // seat 1's top card is a Plains
    let before = hands(&g);
    drive(&mut g, Step::BeginCombat, first);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!(hands(&g), [before[0] + 1, before[1] + 1]);
}

#[test]
fn belanna_draws_a_revealed_artifact_or_grows() {
    for seats in [2, 4] {
        for (card, reveal, drew) in [
            ("Sol Ring", true, true),
            ("Sol Ring", false, false),
            ("Plains", true, false),
        ] {
            let mut g = multi(seats);
            let b = put(&mut g, 0, "B'Elanna Torres, Scrapper");
            for _ in 0..3 {
                top(&mut g, 0, card);
            }
            let answer = if reveal { Action::Yes } else { Action::No };
            activate(&mut g, b, 0, answers(vec![(Ask::RevealTop, answer)]));
            assert_eq!(g.players[0].hand.len(), usize::from(drew), "{card} {reveal}");
            assert_eq!(g.obj(b).counters, if drew { 0 } else { 2 }, "{card} {reveal}");
        }
    }
}

#[test]
fn guinan_grows_new_creatures_and_draws_for_two_counters() {
    for seats in [2, 4] {
        for new in [1, 2] {
            let mut g = multi(seats);
            let guinan = put(&mut g, 0, "Guinan, Ancient Advisor");
            let old = put(&mut g, 0, "Savannah Lions");
            g.objects[old.0 as usize].entered_turn = 1;
            g.objects[guinan.0 as usize].entered_turn = 1;
            let fresh: Vec<ObjId> = (0..new).map(|_| cast(&mut g, "Grizzly Bears", first)).collect();
            activate(&mut g, guinan, 0, first);
            assert!(fresh.iter().all(|&x| g.obj(x).counters == 1));
            assert_eq!((g.obj(old).counters, g.obj(guinan).counters), (0, 0));
            assert_eq!(g.players[0].hand.len(), usize::from(new == 2));
        }
    }
}

#[test]
fn martok_grows_a_creature_for_each_opponent_attacked() {
    for (seats, targets) in [(vec![2, 3], 2), (vec![2, 2], 1), (vec![1, 2, 3], 3)] {
        let mut g = multi(4);
        let martok = put(&mut g, 0, "Martok, Hero of the Empire");
        let who: Vec<(ObjId, usize)> = seats
            .iter()
            .map(|&q| (put(&mut g, 0, "Grizzly Bears"), q))
            .collect();
        attack(&mut g, &who, |g| {
            let l = g.legal_actions();
            let target = l.iter().find(|a| matches!(a, Action::Target(_)));
            target.copied().unwrap_or(l[0])
        });
        let all: Vec<ObjId> = who.iter().map(|w| w.0).chain([martok]).collect();
        let grown = all.iter().filter(|&&x| g.obj(x).counters == 1).count();
        assert_eq!(grown, targets, "{seats:?}");
        assert_eq!(
            all.iter().map(|&x| g.obj(x).counters).sum::<i32>(),
            targets as i32
        );
    }
    let mut g = game2();
    let martok = put(&mut g, 0, "Martok, Hero of the Empire");
    attack(&mut g, &[(martok, 1)], pick(vec![obj(martok)]));
    assert_eq!(g.obj(martok).counters, 1);
}

// ---- mana ----

/// Seat 0's commander, cast onto the battlefield.
fn commander(g: &mut Game) -> ObjId {
    let c = g.commanders[0].expect("a commander");
    act(g, Action::Cast(c));
    settle(g);
    assert_eq!(zone(g, c), Zone::Battlefield);
    c
}

#[test]
fn command_chair_counts_your_greatest_commander() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let chair = cast(&mut g, "Command Chair", first);
        assert!(g.obj(chair).tapped);
        g.objects[chair.0 as usize].tapped = false;
        let green = |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(4)) {
                Action::Mode(4)
            } else {
                l[0]
            }
        };
        activate(&mut g, chair, 0, green);
        assert!(g.players[0].pool.is_empty(), "no commander on the battlefield");
        untap_basics(&mut g);
        let c = commander(&mut g);
        let mv = g.def_of(c).cost.mana_value() as usize;
        g.players[0].pool.clear();
        g.objects[chair.0 as usize].tapped = false;
        activate(&mut g, chair, 0, green);
        assert_eq!(g.players[0].pool, vec![ManaSource::of(&[Color::Green]); mv]);
    }
}

#[test]
fn queens_diamond_pays_only_for_your_commander() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let diamond = put(&mut g, 0, "Queen's Diamond");
        g.objects[diamond.0 as usize].kind_counters = 3;
        tap_lands(&mut g, 0);
        let forest = named(&g, 0, "Forest")[0];
        g.objects[forest.0 as usize].tapped = false;
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let bello = g.commanders[0].unwrap();
        assert!(!can(&g, Action::Cast(bello)));
        activate(
            &mut g,
            diamond,
            0,
            answers(vec![(Ask::ManaColor, Action::Mode(3))]),
        );
        assert!(g.players[0].pool.is_empty());
        assert!(!can(&g, Action::Cast(bear)), "only your commander");
        assert!(can(&g, Action::Cast(bello)));
        act(&mut g, Action::Cast(bello));
        settle(&mut g);
        assert_eq!(zone(&g, bello), Zone::Battlefield);
        g.objects[diamond.0 as usize].kind_counters = 8;
        assert!(g.types_of(diamond).creature && g.keywords(diamond).has(Keywords::HASTE));
    }
}

#[test]
fn omnath_keeps_mana_as_colorless_and_grows_with_it() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let omnath = put(&mut g, 0, "Omnath, Locus of the Void");
        assert_eq!(g.power(omnath), 6);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(
            (g.players[0].pool.len(), g.power(omnath), g.toughness(omnath)),
            (2, 8, 8)
        );
        g.players[0].pool.push(ManaSource::of(&[Color::Red]));
        drive(&mut g, Step::BeginCombat, first);
        let pool = &g.players[0].pool;
        assert_eq!(pool.len(), 3);
        assert!(pool.iter().all(|m| m.colorless && m.colors == [false; 5]));
        assert_eq!(g.power(omnath), 9);
    }
}

/// "That mana becomes colorless": a restriction stays on it (Queen's Diamond's).
#[test]
fn omnath_keeps_restricted_mana_too() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let omnath = put(&mut g, 0, "Omnath, Locus of the Void");
        let diamond = put(&mut g, 0, "Queen's Diamond");
        g.objects[diamond.0 as usize].kind_counters = 2;
        activate(
            &mut g,
            diamond,
            0,
            answers(vec![(Ask::ManaColor, Action::Mode(3))]),
        );
        assert_eq!(g.power(omnath), 8);
        drive(&mut g, Step::Main2, first);
        assert_eq!(g.power(omnath), 8);
        tap_lands(&mut g, 0);
        for land in ["Forest", "Mountain"] {
            let id = named(&g, 0, land)[0];
            g.objects[id.0 as usize].tapped = false;
        }
        let bear = hand(&mut g, 0, "Bear Cub");
        let lions = hand(&mut g, 0, "Shivan Dragon");
        assert!(can(&g, Action::Cast(g.commanders[0].unwrap())), "{{1}} of it");
        assert!(can(&g, Action::Cast(bear)) && !can(&g, Action::Cast(lions)));
    }
}

// ---- keywords and protection ----

#[test]
fn borg_incursion_protects_artifact_creatures_from_the_chosen_color() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let memnite = put(&mut g, 0, "Memnite");
        cast(
            &mut g,
            "Borg Incursion",
            answers(vec![(Ask::ProtectionColor, Action::Mode(3))]),
        );
        let borgs = tokens(&g, 0, "Borg");
        assert_eq!(borgs.len(), 2);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let t = object_targets(&g);
        assert!(t.contains(&bear) && !t.contains(&memnite) && borgs.iter().all(|b| !t.contains(b)));
        act(&mut g, Action::Target(obj(bear)));
        settle(&mut g);
        let kill = hand(&mut g, 0, "Doom Blade");
        act(&mut g, Action::Cast(kill));
        assert!(object_targets(&g).contains(&memnite), "from red only");
    }
}

#[test]
fn concerted_effort_shares_once_at_each_upkeep_with_which_protection() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Concerted Effort");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let akroma = put(&mut g, 0, "Akroma, Angel of Wrath");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        assert!(!g.keywords(bear).has(Keywords::FLYING));
        turn_of(&mut g, 4, 1); // an opponent's turn
        let late = put(&mut g, 0, "Savannah Lions");
        for k in [
            Keywords::FLYING,
            Keywords::FIRST_STRIKE,
            Keywords::VIGILANCE,
            Keywords::TRAMPLE,
        ] {
            assert!(g.keywords(bear).has(k));
            assert!(!g.keywords(late).has(k), "it came after the ability resolved");
            assert!(!g.keywords(theirs).has(k));
        }
        assert!(!g.keywords(bear).has(Keywords::HASTE), "haste isn't on the list");
        // Akroma leaving doesn't take them away (CR 611.2c).
        let swords = hand(&mut g, 1, "Swords to Plowshares");
        act(&mut g, Action::Cast(swords));
        act(&mut g, Action::Target(obj(akroma)));
        settle(&mut g);
        assert!(g.keywords(bear).has(Keywords::FLYING));
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let t = object_targets(&g);
        assert!(!t.contains(&bear) && t.contains(&late), "protection from red");
        act(&mut g, Action::Target(obj(late)));
        settle(&mut g);
        turn_of(&mut g, 5, 2 % seats);
        assert!(
            !g.keywords(bear).has(Keywords::FLYING),
            "nobody had it at this upkeep"
        );
    }
}

#[test]
fn concerted_effort_shares_protection_from_everything() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Concerted Effort");
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Progenitus");
        turn_of(&mut g, 4, 1);
        let late = put(&mut g, 0, "Savannah Lions");
        let swords = hand(&mut g, 1, "Swords to Plowshares");
        act(&mut g, Action::Cast(swords));
        let t = object_targets(&g);
        assert!(!t.contains(&bear) && t.contains(&late));
    }
}

/// Sword of Wealth and Power's protection from instants and from sorceries is shared too.
#[test]
fn concerted_effort_shares_protection_from_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Concerted Effort");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let sword = put(&mut g, 0, "Sword of Wealth and Power");
        attach(&mut g, sword, lions);
        turn_of(&mut g, 4, 1);
        for spell in ["Swords to Plowshares", "Feed the Swarm"] {
            let late = put(&mut g, 0, "Bear Cub");
            let c = hand(&mut g, 1, spell);
            act(&mut g, Action::Cast(c));
            let t = object_targets(&g);
            assert!(t.contains(&late), "{n} seats: {spell}");
            assert!(!t.contains(&bear) && !t.contains(&lions), "{n} seats: {spell}");
            act(&mut g, Action::Target(obj(late)));
            settle(&mut g);
        }
    }
}

#[test]
fn darksteel_angel_stops_minus_counters_and_losing() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Darksteel Angel");
        let mine = put(&mut g, 0, "Shivan Dragon");
        let theirs = put(&mut g, 1, "Shivan Dragon");
        put(&mut g, 1, "Midnight Banshee");
        g.players[0].life = 0;
        turn_of(&mut g, 4, 1);
        assert!(g.result.is_none());
        assert_eq!((g.obj(mine).counters, g.obj(theirs).counters), (0, -1));
    }
}

/// "Your opponents can't win the game."
#[test]
fn darksteel_angel_stops_an_opponent_from_winning() {
    for seats in [2, 4] {
        for angel in [true, false] {
            let mut g = multi(seats);
            if angel {
                put(&mut g, 0, "Darksteel Angel");
            }
            put(&mut g, 1, "Felidar Sovereign"); // at their upkeep, with 40 life, they win
            advance(&mut g, |g| {
                g.result.is_some() || ((g.turn, g.step) == (4, Step::Main1) && g.items.is_empty())
            });
            assert_eq!(g.result.is_none(), angel, "{seats} seats");
        }
    }
}

// ---- searching and revealing ----

#[test]
fn kirk_finds_the_enterprise_in_the_graveyard_or_a_land_in_the_library() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let ship = graveyard(&mut g, 0, "Starship Enterprise");
        let take = move |g: &Game| {
            let l = g.legal_actions();
            if asked(g).is_some() {
                Action::No
            } else if l.contains(&Action::Pick(ship)) {
                Action::Pick(ship)
            } else {
                l[0]
            }
        };
        let library = g.players[0].library.clone();
        let kirk = cast(&mut g, "Captain Kirk, Boldly Going", take);
        assert_eq!(zone(&g, ship), Zone::Hand);
        assert_eq!(
            g.players[0].library, library,
            "the library wasn't searched or shuffled"
        );
        g.objects[kirk.0 as usize].since_turn = 0;
        attack(&mut g, &[(kirk, 1)], yes_or_first);
        let lands = g.players[0]
            .hand
            .iter()
            .filter(|&&c| g.def_of(c).name == "Plains")
            .count();
        assert_eq!((lands, g.players[0].library.len()), (1, library.len() - 1));
        let hull = put(&mut g, 0, "Starship Enterprise");
        let before = g.def_of(hull).power;
        g.objects[hull.0 as usize].kind_counters = 16;
        assert_eq!(g.power(hull), before + 3);
        assert_eq!(g.power(kirk), 3);
    }
}

/// An opponent's Opposition Agent answers his library search and exiles the card; the graveyard alone
/// he searches himself, also later in the same turn.
#[test]
fn kirks_library_search_is_answered_by_opposition_agents_controller() {
    for n in [2, 4] {
        let mut g = multi(n);
        let agent = n - 1;
        put(&mut g, agent, "Opposition Agent");
        let forest = top(&mut g, 0, "Forest");
        let mut who = Vec::new();
        let kirk = cast(&mut g, "Captain Kirk, Boldly Going", |g| {
            if asked(g).is_some() {
                assert_eq!(g.chooser(), Some(0), "whether to search the library");
                return Action::Yes;
            }
            who.push(g.chooser());
            Action::Pick(forest)
        });
        assert_eq!(who, [Some(agent)], "{n} seats");
        assert_eq!(zone(&g, forest), Zone::Exile);
        assert_eq!(g.obj(forest).playable.map(|p| p.0), Some(agent));
        let ship = graveyard(&mut g, 0, "Starship Enterprise");
        g.objects[kirk.0 as usize].since_turn = 0;
        let mut who = Vec::new();
        attack(&mut g, &[(kirk, 1)], |g| {
            if asked(g).is_some() {
                return Action::No;
            }
            who.push(g.chooser());
            Action::Pick(ship)
        });
        assert_eq!(who, [Some(0)], "{n} seats: no library search");
        assert_eq!(zone(&g, ship), Zone::Hand);
    }
}

/// The same for a live card that searches library and graveyard at once.
#[test]
fn finale_of_devastation_is_answered_by_opposition_agents_controller() {
    for n in [2, 4] {
        for there in [true, false] {
            let mut g = multi(n);
            if there {
                put(&mut g, n - 1, "Opposition Agent");
            }
            let bear = top(&mut g, 0, "Grizzly Bears");
            let finale = hand(&mut g, 0, "Finale of Devastation");
            let mut who = Vec::new();
            act(&mut g, Action::CastX(finale, 2));
            run(&mut g, |g| {
                who.push(g.chooser());
                Action::Pick(bear)
            });
            let by = if there { n - 1 } else { 0 };
            assert_eq!(who, [Some(by)], "{n} seats");
            let to = if there { Zone::Exile } else { Zone::Battlefield };
            assert_eq!(zone(&g, bear), to, "{n} seats");
        }
    }
}

#[test]
fn the_sword_of_kahless_works_for_the_equipped_creatures_controller() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let q = seats / 2; // an opponent, the second of three
        let sword = put(&mut g, 0, "The Sword of Kahless");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let card = top(&mut g, 0, "Elvish Warrior");
        top(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::Activate(sword, 0));
        run(&mut g, pick(vec![obj(mine)]));
        assert_eq!((g.power(mine), g.toughness(mine)), (4, 4));
        attack(&mut g, &[(mine, seats - 1)], |g| {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Pick(card)));
            assert_eq!(l.iter().filter(|a| matches!(a, Action::Pick(_))).count(), 1);
            Action::Pick(card)
        });
        assert_eq!((zone(&g, card), g.obj(card).controller), (Zone::Battlefield, 0));
        attach(&mut g, sword, theirs);
        turn_of(&mut g, 3 + q as u32, q);
        let card = top(&mut g, q, "Elvish Warrior");
        attack(&mut g, &[(theirs, q - 1)], |g| {
            assert_eq!(g.pending, Pending::Decide(q), "that creature's controller looks");
            Action::Pick(card)
        });
        assert_eq!((zone(&g, card), g.obj(card).controller), (Zone::Battlefield, q));
    }
}

#[test]
fn starfleet_communicator_comes_twice_and_links_the_crew() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        cast(&mut g, "Starfleet Communicator", first);
        let all = named(&g, 0, "Starfleet Communicator");
        assert_eq!((all.len(), tokens(&g, 0, "Starfleet Communicator").len()), (2, 1));
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Bear Cub"));
        untap_basics(&mut g);
        for (e, c) in [(all[0], a), (all[1], b)] {
            act(&mut g, Action::Activate(e, 0));
            run(&mut g, pick(vec![obj(c)]));
        }
        let land = hand(&mut g, 0, "Forest");
        attack(
            &mut g,
            &[(a, 1)],
            answers(vec![(Ask::LandFromHand, Action::Pick(land))]),
        );
        assert_eq!((zone(&g, land), g.obj(land).tapped), (Zone::Battlefield, true));
        assert_eq!(
            g.players[0].hand.len(),
            1,
            "one other creature with a Communicator: one card"
        );
    }
}

#[test]
fn transwarp_hub_salvages_two_artifacts_and_opens_at_three() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let cards: Vec<ObjId> = ["Sol Ring", "Memnite", "Manifold Key"]
            .iter()
            .map(|c| top(&mut g, 0, c))
            .collect();
        let list = vec![
            (Ask::MilledArtifact, Action::Pick(cards[0])),
            (Ask::MilledArtifact, Action::Pick(cards[1])),
        ];
        let hub = cast(&mut g, "Transwarp Hub", answers(list));
        let zones: Vec<Zone> = cards.iter().map(|&c| zone(&g, c)).collect();
        assert_eq!(zones, [Zone::Hand, Zone::Hand, Zone::Graveyard]);
        assert_eq!(g.players[0].graveyard.len(), 3);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let slip = Action::Activate(hub, 1);
        g.objects[hub.0 as usize].kind_counters = 2;
        assert!(!can(&g, slip));
        g.objects[hub.0 as usize].kind_counters = 3;
        act(&mut g, slip);
        run(&mut g, pick(vec![obj(bear)]));
        assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
        assert!(!g.types_of(hub).creature);
    }
}

#[test]
fn farragut_beams_a_creature_down_until_the_end_step() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "U.S.S. Farragut, Bold Explorer");
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        run(
            &mut g,
            answers(vec![(Ask::CreatureFromHand, Action::Pick(dragon))]),
        );
        assert_eq!(zone(&g, dragon), Zone::Battlefield);
        assert!(g.keywords(dragon).has(Keywords::HASTE));
        drive(&mut g, Step::End, first);
        assert_eq!(g.players[0].library[0], dragon, "the bottom");
        assert_eq!(g.players[0].hand.len(), 1);
    }
}

#[test]
fn farragut_draws_nothing_when_the_creature_left() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "U.S.S. Farragut, Bold Explorer");
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        run(
            &mut g,
            answers(vec![(Ask::CreatureFromHand, Action::Pick(dragon))]),
        );
        zap(&mut g, "Swords to Plowshares", dragon, first);
        drive(&mut g, Step::End, first);
        assert_eq!((zone(&g, dragon), g.players[0].hand.len()), (Zone::Exile, 0));
    }
}

#[test]
fn unification_plays_its_three_chapters() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let q = seats / 2; // an opponent, the second of three
        let bear = put(&mut g, q, "Shivan Dragon");
        let before = hands(&g);
        let saga = cast(&mut g, "Unification", pick(vec![obj(bear)]));
        assert_eq!(zone(&g, bear), Zone::Library);
        assert!(g.players[q].library.contains(&bear));
        assert_eq!(hands(&g)[q], before[q] + 2);
        let ship = graveyard(&mut g, 0, "Starship Enterprise");
        turn_with(
            &mut g,
            3 + seats as u32,
            0,
            answers(vec![(Ask::CardFromHandOrGraveyard, Action::Pick(ship))]),
        );
        assert_eq!((zone(&g, ship), g.obj(saga).lore), (Zone::Battlefield, 2));
        turn_with(&mut g, 3 + 2 * seats as u32, 0, |g| {
            let l = g.legal_actions();
            let theirs = Action::Target(Target::Player(q));
            assert!(!l.contains(&Action::Target(Target::Player(0))));
            if l.contains(&theirs) {
                theirs
            } else {
                l[0]
            }
        });
        let mut draws = vec![0; seats];
        (draws[0], draws[q]) = (3, 2);
        assert_eq!(
            g.draws_this_turn[..seats],
            draws[..],
            "seat 0's own draw step too"
        );
        assert_eq!(zone(&g, saga), Zone::Graveyard);
    }
}

#[test]
fn jhoira_takes_an_opponents_first_historic_permanent() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let q = seats / 2; // an opponent, the second of three
        let ring = top(&mut g, q, "Sol Ring");
        let above = [top(&mut g, q, "Lightning Bolt"), top(&mut g, q, "Grizzly Bears")];
        let size = g.players[q].library.len();
        cast(
            &mut g,
            "Jhoira, Weatherlight Corsair",
            pick(vec![Target::Player(q)]),
        );
        assert_eq!((zone(&g, ring), g.obj(ring).controller), (Zone::Battlefield, 0));
        assert_eq!(life(&g), [39, 40, 40, 40][..seats]);
        let library = &g.players[q].library;
        assert_eq!(library.len(), size - 1);
        assert!(above.iter().all(|c| library[..2].contains(c)), "the bottom two");
    }
}

/// "Lose life equal to that permanent's mana value": of what it entered as a copy of.
#[test]
fn jhoira_counts_the_mana_value_of_the_copy() {
    for n in [2, 4] {
        for (copied, loss) in [(Some("Shivan Dragon"), 6), (Some("Memnite"), 0), (None, 5)] {
            let mut g = multi(n);
            let of = put(&mut g, 1, copied.unwrap_or("Shivan Dragon"));
            let synth = top(&mut g, n - 1, "Synth Infiltrator"); // {3}{U}{U}
            let mut asked = 0;
            cast(&mut g, "Jhoira, Weatherlight Corsair", |g| {
                if matches!(g.decision, Some(Decision::EnterAsCopy { .. })) {
                    asked += 1;
                    assert_eq!(life(g)[0], 40, "nothing lost before the choice");
                    return if copied.is_some() {
                        Action::Pick(of)
                    } else {
                        Action::No
                    };
                }
                pick(vec![Target::Player(n - 1)])(g)
            });
            assert_eq!(asked, 1, "{n} seats");
            assert_eq!(life(&g)[0], 40 - loss, "{n} seats: {copied:?}");
            assert_eq!(zone(&g, synth) == Zone::Battlefield, copied.is_some());
        }
    }
}

// ---- goad (CR 701.15) ----

#[test]
fn kang_goads_while_you_control_him_at_four_seats() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Savannah Lions");
    let kang = cast(&mut g, "Kang, Suspicious Captain", pick(vec![obj(bear)]));
    assert!(g.is_goaded(kang) && g.is_goaded(bear) && !g.is_goaded(other));
    turn_of(&mut g, 5, 2);
    to_attacks(&mut g);
    assert_eq!(may_attack(&g, bear), [1, 3], "not the player who goaded it");
    assert_eq!(may_attack(&g, other), [0, 1, 3]);
    assert!(!can(&g, Action::FinishAttacks), "it attacks if able");
    act(&mut g, Action::AttackPlayer(bear, 3));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![obj(kang)]));
    assert_eq!(g.obj(kang).counters, 1, "a goaded creature attacked, whoever's");
}

#[test]
fn kangs_goad_ends_as_he_leaves() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let kang = cast(&mut g, "Kang, Suspicious Captain", pick(vec![obj(bear)]));
    zap(&mut g, "Swords to Plowshares", kang, first);
    assert!(!g.is_goaded(bear));
    turn_of(&mut g, 5, 2);
    to_attacks(&mut g);
    assert_eq!(may_attack(&g, bear), [0, 1, 3]);
    assert!(can(&g, Action::FinishAttacks));
}

/// Two players: the only player to attack is the one who goaded it, so it attacks them.
#[test]
fn kang_goads_at_two_seats() {
    for leaves in [false, true] {
        let mut g = multi(2);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let kang = cast(&mut g, "Kang, Suspicious Captain", pick(vec![obj(bear)]));
        assert!(g.is_goaded(kang) && g.is_goaded(bear));
        if leaves {
            zap(&mut g, "Swords to Plowshares", kang, first);
        }
        turn_of(&mut g, 4, 1);
        to_attacks(&mut g);
        assert_eq!(can(&g, Action::FinishAttacks), leaves);
        if !leaves {
            act(&mut g, Action::Attack(bear));
            act(&mut g, Action::FinishAttacks);
            run(&mut g, pick(vec![obj(kang)]));
            assert_eq!(g.obj(kang).counters, 1);
        }
    }
}

#[test]
fn a_creature_goaded_by_two_players_attacks_the_third() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    cast(&mut g, "Kang, Suspicious Captain", pick(vec![obj(bear)]));
    let zcc = g.obj(bear).zcc;
    g.goaded.push((bear, zcc, u32::MAX, 1)); // seat 1 too
    turn_of(&mut g, 5, 2);
    to_attacks(&mut g);
    assert_eq!(may_attack(&g, bear), [3]);
    assert!(!can(&g, Action::FinishAttacks));
}

#[test]
fn koloth_goads_every_tribble_he_hands_out() {
    let mut g = multi(4);
    let koloth = put(&mut g, 0, "Koloth, Tribble Hunter");
    drive(&mut g, Step::End, first);
    for p in 0..4 {
        let t = tokens(&g, p, "Tribble");
        assert_eq!(t.len(), 2, "seat {p}");
        assert!(t
            .iter()
            .all(|&x| (g.power(x), g.toughness(x)) == (2, 1) && g.is_goaded(x)));
    }
    assert!(!g.is_goaded(koloth));
    let theirs = tokens(&g, 2, "Tribble")[0];
    turn_of(&mut g, 5, 2);
    to_attacks(&mut g);
    assert_eq!(may_attack(&g, theirs), [1, 3]);
    assert!(!can(&g, Action::FinishAttacks));
    let mut g = multi(4);
    let koloth = put(&mut g, 0, "Koloth, Tribble Hunter");
    drive(&mut g, Step::End, first);
    let theirs = tokens(&g, 2, "Tribble")[0];
    zap(&mut g, "Swords to Plowshares", koloth, first);
    assert_eq!((g.power(theirs), g.is_goaded(theirs)), (1, false));
}

#[test]
fn koloth_at_two_seats() {
    let mut g = multi(2);
    put(&mut g, 0, "Koloth, Tribble Hunter");
    drive(&mut g, Step::End, first);
    for p in 0..2 {
        let t = tokens(&g, p, "Tribble");
        assert_eq!(t.len(), 2, "seat {p}");
        assert!(t.iter().all(|&x| g.power(x) == 2 && g.is_goaded(x)));
    }
    turn_of(&mut g, 4, 1);
    to_attacks(&mut g);
    assert!(!can(&g, Action::FinishAttacks));
}

#[test]
fn dack_gives_each_opponent_a_goaded_creature() {
    let mut g = multi(4);
    let c = [
        top(&mut g, 0, "Shivan Dragon"),
        top(&mut g, 0, "Savannah Lions"),
        top(&mut g, 0, "Grizzly Bears"),
    ];
    let deeper = top(&mut g, 0, "Bear Cub");
    let library = &mut g.players[0].library;
    library.retain(|&x| x != deeper);
    library.insert(0, deeper);
    let list = vec![
        (Ask::WhoGains, Action::ChoosePlayer(3)),
        (Ask::WhoGains, Action::ChoosePlayer(1)),
    ];
    cast(&mut g, "Dack Fayden, Helping Hand", answers(list));
    let whose: Vec<usize> = c.iter().map(|&x| g.obj(x).controller).collect();
    assert_eq!(whose, [2, 1, 3], "found from the top: Bears, Lions, Dragon");
    assert!(c.iter().all(|&x| g.is_goaded(x)));
    assert_eq!(zone(&g, deeper), Zone::Library);
    turn_of(&mut g, 5, 2);
    to_attacks(&mut g);
    assert_eq!(may_attack(&g, c[0]), [1, 3], "goaded by you");
}

#[test]
fn dack_at_two_seats_has_nothing_to_choose() {
    let mut g = multi(2);
    let deeper = top(&mut g, 0, "Bear Cub");
    let bear = top(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Dack Fayden, Helping Hand", answers(vec![]));
    assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 1));
    assert!(g.is_goaded(bear));
    assert_eq!(zone(&g, deeper), Zone::Library);
}

/// A creature that may enter as a copy enters under Dack's controller, who chooses (CR 614.12a) and has
/// the copy's "when this enters" (CR 603.3a), though an opponent has it by then.
#[test]
fn dacks_controller_chooses_what_a_revealed_creature_copies() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = multi(n);
            let elf = put(&mut g, 1, "Elvish Visionary"); // when it enters, draw a card
            for _ in 2..n {
                top(&mut g, 0, "Savannah Lions");
            }
            let synth = top(&mut g, 0, "Synth Infiltrator"); // goes to the first opponent chosen
            let before = hands(&g);
            let mut chose = Vec::new();
            cast(&mut g, "Dack Fayden, Helping Hand", |g| {
                if let Some(Decision::EnterAsCopy { card }) = g.decision {
                    chose.push((card, g.chooser()));
                    return if yes { Action::Pick(elf) } else { Action::No };
                }
                first(g)
            });
            assert_eq!(chose, [(synth, Some(0))], "{n} seats");
            let mut after = before.clone();
            if yes {
                assert_eq!(g.def_of(synth).name, "Elvish Visionary");
                assert_eq!((g.power(synth), g.obj(synth).controller), (1, 1), "{n} seats");
                assert!(g.is_goaded(synth) && g.types_of(synth).artifact);
                after[0] += 1;
            } else {
                assert_eq!(zone(&g, synth), Zone::Graveyard, "a 0/0");
            }
            assert_eq!(hands(&g), after, "{n} seats: Dack's controller draws");
        }
    }
}

// ---- the rest ----

#[test]
fn tpring_draws_for_each_fighter_that_dies() {
    for seats in [2, 4] {
        for (fight, drawn) in [(true, 2), (false, 0)] {
            let mut g = multi(seats);
            let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Bear Cub"));
            let want = [obj(mine), obj(theirs)];
            cast(&mut g, "T'Pring, Never Parted", |g| match asked(g) {
                Some(q) => {
                    assert_eq!(q, Ask::Fight);
                    if fight {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                None => pick(want.to_vec())(g),
            });
            assert_eq!(zone(&g, mine) == Zone::Graveyard, fight);
            assert_eq!(zone(&g, theirs) == Zone::Graveyard, fight);
            assert_eq!(g.players[0].hand.len(), drawn);
        }
    }
}

#[test]
fn a_fighter_that_dies_later_this_turn_still_draws() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let (mine, theirs) = (put(&mut g, 0, "Wall of Omens"), put(&mut g, 1, "Wall of Omens"));
        for x in [mine, theirs] {
            plus(&mut g, x, 1); // 1/5: both live
        }
        let want = vec![obj(mine), obj(theirs)];
        let mut targets = pick(want);
        cast(&mut g, "T'Pring, Never Parted", |g| {
            if asked(g).is_some() {
                Action::Yes
            } else {
                targets(g)
            }
        });
        assert!(g.players[0].hand.is_empty());
        zap(&mut g, "Murder", theirs, first);
        assert_eq!(g.players[0].hand.len(), 1);
    }
}

#[test]
fn the_guardian_returns_a_nontoken_creature_at_the_end_step() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let guardian = put(&mut g, 0, "The Guardian of Forever");
        cast(
            &mut g,
            "Borg Incursion",
            answers(vec![(Ask::ProtectionColor, Action::Mode(0))]),
        );
        untap_basics(&mut g);
        let uses =
            |g: &Game| {
                g.legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == guardian))
            .collect::<Vec<_>>()
            };
        assert!(uses(&g).is_empty(), "only tokens to sacrifice");
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(uses(&g), [Action::ActivateWith(guardian, 0, bear)]);
        act(&mut g, Action::ActivateWith(guardian, 0, bear));
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        drive(&mut g, Step::End, first);
        assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 0));
    }
}

#[test]
fn the_mirror_defiant_slips_away_with_a_friend() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let (bear, lions) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions"));
        let ship = cast(&mut g, "U.S.S. Defiant, Mirror Migrant", pick(vec![obj(bear)]));
        assert!(g.phased_out_now(ship) && g.phased_out_now(bear) && !g.phased_out_now(lions));
        turn_of(&mut g, 4, 1);
        assert!(g.phased_out_now(ship) && g.phased_out_now(bear));
        turn_of(&mut g, 3 + seats as u32, 0);
        assert!(!g.phased_out_now(ship) && !g.phased_out_now(bear));
    }
}

#[test]
fn teferis_reproach_shields_and_empties_seat_two_until_their_turn() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 2, "Sol Ring");
    let other = put(&mut g, 1, "Grizzly Bears");
    let spell = cast(&mut g, "Teferi's Reproach", pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, spell), Zone::Exile);
    assert!(g.phased_out_now(bear) && g.phased_out_now(ring) && !g.phased_out_now(other));
    assert!(!g.phased_out_now(named(&g, 2, "Forest")[0]));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::Target(Target::Player(2))),
        "protection from everything"
    );
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 37, 40, 40]);
    turn_of(&mut g, 4, 1);
    assert!(g.phased_out_now(bear));
    turn_of(&mut g, 5, 2);
    assert!(!g.phased_out_now(bear) && !g.phased_out_now(ring));
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(
        can(&g, Action::Target(Target::Player(2))),
        "it ended as their turn began"
    );
}

#[test]
fn teferis_reproach_at_two_seats() {
    let mut g = multi(2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Teferi's Reproach", pick(vec![Target::Player(1)]));
    assert!(g.phased_out_now(bear) && !g.phased_out_now(mine));
    assert!(!g.phased_out_now(named(&g, 1, "Forest")[0]));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(!can(&g, Action::Target(Target::Player(1))));
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert!(!g.phased_out_now(bear));
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(can(&g, Action::Target(Target::Player(1))), "it ended");
}

/// Protection from everything takes other players' Auras off the player (CR 702.16c); their own
/// Auras phase out with their other nonland permanents and come back attached.
#[test]
fn teferis_reproach_and_auras_on_the_player_and_on_their_permanents() {
    let mut g = multi(4);
    let curse = put(&mut g, 1, "Curse of Opulence");
    let own = put(&mut g, 2, "Paradox Haze");
    let elsewhere = put(&mut g, 1, "Paradox Haze");
    for (aura, q) in [(curse, 2), (own, 2), (elsewhere, 3)] {
        g.objects[aura.0 as usize].enchanted_player = Some(q);
    }
    let bear = put(&mut g, 2, "Grizzly Bears");
    let sword = put(&mut g, 1, "The Sword of Kahless");
    attach(&mut g, sword, bear);
    cast(&mut g, "Teferi's Reproach", pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, curse), Zone::Graveyard);
    assert!(
        g.phased_out_now(own) && g.phased_out_now(sword),
        "CR 702.26g for the Equipment"
    );
    assert_eq!(zone(&g, elsewhere), Zone::Battlefield);
    assert!(!g.phased_out_now(elsewhere));
    turn_of(&mut g, 5, 2);
    assert!(!g.phased_out_now(own) && !g.phased_out_now(sword));
    assert_eq!(g.obj(own).enchanted_player, Some(2));
    assert_eq!(g.obj(sword).attached_to, Some((bear, g.obj(bear).zcc)));
}

// ---- fixes to existing cards, on in every game ----

/// `aura` on the player `q`.
fn enchant(g: &mut Game, aura: ObjId, q: usize) {
    g.objects[aura.0 as usize].enchanted_player = Some(q);
}

/// CR 702.16c: a player with protection from everything can't be enchanted, so an Aura already there
/// goes to the graveyard (CR 704.5m), the player's own too. Without a lane trek card in the game.
#[test]
fn the_one_rings_protection_takes_auras_off_you() {
    for n in [2, 4] {
        let mut g = multi(n);
        let curse = put(&mut g, 1, "Curse of Opulence");
        let own = put(&mut g, 0, "Paradox Haze");
        let elsewhere = put(&mut g, 0, "Curse of Opulence");
        enchant(&mut g, curse, 0);
        enchant(&mut g, own, 0);
        enchant(&mut g, elsewhere, 1);
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(zone(&g, curse), Zone::Battlefield, "not protected yet");
        assert_eq!(zone(&g, own), Zone::Battlefield);
        cast(&mut g, "The One Ring", first);
        assert!(!g.w4ctrek.on, "no lane trek card");
        assert_eq!(zone(&g, curse), Zone::Graveyard, "seats {n}");
        assert_eq!(zone(&g, own), Zone::Graveyard, "your own too");
        assert_eq!(zone(&g, elsewhere), Zone::Battlefield);
        // Still protected in the last turn before yours, not from your turn on.
        turn_of(&mut g, 2 + 2 * n as u32, n - 1);
        let late = put(&mut g, n - 1, "Curse of Opulence");
        enchant(&mut g, late, 0);
        drive(&mut g, Step::Main2, first);
        assert_eq!(zone(&g, late), Zone::Graveyard);
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        let after = put(&mut g, 1, "Curse of Opulence");
        enchant(&mut g, after, 0);
        turn_of(&mut g, 4 + 2 * n as u32, 1);
        assert_eq!(zone(&g, after), Zone::Battlefield, "the protection has ended");
    }
}

/// "You have protection from each of your opponents": their Auras fall off you, your own stays.
#[test]
fn absolute_virtue_takes_opponents_auras_off_you() {
    for n in [2, 4] {
        for virtue in [false, true] {
            let mut g = multi(n);
            let opp = n - 1;
            let curse = put(&mut g, opp, "Curse of Opulence");
            let own = put(&mut g, 0, "Paradox Haze");
            let theirs = put(&mut g, opp, "Paradox Haze");
            let yours = put(&mut g, 0, "Curse of Opulence");
            for (aura, q) in [(curse, 0), (own, 0), (theirs, opp), (yours, opp)] {
                enchant(&mut g, aura, q);
            }
            if virtue {
                put(&mut g, 0, "Absolute Virtue");
            }
            drive(&mut g, Step::Main2, first);
            assert!(!g.w4ctrek.on, "no lane trek card");
            let want = if virtue {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(zone(&g, curse), want, "seats {n}");
            for aura in [own, theirs, yours] {
                assert_eq!(zone(&g, aura), Zone::Battlefield);
            }
        }
    }
}

/// Whether `p`'s card or permanent `id` can be cast or activated now.
fn payable(g: &Game, id: ObjId) -> bool {
    let me = format!("{id:?}");
    g.legal_actions().iter().any(|a| {
        let a = format!("{a:?}");
        (a.starts_with("Cast") || a.starts_with("Activate")) && a.contains(&me)
    })
}

/// Kruphix, ruling of 2014-04-26: "If unspent mana has any restrictions or riders associated with it
/// (for example, if it was produced by Cavern of Souls), those restrictions or riders will remain
/// associated with that mana when it becomes colorless." (Horizon Stone's, 2020-11-10, says the same.)
#[test]
fn restricted_mana_becomes_colorless_and_stays_restricted() {
    for keeper in [None, Some("Kruphix, God of Horizons"), Some("Horizon Stone")] {
        let mut g = game2();
        if let Some(name) = keeper {
            put(&mut g, 0, name);
        }
        cast(&mut g, "Desolation of Smaug", first); // four mana for Dragon spells
        tap_lands(&mut g, 0);
        let shivan = hand(&mut g, 0, "Shivan Dragon"); // {4}{R}{R}
        let regent = hand(&mut g, 0, "Thunderbreak Regent"); // {2}{R}{R}
        let solemn = hand(&mut g, 0, "Solemn Simulacrum"); // {4}, no Dragon
        assert!(payable(&g, regent) && !payable(&g, solemn), "of any color so far");
        drive(&mut g, Step::Main2, first);
        assert!(!g.w4ctrek.on, "no lane trek card");
        assert!(!payable(&g, regent), "colorless, or gone");
        assert!(!payable(&g, solemn), "only for Dragon spells");
        for id in named(&g, 0, "Mountain").into_iter().take(2) {
            g.objects[id.0 as usize].tapped = false;
        }
        assert_eq!(payable(&g, shivan), keeper.is_some(), "{keeper:?}: {{4}} of it");
        assert!(!payable(&g, solemn));
        if keeper.is_some() {
            cast_with(&mut g, shivan, first);
            assert_eq!(zone(&g, shivan), Zone::Battlefield);
            for id in named(&g, 0, "Mountain").into_iter().take(2) {
                g.objects[id.0 as usize].tapped = false;
            }
            let second = hand(&mut g, 0, "Shivan Dragon");
            assert!(!payable(&g, second), "spent");
        }
    }
}

/// Kruphix, ruling of 2014-04-26: "Once Kruphix leaves the battlefield, you have until the end of the
/// current step or phase to use the mana before it disappears."
#[test]
fn restricted_mana_is_lost_once_the_stone_is_gone() {
    for early in [true, false] {
        let mut g = game2();
        let stone = put(&mut g, 0, "Horizon Stone");
        cast(&mut g, "Desolation of Smaug", first);
        if !early {
            drive(&mut g, Step::Main2, first);
        }
        zap(&mut g, "Disenchant", stone, first);
        assert_eq!(zone(&g, stone), Zone::Graveyard);
        if early {
            drive(&mut g, Step::Main2, first);
        }
        tap_lands(&mut g, 0);
        for id in named(&g, 0, "Mountain").into_iter().take(2) {
            g.objects[id.0 as usize].tapped = false;
        }
        let shivan = hand(&mut g, 0, "Shivan Dragon");
        assert_eq!(payable(&g, shivan), !early);
    }
}

/// The restricted mana the engine keeps elsewhere: each with something its restriction allows and
/// something it doesn't, in the step after the one it was made in.
#[test]
fn every_kind_of_restricted_mana_becomes_colorless() {
    type Add = fn(&mut Game);
    // What it's from, the mana, a Forest to add, what it pays for, what it doesn't.
    let kinds: [(&str, Add, bool, &str, &str); 6] = [
        (
            "Food Chain",
            |g| g.creature_spell_mana[0] = (2, g.turn, g.step),
            false,
            "It That Heralds the End", // {1}{C}, a creature
            "Warping Wail",            // {1}{C}, an instant
        ),
        (
            "Somberwald Sage",
            |g| g.creature_color_mana[0] = ([0, 0, 0, 0, 2], g.turn, g.step),
            false,
            "It That Heralds the End",
            "Warping Wail",
        ),
        (
            "Castle Garenbrig",
            |g| g.creature_ability_color_mana[0] = ([0, 0, 0, 0, 2], g.turn, g.step),
            false,
            "It That Heralds the End",
            "Warping Wail",
        ),
        (
            "Ashling, Rimebound",
            |g| g.big_spell_color_mana[0] = ([4, 0, 0, 0, 0], g.turn, g.step, 4),
            false,
            "Solemn Simulacrum",       // {4}
            "It That Heralds the End", // mana value 2
        ),
        (
            "Redshift",
            |g| g.s13.ability_mana[0] = ([0, 0, 0, 1, 0], g.turn, g.step),
            false,
            "Mind Stone", // on the battlefield: {1}, {T}, sacrifice it
            "Mind Stone", // {2}: this and the other Stone's {C}
        ),
        (
            "Titans' Nest",
            |g| g.s16.colored_spell_mana[0] = (1, g.turn, g.step),
            true,
            "Bear Cub",   // {1}{G}
            "Mind Stone", // {2}, no color
        ),
    ];
    for (from, add, forest, yes, no) in kinds {
        for keeper in [false, true] {
            let mut g = game2();
            if keeper {
                put(&mut g, 0, "Horizon Stone");
            }
            tap_lands(&mut g, 0);
            add(&mut g);
            let yes = if from == "Redshift" {
                put(&mut g, 0, yes)
            } else {
                hand(&mut g, 0, yes)
            };
            let no = hand(&mut g, 0, no);
            drive(&mut g, Step::Main2, first);
            if forest {
                let id = named(&g, 0, "Forest")[0];
                g.objects[id.0 as usize].tapped = false;
            }
            assert_eq!(payable(&g, yes), keeper, "{from}, kept {keeper}");
            assert!(!payable(&g, no), "{from}: its restriction stays");
        }
    }
}

/// "Until end of turn, you don't lose this mana as steps and phases end" (Klauth): of any color this
/// turn, colorless from the next one on.
#[test]
fn klauths_mana_becomes_colorless_as_the_turn_ends() {
    for keeper in [false, true] {
        let mut g = game2();
        if keeper {
            put(&mut g, 0, "Horizon Stone");
        }
        tap_lands(&mut g, 0);
        g.spell_mana_eot[0] = (2, g.turn);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let wail = hand(&mut g, 0, "Warping Wail"); // {1}{C}
        drive(&mut g, Step::Main2, first);
        assert!(payable(&g, bolt) && !payable(&g, wail), "still of any color");
        turn_of(&mut g, 4, 1);
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(!payable(&g, bolt), "no longer red");
        assert_eq!(payable(&g, wail), keeper);
    }
}

/// The players seat `p`, which has priority, can target with a Lightning Bolt; it goes to `p`.
fn bolt_targets(g: &mut Game, p: usize) -> Vec<usize> {
    assert_eq!(g.pending, Pending::Priority(p));
    for id in named(g, p, "Mountain") {
        g.objects[id.0 as usize].tapped = false;
    }
    let bolt = hand(g, p, "Lightning Bolt");
    act(g, Action::Cast(bolt));
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect();
    v.sort();
    act(g, Action::Target(Target::Player(p)));
    v
}

/// To `step` of turn `turn`, seat 1 with priority.
fn to_seat_one(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(1)
    });
}

/// "Until your next turn, your life total can't change and you gain protection from everything."
#[test]
fn teferis_protection_shields_you_until_your_next_turn_at_four_seats() {
    let mut g = multi(4);
    let curse = put(&mut g, 1, "Curse of Opulence");
    let own = put(&mut g, 0, "Paradox Haze");
    enchant(&mut g, curse, 0);
    enchant(&mut g, own, 0);
    cast(&mut g, "Teferi's Protection", first);
    assert!(!g.w4ctrek.on, "no lane trek card");
    assert_eq!(zone(&g, curse), Zone::Graveyard, "CR 702.16c");
    assert!(g.phased_out_now(own), "phased out before it could fall off");
    turn_of(&mut g, 4, 1);
    assert_eq!(bolt_targets(&mut g, 1), [1, 2, 3], "seat 0 has protection");
    to_seat_one(&mut g, 6, Step::End); // the last turn before seat 0's
    assert_eq!(bolt_targets(&mut g, 1), [1, 2, 3]);
    to_seat_one(&mut g, 7, Step::Upkeep);
    assert_eq!(
        bolt_targets(&mut g, 1),
        [0, 1, 2, 3],
        "it ended as the turn began"
    );
    assert_eq!((zone(&g, own), g.phased_out_now(own)), (Zone::Battlefield, false));
}

/// "If the gift was promised, ... until your next turn, your life total can't change and you gain
/// protection from everything": seat 1's extra turn comes first, so your next turn is turn 8.
#[test]
fn perch_protection_shields_you_past_the_gifted_turn_at_four_seats() {
    let mut g = multi(4);
    let perch = hand(&mut g, 0, "Perch Protection");
    act(&mut g, Action::CastKicked(perch));
    run(&mut g, first);
    assert_eq!(g.extra_turns.len(), 1);
    let gifted = g.extra_turns[0];
    turn_of(&mut g, 4, gifted);
    turn_of(&mut g, 5, 1);
    assert_eq!(bolt_targets(&mut g, 1), [1, 2, 3]);
    to_seat_one(&mut g, 7, Step::End);
    assert_eq!(bolt_targets(&mut g, 1), [1, 2, 3], "turn 7 is seat 3's");
    to_seat_one(&mut g, 8, Step::Upkeep);
    assert_eq!(g.active, 0);
    assert_eq!(bolt_targets(&mut g, 1), [0, 1, 2, 3]);

    // No gift, no protection.
    let mut g = multi(4);
    let perch = hand(&mut g, 0, "Perch Protection");
    act(&mut g, Action::Cast(perch));
    run(&mut g, first);
    turn_of(&mut g, 4, 1);
    assert_eq!(bolt_targets(&mut g, 1), [0, 1, 2, 3]);
}

// ---- games without a lane trek card ----

#[test]
fn no_other_card_turns_the_hooks_on() {
    let set = set("CMD").unwrap();
    let mut g = game2();
    let mut seen = 0;
    for (i, d) in set.defs.iter().enumerate() {
        // Lanes trek2 and trek4 use the same hooks (their own test files).
        let lanes = [
            bolt_cards::scripts::W4_C_TREK_SCRIPTED,
            bolt_cards::scripts::W4_C_TREK2_SCRIPTED,
            bolt_cards::scripts::W4_C_TREK4_SCRIPTED,
        ];
        if lanes.iter().any(|l| l.contains(&d.name.as_str())) {
            continue;
        }
        seen += 1;
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            assert_eq!(
                f.mana_ext.w4c_trek,
                bolt_core::W4cTrekExt::default(),
                "{}",
                d.name
            );
        }
        g.add_card(i % 2, i, Zone::Library);
        assert!(!g.w4ctrek.on, "{}", d.name);
    }
    assert!(seen > 1000, "{seen}");
    for zone in [
        Zone::Library,
        Zone::Hand,
        Zone::Graveyard,
        Zone::Exile,
        Zone::Battlefield,
    ] {
        let mut g = game2();
        g.add_card(1, cid("Kang, Suspicious Captain"), zone);
        assert!(g.w4ctrek.on, "a lane trek card in {zone:?}");
    }
}

/// The same game twice, once with the hooks forced on: without a lane trek card they change nothing,
/// not a legal action, an event or an object. The boards use what the hooks sit in: goad (Disrupt
/// Decorum), protection and landwalk, -1/-1 counters (Midnight Banshee), "sacrifice another creature"
/// (Ayara), artifact creatures and mana rocks, mana that becomes colorless (Horizon Stone),
/// restricted mana, triggers, attacks and end steps.
#[test]
fn the_hooks_change_nothing_for_existing_cards() {
    for n in [2, 4] {
        for seed in 1..=6u64 {
            let mut games = [multi(n), multi(n)];
            for g in &mut games {
                for p in 0..n {
                    for name in [
                        "Midnight Banshee",
                        "Akroma, Angel of Wrath",
                        "Ayara, First of Locthwain",
                        "Horizon Stone",
                        "Steel Overseer",
                        "Memnite",
                        "Sol Ring",
                        "Llanowar Elves",
                        "Grizzly Bears",
                        "Yavimaya Dryad",
                    ] {
                        put(g, p, name);
                    }
                    for name in [
                        "Disrupt Decorum",
                        "Murder",
                        "Lightning Bolt",
                        "Solemn Simulacrum",
                        "Doom Blade",
                    ] {
                        hand(g, p, name);
                    }
                }
                assert!(!g.w4ctrek.on);
            }
            games[1].w4ctrek.on = true;
            let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            for step in 0..900 {
                let [a, b] = &mut games;
                if a.result.is_some() {
                    break;
                }
                let legal = a.legal_actions();
                assert_eq!(legal, b.legal_actions(), "seats {n} seed {seed} step {step}");
                r ^= r << 13;
                r ^= r >> 7;
                r ^= r << 17;
                let pick = legal[(r % legal.len() as u64) as usize];
                let (x, y) = (act(a, pick), act(b, pick));
                assert_eq!(
                    format!("{x:?}"),
                    format!("{y:?}"),
                    "seats {n} seed {seed} step {step}"
                );
            }
            let [a, b] = &games;
            assert!(!a.w4ctrek.on, "still off");
            assert_eq!(format!("{:?}", a.objects), format!("{:?}", b.objects));
            assert_eq!(life(a), life(b));
        }
    }
}
