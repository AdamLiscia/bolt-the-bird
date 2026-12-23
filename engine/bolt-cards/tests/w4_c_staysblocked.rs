//! Push 4, engine lane staysblocked: what leaves combat, and what stays blocked by it (CR 506.4,
//! 509.1h). Engine: bolt-core game/w4c_staysblocked.rs, and lane bugs' `Combat::stay_blocked`.
//! Helpers copied from tests/w4_c_bugs.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj};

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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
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

fn settle(g: &mut Game) {
    run(g, first);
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

/// The seat attacked: the only opponent, or seat 2 of four.
fn attacked(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat 0 attacks `attacked(n)` with `attackers`; `blocks` are (blocker, attacker). Ends with seat
/// 0's priority in the declare blockers step.
fn to_blocked(g: &mut Game, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    let q = attacked(g.n_players());
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        if g.n_players() == 2 {
            act(g, Action::Attack(a));
        } else {
            act(g, Action::AttackPlayer(a, q));
        }
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::DeclareBlockers {
        act(g, Action::PassPriority);
    }
    if !blocks.is_empty() {
        assert_eq!(g.pending, Pending::DeclareBlockers(q));
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
    }
    if g.pending == Pending::DeclareBlockers(q) {
        act(g, Action::FinishBlocks);
    }
    assert_eq!((g.step, g.pending), (Step::DeclareBlockers, Pending::Priority(0)));
}

/// Passes until `p` has priority in this step, then casts `name` (mode `mode`) at `target`.
fn respond(g: &mut Game, p: usize, name: &str, mode: Option<u8>, target: ObjId) {
    supported(name);
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    let c = hand(g, p, name);
    match mode {
        Some(m) => act(g, Action::CastModal(c, m)),
        None => act(g, Action::Cast(c)),
    };
    run(g, pick(vec![obj(target)]));
    assert_eq!(g.step, now);
}

fn alive(g: &Game, x: ObjId) -> bool {
    g.obj(x).zone == Zone::Battlefield
}

fn damage(g: &Game, x: ObjId) -> i32 {
    g.obj(x).damage
}

/// Passes until seat `p` has priority, in this same step.
fn priority_to(g: &mut Game, p: usize) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.step, now);
}

/// Combat is played out to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

fn activate(g: &mut Game, x: ObjId, n: usize, target: Option<ObjId>) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(y, m) if *y == x && *m == n))
        .expect("the ability");
    act(g, a);
    run(g, pick(target.map(obj).into_iter().collect()));
}

/// A test card for `p` in zone `to`: `base`'s definition changed by `f`, added to the pool's.
fn custom(g: &mut Game, p: usize, base: &str, to: Zone, f: impl Fn(&mut CardDef)) -> ObjId {
    let mut defs = (*g.defs).clone();
    let mut d = defs[cid(base)].clone();
    d.name = "Test Card".into();
    f(&mut d);
    defs.push(d);
    let k = defs.len() - 1;
    g.defs = std::sync::Arc::new(defs);
    let c = g.add_card(p, k, to);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn attacking(g: &Game, x: ObjId) -> bool {
    g.combat.as_ref().expect("in combat").attackers.contains(&x)
}

fn blocking(g: &Game, x: ObjId) -> bool {
    g.combat.as_ref().expect("in combat").is_blocking(x)
}

fn is_blocked(g: &Game, x: ObjId) -> bool {
    g.combat.as_ref().expect("in combat").is_blocked(x)
}

/// A God for `p` that is a creature only as long as Phyrexian Obliterator, returned second, is there.
fn god(g: &mut Game, p: usize) -> (ObjId, ObjId) {
    supported("Erebos, God of the Dead"); // 5/7, devotion to black five
    let erebos = put(g, p, "Erebos, God of the Dead");
    let four = put(g, p, "Phyrexian Obliterator");
    assert!(g.types_of(erebos).creature);
    (erebos, four)
}

/// Seat 0, with priority, casts `name` at `target`.
fn zap(g: &mut Game, name: &str, target: ObjId) {
    supported(name);
    let c = hand(g, 0, name);
    cast_with(g, c, pick(vec![obj(target)]));
}

/// 40 life each, but `less` for seat `q`.
fn lives(n: usize, q: usize, less: i32) -> Vec<i32> {
    let mut l = vec![40; n];
    l[q] -= less;
    l
}

/// Goes on to seat 0's attacks and declares them, on players or planeswalkers.
fn declare(g: &mut Game, attacks: &[Action]) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attacks {
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// `a` attacks seat `q`.
fn at_player(g: &Game, a: ObjId, q: usize) -> Action {
    if g.multi_combat {
        Action::AttackPlayer(a, q)
    } else {
        Action::Attack(a)
    }
}

/// The blocks (blocker, attacker) of every seat asked; ends with seat 0's priority after them.
fn block(g: &mut Game, blocks: &[(ObjId, ObjId)]) {
    while g.step != Step::DeclareBlockers {
        act(g, Action::PassPriority);
    }
    while let Pending::DeclareBlockers(q) = g.pending {
        for &(blocker, attacker) in blocks {
            if g.obj(blocker).controller == q {
                act(g, Action::Block { blocker, attacker });
            }
        }
        act(g, Action::FinishBlocks);
    }
    assert_eq!((g.step, g.pending), (Step::DeclareBlockers, Pending::Priority(0)));
}

// ---- a creature that stops being one ----

#[test]
fn a_blocker_that_stops_being_a_creature_leaves_combat() {
    // CR 506.4; CR 509.1h: what it blocked stays blocked. CR 702.19e: with trample, all to the player.
    for n in [2, 4] {
        let q = attacked(n);
        for trample in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            if trample {
                g.objects[bears.0 as usize].keyword_counters = Keywords::TRAMPLE;
            }
            let (erebos, four) = god(&mut g, q);
            to_blocked(&mut g, &[bears], &[(erebos, bears)]);
            zap(&mut g, "Murder", four);
            assert!(!g.types_of(erebos).creature);
            assert!(!blocking(&g, erebos) && is_blocked(&g, bears));
            finish_combat(&mut g);
            assert_eq!((damage(&g, bears), damage(&g, erebos)), (0, 0), "{n} seats");
            assert!(alive(&g, bears));
            assert_eq!(life(&g), lives(n, q, if trample { 2 } else { 0 }));
        }
    }
}

#[test]
fn an_attacker_that_stops_being_a_creature_leaves_combat() {
    for n in [2, 4] {
        let q = attacked(n);
        for blocked in [false, true] {
            let mut g = multi(n);
            let (erebos, four) = god(&mut g, 0);
            let crab = put(&mut g, q, "Fortress Crab"); // 1/6
            let blocks: &[_] = if blocked { &[(crab, erebos)] } else { &[] };
            let to = at_player(&g, erebos, q);
            declare(&mut g, &[to]);
            block(&mut g, blocks);
            zap(&mut g, "Murder", four);
            assert!(!attacking(&g, erebos));
            finish_combat(&mut g);
            assert_eq!((damage(&g, erebos), damage(&g, crab)), (0, 0), "{n} seats");
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

#[test]
fn the_other_blocker_takes_all_the_damage() {
    // CR 510.1c.
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Ordinary Bear"); // 4/5
        let (erebos, four) = god(&mut g, q);
        let crab = put(&mut g, q, "Fortress Crab"); // 1/6
        to_blocked(&mut g, &[bear], &[(erebos, bear), (crab, bear)]);
        zap(&mut g, "Murder", four);
        finish_combat(&mut g);
        assert_eq!([bear, erebos, crab].map(|x| damage(&g, x)), [1, 0, 4]);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn an_enchantment_bello_animated_leaves_combat_with_him() {
    supported("Bello, Bard of the Brambles");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bello = put(&mut g, 0, "Bello, Bard of the Brambles");
        let dynamo = put(&mut g, 0, "Thran Dynamo"); // 4/4 on its controller's turn
        let to = at_player(&g, dynamo, q);
        declare(&mut g, &[to]);
        assert!(attacking(&g, dynamo));
        run(&mut g, first);
        zap(&mut g, "Murder", bello);
        assert!(!attacking(&g, dynamo));
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn an_animated_land_whose_effect_ends_leaves_combat() {
    supported("Mutavault");
    for n in [2, 4] {
        let q = attacked(n);
        for blocks in [false, true] {
            let mut g = multi(n);
            let land = put(&mut g, if blocks { q } else { 0 }, "Mutavault");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let turn = g.turn;
            let creature = Some((turn, 2, 2, "", Keywords::NONE));
            g.objects[land.0 as usize].eot_creature = creature;
            if blocks {
                to_blocked(&mut g, &[bears], &[(land, bears)]);
            } else {
                to_blocked(&mut g, &[land], &[]);
            }
            g.objects[land.0 as usize].eot_creature = None; // the effect ends
            act(&mut g, Action::PassPriority);
            assert!(!attacking(&g, land) && !blocking(&g, land));
            // A creature again, it isn't back in combat.
            g.objects[land.0 as usize].eot_creature = creature;
            finish_combat(&mut g);
            assert_eq!((damage(&g, bears), damage(&g, land)), (0, 0), "{n} seats");
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

#[test]
fn a_vehicle_that_stops_being_a_creature_leaves_combat() {
    // Song of the Dryads: "Enchanted permanent is a colorless Forest land."
    supported("Smuggler's Copter");
    supported("Vedalken Orrery");
    for n in [2, 4] {
        let q = attacked(n);
        for blocks in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Vedalken Orrery"); // the Song at instant speed
            let copter = put(&mut g, if blocks { q } else { 0 }, "Smuggler's Copter"); // 3/3
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[copter.0 as usize].eot_creature = Some((g.turn, 3, 3, "Vehicle", Keywords::NONE)); // crewed
            let to = at_player(&g, if blocks { bears } else { copter }, q);
            declare(&mut g, &[to]);
            run(&mut g, first);
            let pairs: &[_] = if blocks { &[(copter, bears)] } else { &[] };
            while g.step != Step::DeclareBlockers {
                act(&mut g, Action::PassPriority);
            }
            while let Pending::DeclareBlockers(p) = g.pending {
                for &(blocker, attacker) in pairs {
                    if p == q {
                        act(&mut g, Action::Block { blocker, attacker });
                    }
                }
                act(&mut g, Action::FinishBlocks);
            }
            run(&mut g, first);
            assert_eq!((g.step, g.pending), (Step::DeclareBlockers, Pending::Priority(0)));
            zap(&mut g, "Song of the Dryads", copter);
            assert!(!g.types_of(copter).creature);
            assert!(!attacking(&g, copter) && !blocking(&g, copter));
            finish_combat(&mut g);
            assert_eq!((damage(&g, bears), damage(&g, copter)), (0, 0), "{n} seats");
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

// ---- what is attacked ----

const JACE: &str = "Jace, the Mind Sculptor";

fn walker(g: &mut Game, q: usize) -> ObjId {
    let w = put(g, q, JACE);
    g.objects[w.0 as usize].loyalty = 5;
    w
}

#[test]
fn an_attacked_planeswalker_that_stops_being_one() {
    // CR 506.4, 506.4c: the attacker stays in combat, attacking neither a player nor a planeswalker.
    supported("Imprisoned in the Moon");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        put(&mut g, 0, "Vedalken Orrery");
        let jace = walker(&mut g, q);
        let bears = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[Action::AttackPlaneswalker(bears, jace)]);
        zap(&mut g, "Imprisoned in the Moon", jace);
        assert!(!g.types_of(jace).planeswalker);
        assert!(attacking(&g, bears));
        finish_combat(&mut g);
        assert_eq!((damage(&g, jace), g.obj(jace).loyalty), (0, 5), "{n} seats");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn an_attacked_planeswalker_that_phases_out() {
    supported("Clever Concealment");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let jace = walker(&mut g, q);
        let bears = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[Action::AttackPlaneswalker(bears, jace)]);
        priority_to(&mut g, q);
        let c = hand(&mut g, q, "Clever Concealment");
        cast_with(&mut g, c, pick(vec![obj(jace)]));
        assert!(!g.battlefield.contains(&jace));
        finish_combat(&mut g);
        assert_eq!(g.obj(jace).loyalty, 5, "{n} seats");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn an_attacked_planeswalker_under_a_new_controller() {
    // CR 506.4: Beguiler of Wills takes a planeswalker that is also a creature.
    supported("Beguiler of Wills");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let beguiler = put(&mut g, 0, "Beguiler of Wills");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let both = custom(&mut g, q, "Memnite", Zone::Battlefield, |d| {
            d.types.planeswalker = true
        });
        g.objects[both.0 as usize].loyalty = 5;
        declare(&mut g, &[Action::AttackPlaneswalker(bears, both)]);
        activate(&mut g, beguiler, 0, Some(both));
        assert_eq!(g.obj(both).controller, 0);
        assert!(attacking(&g, bears));
        finish_combat(&mut g);
        assert_eq!((g.obj(both).loyalty, damage(&g, both)), (5, 0), "{n} seats");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn a_blocking_planeswalker_that_is_attacked_and_stops_being_a_creature() {
    // CR 506.4d: it stops blocking and is still attacked.
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let at_it = put(&mut g, 0, "Grizzly Bears");
        let past_it = put(&mut g, 0, "Grizzly Bears");
        let erebos = custom(&mut g, q, "Erebos, God of the Dead", Zone::Battlefield, |d| {
            d.types.planeswalker = true;
        });
        g.objects[erebos.0 as usize].loyalty = 5;
        let four = put(&mut g, q, "Phyrexian Obliterator");
        let to = at_player(&g, past_it, q);
        declare(&mut g, &[Action::AttackPlaneswalker(at_it, erebos), to]);
        block(&mut g, &[(erebos, past_it)]);
        zap(&mut g, "Murder", four);
        let t = g.types_of(erebos);
        assert!(t.planeswalker && !t.creature);
        assert!(!blocking(&g, erebos) && is_blocked(&g, past_it));
        finish_combat(&mut g);
        assert_eq!(g.obj(erebos).loyalty, 3, "{n} seats: the other one's 2");
        assert_eq!((damage(&g, at_it), damage(&g, past_it)), (0, 0));
        assert_eq!(life(&g), vec![40; n]);
    }
}

// ---- it comes back, and is attacked again ----

/// A 1/6 creature of `p`'s that is also a planeswalker or a battle, so that Cloudshift can take it
/// away and back. Damage to it is marked on it.
fn both(g: &mut Game, p: usize, battle: bool) -> ObjId {
    let x = custom(g, p, "Fortress Crab", Zone::Battlefield, |d| {
        if battle {
            d.types.battle = true;
            d.defense = Some(5);
        } else {
            d.types.planeswalker = true;
            d.loyalty = Some(5);
        }
    });
    let o = &mut g.objects[x.0 as usize];
    if battle {
        o.defense = 5;
    } else {
        o.loyalty = 5;
    }
    x
}

/// Seat `p` exiles its `x` and returns it at once; nothing under that on the stack resolves.
fn flicker(g: &mut Game, p: usize, x: ObjId) {
    supported("Cloudshift");
    priority_to(g, p);
    let (under, zcc) = (g.items.len(), g.obj(x).zcc);
    let c = hand(g, p, "Cloudshift");
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(x)));
    while g.items.len() > under || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert!(alive(g, x) && g.obj(x).zcc != zcc);
}

#[test]
fn what_attacked_it_before_it_left_deals_it_nothing() {
    // CR 506.4c, 400.7. A battle is its controller's, attacked past its protector.
    for n in [2, 4] {
        for battle in [false, true] {
            for leaves in [false, true] {
                let mut g = multi(n);
                let owner = if battle { 0 } else { attacked(n) };
                let x = both(&mut g, owner, battle);
                let bears = put(&mut g, 0, "Grizzly Bears");
                declare(&mut g, &[Action::AttackPlaneswalker(bears, x)]);
                if leaves {
                    flicker(&mut g, owner, x);
                }
                assert!(attacking(&g, bears));
                finish_combat(&mut g);
                let want = if leaves { 0 } else { 2 };
                assert_eq!(damage(&g, x), want, "{n} seats, battle {battle}, {leaves}");
                assert_eq!(life(&g), vec![40; n]);
            }
        }
    }
}

#[test]
fn an_attacker_sent_at_it_again_deals_its_damage() {
    supported("Portal Mage");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let x = both(&mut g, q, false);
        let sent = put(&mut g, 0, "Grizzly Bears");
        let not_sent = put(&mut g, 0, "Ordinary Bear"); // 4/5
        let attacks = [sent, not_sent].map(|a| Action::AttackPlaneswalker(a, x));
        declare(&mut g, &attacks);
        flicker(&mut g, q, x);
        priority_to(&mut g, q);
        let mage = hand(&mut g, q, "Portal Mage");
        let mut asked = false;
        cast_with(&mut g, mage, |g| {
            if matches!(g.decision, Some(Decision::LpPaReselectAttack { attacker }) if attacker == sent) {
                asked = true;
                return Action::Pick(x);
            }
            pick(vec![obj(sent)])(g)
        });
        assert!(asked);
        finish_combat(&mut g);
        assert_eq!(damage(&g, x), 2, "{n} seats: only the one sent at it again");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn a_myriad_copy_attacks_it_after_it_came_back() {
    supported("Scurry of Squirrels");
    let mut g = multi(4);
    let x = both(&mut g, 2, false);
    let bear = put(&mut g, 0, "Ordinary Bear"); // 4/5
    let scurry = put(&mut g, 0, "Scurry of Squirrels");
    let power = g.power(scurry);
    assert!(power > 0 && power != 4);
    declare(
        &mut g,
        &[
            Action::AttackPlayer(scurry, 1),
            Action::AttackPlaneswalker(bear, x),
        ],
    );
    flicker(&mut g, 2, x);
    let mut copies = 0;
    run(&mut g, |g| match g.decision {
        Some(Decision::MyriadCopy { .. }) => Action::Yes,
        Some(Decision::MaMyriadAttack { .. }) => {
            copies += 1;
            // Myriad twice: the first copy attacks it, any other its controller.
            if copies == 1 {
                Action::Pick(x)
            } else {
                Action::ChoosePlayer(2)
            }
        }
        _ => first(g),
    });
    assert!(copies > 0);
    assert_eq!(g.step, Step::DeclareAttackers);
    finish_combat(&mut g);
    assert_eq!(damage(&g, x), power, "the copy's, not the Bear's");
    assert_eq!(g.players[2].life, 40 - (copies - 1) * power);
}

#[test]
fn damage_to_what_it_is_attacking_when_that_is_nothing() {
    for card in ["Cavalcade of Calamity", "Myr Battlesphere"] {
        supported(card);
        for n in [2, 4] {
            for leaves in [false, true] {
                let q = attacked(n);
                let mut g = multi(n);
                let x = both(&mut g, q, false);
                let it = put(&mut g, 0, card);
                let myr = custom(&mut g, 0, "Memnite", Zone::Battlefield, |d| {
                    d.subtypes = vec!["Myr".into()]
                });
                let attacker = if g.types_of(it).creature { it } else { myr };
                declare(&mut g, &[Action::AttackPlaneswalker(attacker, x)]);
                assert_eq!(g.items.len(), 1, "{card}'s trigger");
                if leaves {
                    flicker(&mut g, q, x);
                }
                run(&mut g, |g| {
                    let l = g.legal_actions();
                    if l.contains(&Action::Pick(myr)) {
                        return Action::Pick(myr);
                    }
                    if l.contains(&Action::Yes) {
                        return Action::Yes;
                    }
                    l[0]
                });
                assert_eq!(g.step, Step::DeclareAttackers);
                let want = if leaves { 0 } else { 1 };
                assert_eq!(damage(&g, x), want, "{card}, {n} seats, {leaves}");
                assert_eq!(life(&g), vec![40; n]);
            }
        }
    }
}

#[test]
fn a_ninja_attacks_nothing_as_the_creature_it_replaced() {
    // CR 702.49c, 506.4c. It leaves before ninjutsu is paid for, or before that resolves.
    supported("Yuffie, Materia Hunter"); // 3 power
    for n in [2, 4] {
        for (before, after) in [(false, false), (true, false), (false, true)] {
            let q = attacked(n);
            let mut g = multi(n);
            let x = both(&mut g, q, false);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let ninja = hand(&mut g, 0, "Yuffie, Materia Hunter");
            declare(&mut g, &[Action::AttackPlaneswalker(bears, x)]);
            block(&mut g, &[]);
            if before {
                flicker(&mut g, q, x);
            }
            act(&mut g, Action::ActivateWith(ninja, 0, bears));
            if after {
                flicker(&mut g, q, x);
            }
            settle(&mut g);
            assert!(attacking(&g, ninja));
            finish_combat(&mut g);
            let want = if before || after { 0 } else { 3 };
            assert_eq!(damage(&g, x), want, "{n} seats, {before}, {after}");
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

// ---- several players attacked ----

#[test]
fn one_seats_blocker_leaves_and_the_others_fight_on() {
    for how in ["Slip Out the Back", "Cloudshift", "Unsummon", "god"] {
        for trample in [false, true] {
            let mut g = multi(4);
            let bears = [1, 2, 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
            if trample {
                g.objects[bears[0].0 as usize].keyword_counters = Keywords::TRAMPLE;
            }
            let (goes, four) = if how == "god" {
                god(&mut g, 1)
            } else {
                let x = put(&mut g, 1, "Fortress Crab");
                (x, x)
            };
            let stays = put(&mut g, 2, "Fortress Crab"); // 1/6
            let attacks = [1, 2, 3].map(|q| Action::AttackPlayer(bears[q - 1], q));
            declare(&mut g, &attacks);
            block(&mut g, &[(goes, bears[0]), (stays, bears[1])]);
            if how == "god" {
                zap(&mut g, "Murder", four);
            } else {
                respond(&mut g, 1, how, None, goes);
            }
            assert_eq!(bears.map(|b| is_blocked(&g, b)), [true, true, false], "{how}");
            assert!(!blocking(&g, goes) && blocking(&g, stays), "{how}");
            finish_combat(&mut g);
            let one = if trample { 38 } else { 40 };
            assert_eq!(life(&g), [40, one, 40, 38], "{how}, trample {trample}");
            assert_eq!(bears.map(|b| damage(&g, b)), [0, 1, 0], "{how}");
            assert_eq!(damage(&g, stays), 2, "{how}");
        }
    }
}

#[test]
fn a_regenerated_blocker_among_several_defenders() {
    supported("Twisted Abomination"); // "{B}: Regenerate this creature." 5/3
    let mut g = multi(4);
    let bears = [1, 2, 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let zombie = put(&mut g, 2, "Twisted Abomination");
    let crab = put(&mut g, 3, "Fortress Crab");
    declare(&mut g, &[1, 2, 3].map(|q| Action::AttackPlayer(bears[q - 1], q)));
    block(&mut g, &[(zombie, bears[1]), (crab, bears[2])]);
    priority_to(&mut g, 2);
    activate(&mut g, zombie, 0, None);
    priority_to(&mut g, 0);
    zap(&mut g, "Murder", zombie);
    assert!(alive(&g, zombie) && !blocking(&g, zombie));
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 38, 40, 40]);
    assert_eq!(bears.map(|b| damage(&g, b)), [0, 0, 1]);
    assert_eq!((damage(&g, zombie), damage(&g, crab)), (0, 2));
}

#[test]
fn an_attacker_leaves_and_the_other_players_are_still_attacked() {
    let mut g = multi(4);
    let (erebos, four) = god(&mut g, 0);
    let bears = [2, 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let crab = put(&mut g, 2, "Fortress Crab");
    declare(
        &mut g,
        &[
            Action::AttackPlayer(erebos, 1),
            Action::AttackPlayer(bears[0], 2),
            Action::AttackPlayer(bears[1], 3),
        ],
    );
    block(&mut g, &[(crab, bears[0])]);
    zap(&mut g, "Murder", four);
    assert_eq!(
        [erebos, bears[0], bears[1]].map(|x| attacking(&g, x)),
        [false, true, true]
    );
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 40, 40, 38]);
    assert_eq!((damage(&g, crab), damage(&g, bears[0])), (2, 1));
}
