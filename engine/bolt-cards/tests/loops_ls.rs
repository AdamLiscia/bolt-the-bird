//! Lane LS: loop shortcuts (CR 732) and "activate N times" (`bolt_core::loops`).
//!
//! Each scenario is a hand-built CMD board played through `legal_actions` / `apply` the way a seat
//! would, with every move fed to a `Loops` tracker (`Loops::before` / `Loops::after`, as bolt-py's
//! `step` does when loops are on).
#![allow(dead_code)]

use bolt_cards::set;
use bolt_core::loops::{at_anchor, measure, BatchStatus, Count, Loops};
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};

fn cid(name: &str) -> usize {
    let s = set("CMD").unwrap();
    let i = s
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
    assert!(s.supported[i], "{name} isn't supported");
    i
}

const GREEN: u8 = 4;
const COLORLESS: u8 = 5;
const BLUE: u8 = 1;
const BLACK: u8 = 2;

/// Supported nonland fillers for libraries (none of them a combo piece here).
fn fillers(n: usize) -> Vec<usize> {
    let s = set("CMD").unwrap();
    (0..s.oracle.len())
        .map(|k| s.card_number(k))
        .filter(|&i| {
            s.is_supported(i)
                && s.defs[i].types.creature
                && s.defs[i].activated.is_empty()
                && s.defs[i].triggers.is_empty()
        })
        .take(n)
        .collect()
}

/// Player 0's first main phase, turn 3; 40 life each; `setup` runs before the turn starts.
fn board_with(setup: impl FnOnce(&mut Game)) -> Game {
    let mut g = Game::empty(set("CMD").unwrap().defs.clone(), 7, 0);
    g.auto_pass = false;
    for p in 0..2 {
        g.players[p].life = 40;
        for c in fillers(20) {
            g.add_card(p, c, Zone::Library);
        }
    }
    setup(&mut g);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).unwrap();
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// One move, legal-checked, fed to the tracker.
fn act(g: &mut Game, t: &mut Loops, a: Action) {
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered; legal: {:?} (pending {:?})",
        g.legal_actions(),
        g.pending
    );
    t.before(g, a);
    let ev = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
    t.after(g, &ev);
}

/// Passes (both seats) until the stack is empty, answering decisions and targets from `answers`.
fn settle(g: &mut Game, t: &mut Loops, answers: &[Action]) {
    let mut answers = answers.iter();
    while !g.is_over() {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = *answers
                    .next()
                    .unwrap_or_else(|| panic!("no answer for {:?} / {:?}", g.pending, g.legal_actions()));
                act(g, t, a);
            }
            Pending::Priority(_) if !g.items.is_empty() || !g.triggered.is_empty() => {
                act(g, t, Action::PassPriority)
            }
            _ => break,
        }
    }
    assert!(answers.next().is_none(), "unused answers");
}

fn offers(g: &Game, t: &Loops) -> Vec<u32> {
    t.offers(g, 0).iter().map(|l| l.id).collect()
}

// ---- 1. Adam's Practice case: Raggadragga + Temur Sabertooth + Viridian Joiner + a 7-drop ----

struct Ragga {
    joiner: ObjId,
    sabertooth: ObjId,
    cactuar: ObjId,
}

/// Raggadragga, Temur Sabertooth, Viridian Joiner (power 9: 1 + Raggadragga's 2 + six counters)
/// and Jumbo Cactuar ({5}{G}{G}) in play; player 0 taps mana by hand.
fn ragga_board() -> (Game, Ragga) {
    let mut ids = Vec::new();
    let mut g = board_with(|g| {
        put(g, 0, "Raggadragga, Goreguts Boss");
        ids.push(put(g, 0, "Viridian Joiner"));
        ids.push(put(g, 0, "Temur Sabertooth"));
        ids.push(put(g, 0, "Jumbo Cactuar"));
        for _ in 0..3 {
            put(g, 1, "Forest");
        }
    });
    g.objects[ids[0].0 as usize].counters = 6;
    g.manual_mana[0] = true;
    (
        g,
        Ragga {
            joiner: ids[0],
            sabertooth: ids[1],
            cactuar: ids[2],
        },
    )
}

/// The Jumbo Cactuar card now (hand or battlefield): the one the cycle bounces and recasts.
fn cactuar_now(g: &Game) -> ObjId {
    let def = cid("Jumbo Cactuar");
    *g.battlefield
        .iter()
        .chain(&g.players[0].hand)
        .find(|&&c| g.obj(c).def == def && !g.obj(c).copy_token)
        .expect("Jumbo Cactuar")
}

/// One cycle: tap the Joiner for its power in {G}, Sabertooth returns the Cactuar, recast it (7
/// mana spent: Raggadragga untaps the Joiner and gives it +7/+7).
fn ragga_cycle(g: &mut Game, t: &mut Loops, r: &Ragga) {
    act(g, t, Action::TapForMana(r.joiner, GREEN));
    act(g, t, Action::Activate(r.sabertooth, 0));
    let cactuar = cactuar_now(g);
    settle(g, t, &[Action::Pick(cactuar)]);
    let cactuar = cactuar_now(g);
    assert_eq!(g.obj(cactuar).zone, Zone::Hand);
    act(g, t, Action::Cast(cactuar));
    settle(g, t, &[Action::Target(Target::Object(r.joiner))]);
    assert!(!g.obj(r.joiner).tapped, "Raggadragga untapped the Joiner");
}

#[test]
fn ragga_loop_is_detected_with_its_delta() {
    let (mut g, r) = ragga_board();
    let mut t = Loops::new(&[0], &[]);
    assert!(offers(&g, &t).is_empty());
    ragga_cycle(&mut g, &mut t, &r);
    // The first cycle starts with a Cactuar that isn't summoning sick and ends with a fresh one: not
    // the same position yet.
    assert!(offers(&g, &t).is_empty(), "{:?}", t.loops);
    ragga_cycle(&mut g, &mut t, &r);
    let o = t.offers(&g, 0);
    assert_eq!(o.len(), 1, "detected after the second cycle");
    let l = o[0];
    eprintln!("{}", l.json());
    assert_eq!(
        l.cards[..3],
        ["Viridian Joiner", "Temur Sabertooth", "Jumbo Cactuar"]
    );
    assert!(l.cards.contains(&"Raggadragga, Goreguts Boss".to_string()));
    assert_eq!(
        l.key_names(),
        "Jumbo Cactuar|Raggadragga, Goreguts Boss|Temur Sabertooth|Viridian Joiner"
    );
    let d = &l.delta;
    assert_eq!(d.perms[&("Viridian Joiner".to_string(), 0)][0], 7, "+7 power");
    assert_eq!(d.mana(0), 7, "the second cycle made 16 and spent 9");
    assert!(l.unbounded());
    assert_eq!(l.delta.text(0), "+7 mana (G), +7 power on Viridian Joiner");
    assert_eq!(t.found.len(), 1, "one loop-found event");
}

/// Detects the loop (two cycles by hand) and returns its id.
fn ragga_detected() -> (Game, Loops, Ragga, u32) {
    let (mut g, r) = ragga_board();
    let mut t = Loops::new(&[0], &[]);
    ragga_cycle(&mut g, &mut t, &r);
    ragga_cycle(&mut g, &mut t, &r);
    let id = offers(&g, &t)[0];
    (g, t, r, id)
}

/// Runs a batch, answering the opponent's one window with a pass, as their pilot would.
fn batch(g: &mut Game, t: &mut Loops) -> bolt_core::loops::BatchResult {
    let mut log = Vec::new();
    let mut r = t.run(g, &mut log);
    while r.status == BatchStatus::Waiting {
        assert_eq!(g.chooser(), r.waiting_on, "a real priority window");
        assert!(g.legal_actions().contains(&Action::PassPriority));
        r = t.window_pass(g, &mut log);
    }
    r
}

#[test]
fn ragga_repeat_ten_gives_ten_times_the_power_and_stays_offered() {
    let (mut g, mut t, r, id) = ragga_detected();
    let power = g.power(r.joiner);
    let pool = g.players[0].pool.len() as i64;
    let spells = g.spells_cast[0];
    t.start_repeat(&g, 0, id, Count::N(10)).unwrap();
    let res = batch(&mut g, &mut t);
    eprintln!("{}", res.json());
    assert_eq!(res.status, BatchStatus::Done);
    assert_eq!(res.done, 10);
    assert_eq!(g.power(r.joiner), power + 70, "exactly 10 x +7 power");
    assert_eq!(g.spells_cast[0], spells + 10, "ten real casts");
    // Mana grows by 7 more each cycle: the cycle k after the two by hand nets 7k.
    let made: i64 = (3..=12).map(|k| 7 * (k - 1)).sum();
    assert_eq!(g.players[0].pool.len() as i64, pool + made);
    assert_eq!(res.total.perms[&("Viridian Joiner".to_string(), 0)][0], 70);
    assert!(res.offer_again);
    assert_eq!(offers(&g, &t), vec![id], "still live: go 10, look, then 10 more");
    t.start_repeat(&g, 0, id, Count::N(10)).unwrap();
    let res = batch(&mut g, &mut t);
    assert_eq!(res.done, 10);
    assert_eq!(g.power(r.joiner), power + 140);
}

#[test]
fn ragga_until_dead_isnt_offered_and_max_safe_stops_at_its_cap() {
    let (mut g, mut t, r, id) = ragga_detected();
    assert!(
        t.start_repeat(&g, 0, id, Count::UntilDead).is_err(),
        "nothing hurts the opponent"
    );
    let power = g.power(r.joiner);
    t.max_iterations = 40;
    t.start_repeat(&g, 0, id, Count::MaxSafe).unwrap();
    let res = batch(&mut g, &mut t);
    eprintln!("{:?} {} {}", res.reason, res.done, res.text);
    assert_eq!(res.status, BatchStatus::Stopped);
    assert_eq!((res.reason, res.done), (Some("iteration_cap"), 40));
    assert_eq!(g.power(r.joiner), power + 7 * res.done as i32);
    assert!(!g.is_over());
}

#[test]
fn ragga_record_and_done_offers_the_same_repeat() {
    let (mut g, r) = ragga_board();
    let mut t = Loops::new(&[0], &[]);
    ragga_cycle(&mut g, &mut t, &r); // the Cactuar is fresh from here on
    t.record_start(&g, 0).unwrap();
    // Done before the board is back: refused, with why.
    act(&mut g, &mut t, Action::TapForMana(r.joiner, GREEN));
    let err = t.record_done(&g, 0).unwrap_err();
    assert_eq!(err.0, "start_mismatch", "{err:?}");
    assert!(err.1.contains("Viridian Joiner"), "{}", err.1);
    // A fresh recording of a whole cycle.
    let (mut g, r) = ragga_board();
    let mut t = Loops::new(&[0], &[]);
    ragga_cycle(&mut g, &mut t, &r);
    t.record_start(&g, 0).unwrap();
    ragga_cycle(&mut g, &mut t, &r);
    let i = t.record_done(&g, 0).unwrap();
    assert_eq!(t.loops[i].delta.perms[&("Viridian Joiner".to_string(), 0)][0], 7);
    let id = t.loops[i].id;
    assert_eq!(offers(&g, &t), vec![id]);
    let power = g.power(r.joiner);
    t.start_repeat(&g, 0, id, Count::N(5)).unwrap();
    assert_eq!(batch(&mut g, &mut t).done, 5);
    assert_eq!(g.power(r.joiner), power + 35);
}

#[test]
fn ragga_opponent_response_ends_the_batch_and_the_partial_cycle_stays() {
    let (mut g, mut t, _r, id) = ragga_detected();
    t.start_repeat(&g, 0, id, Count::N(10)).unwrap();
    let mut log = Vec::new();
    let res = t.run(&mut g, &mut log);
    assert_eq!(res.status, BatchStatus::Waiting);
    assert_eq!(res.waiting_on, Some(1));
    assert!(!g.items.is_empty(), "the Sabertooth ability is on the stack");
    let res = t.opponent_acted(&g, &mut log);
    assert_eq!(res.reason, Some("opponent_responded"));
    assert_eq!(res.done, 0);
    assert!(t.batch.is_none());
    assert!(!g.items.is_empty(), "nothing undone: their response is real");
}

#[test]
fn ragga_unmatched_step_rolls_back_cleanly() {
    let (mut g, mut t, r, id) = ragga_detected();
    // Same position, but the Joiner is back to power 3 and the pool is empty: the Sabertooth can
    // be paid, the recast can't. The iteration is undone and the batch says why.
    g.objects[r.joiner.0 as usize].counters = 0;
    g.until_eot.clear(); // Raggadragga's +7/+7s
    g.players[0].pool.clear();
    assert_eq!(
        t.offers(&g, 0).len(),
        1,
        "power and mana aren't part of the position"
    );
    let before = g.clone();
    t.start_repeat(&g, 0, id, Count::N(5)).unwrap();
    let res = batch(&mut g, &mut t);
    eprintln!("{}", res.json());
    assert_eq!(res.reason, Some("step_unmatched"));
    assert_eq!(res.done, 0);
    assert!(res.text.contains("Cast Jumbo Cactuar"), "{}", res.text);
    assert_eq!(g.objects, before.objects, "rolled back");
    assert_eq!(g.players, before.players);
    assert_eq!(g.rng_state(), before.rng_state());
}

// ---- 2. Necropotence: activate N times, with the safety stop at low life ----

fn necro_board(life: i32) -> (Game, ObjId) {
    let mut n = None;
    let mut g = board_with(|g| {
        n = Some(put(g, 0, "Necropotence"));
    });
    g.players[0].life = life;
    (g, n.unwrap())
}

fn run_activate(g: &mut Game, t: &mut Loops, a: Action, n: Count) -> bolt_core::loops::BatchResult {
    t.start_activate(g, 0, a, n).unwrap();
    batch(g, t)
}

#[test]
fn necropotence_activate_ten_times() {
    let (mut g, necro) = necro_board(40);
    let mut t = Loops::new(&[0], &[]);
    let a = Action::Activate(necro, 0);
    let legal = g.legal_actions();
    let i = legal
        .iter()
        .position(|&x| x == a)
        .expect("its ability is offered");
    assert_eq!(t.activatable(&g, 0, &legal), vec![i]);
    let lib = g.players[0].library.len();
    let res = run_activate(&mut g, &mut t, a, Count::N(10));
    eprintln!("{}", res.json());
    assert_eq!((res.status, res.done), (BatchStatus::Done, 10));
    assert_eq!(g.players[0].life, 30);
    assert_eq!(g.players[0].library.len(), lib - 10);
    assert_eq!(g.exile.len(), 10, "ten cards exiled face down");
    assert_eq!(
        res.delta.as_ref().unwrap().text(0),
        "you \u{2212}1 life, you \u{2212}1 cards in library"
    );
    assert!(at_anchor(&g, 0));
    assert!(t.found.is_empty(), "activate N isn't a loop-found event");
    assert!(t.offers(&g, 0).is_empty(), "nor a loop offer");
}

#[test]
fn necropotence_max_safe_stops_before_zero_life() {
    let (mut g, necro) = necro_board(5);
    let mut t = Loops::new(&[0], &[]);
    let res = run_activate(&mut g, &mut t, Action::Activate(necro, 0), Count::MaxSafe);
    assert_eq!(res.reason, Some("unsafe_life"), "{}", res.json());
    assert_eq!(res.done, 4);
    assert_eq!(g.players[0].life, 1);
    assert!(!g.is_over());
    // A number past the safe point stops at the same place.
    let (mut g, necro) = necro_board(3);
    let mut t = Loops::new(&[0], &[]);
    let res = run_activate(&mut g, &mut t, Action::Activate(necro, 0), Count::N(10));
    assert_eq!(
        (res.reason, res.done, g.players[0].life),
        (Some("unsafe_life"), 2, 1)
    );
}

#[test]
fn necropotence_max_safe_stops_before_the_library_runs_out() {
    let (mut g, necro) = necro_board(40);
    let mut t = Loops::new(&[0], &[]);
    let res = run_activate(&mut g, &mut t, Action::Activate(necro, 0), Count::MaxSafe);
    assert_eq!(res.reason, Some("unsafe_library"), "{}", res.json());
    assert_eq!(res.done, 19, "twenty cards: the twentieth would empty it");
    assert_eq!(g.players[0].library.len(), 1);
}

// ---- 3. Not offered: draws, randomness, an opponent's choice ----

#[test]
fn a_loop_that_draws_is_not_offered() {
    let (mut g, r) = ragga_board();
    put(&mut g, 0, "Beast Whisperer"); // whenever you cast a creature spell, draw a card
    let mut t = Loops::new(&[0], &[]);
    for _ in 0..3 {
        ragga_cycle(&mut g, &mut t, &r);
    }
    assert!(t.loops.is_empty() && t.found.is_empty());
    assert!(offers(&g, &t).is_empty());
    // Recording it says why.
    t.record_start(&g, 0).unwrap();
    ragga_cycle(&mut g, &mut t, &r);
    let err = t.record_done(&g, 0).unwrap_err();
    assert_eq!(err.0, "not_a_loop");
    assert!(err.1.contains("drawn"), "{}", err.1);
}

#[test]
fn a_loop_with_coin_flips_is_not_offered() {
    let (mut g, r) = ragga_board();
    put(&mut g, 0, "Mirror March"); // a creature entering: flip coins
    let mut t = Loops::new(&[0], &[]);
    for _ in 0..3 {
        ragga_cycle(&mut g, &mut t, &r);
    }
    assert!(
        t.loops.is_empty(),
        "{:?}",
        t.loops.iter().map(|l| l.json()).collect::<Vec<_>>()
    );
    t.record_start(&g, 0).unwrap();
    ragga_cycle(&mut g, &mut t, &r);
    let err = t.record_done(&g, 0).unwrap_err();
    assert!(err.1.contains("random"), "{}", err.1);
}

#[test]
fn an_opponents_choice_resets_the_trail() {
    let (mut g, r) = ragga_board();
    let mut t = Loops::new(&[0], &[]);
    ragga_cycle(&mut g, &mut t, &r);
    t.record_start(&g, 0).unwrap();
    // The opponent taps a Forest for mana in response to the Sabertooth (a choice of theirs).
    g.manual_mana[1] = true;
    act(&mut g, &mut t, Action::TapForMana(r.joiner, GREEN));
    act(&mut g, &mut t, Action::Activate(r.sabertooth, 0));
    act(&mut g, &mut t, Action::PassPriority);
    let forest = g
        .battlefield
        .iter()
        .copied()
        .find(|&c| g.obj(c).controller == 1)
        .unwrap();
    act(&mut g, &mut t, Action::TapForMana(forest, GREEN));
    let err = t.record_done(&g, 0).unwrap_err();
    assert!(err.1.contains("another player"), "{err:?}");
}

// ---- 4. The engine's free-activation cap is lifted inside a batch only ----

/// The Ragga loop with Lightning Greaves re-equipped (Equip {0}, a free ability) each cycle.
fn ragga_greaves_cycle(g: &mut Game, t: &mut Loops, r: &Ragga, greaves: ObjId) {
    ragga_cycle(g, t, r);
    let cactuar = cactuar_now(g);
    act(g, t, Action::Activate(greaves, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, t, Action::Target(Target::Object(cactuar)));
    }
    settle(g, t, &[]);
    assert_eq!(g.obj(greaves).attached_to.map(|a| a.0), Some(cactuar));
}

#[test]
fn free_equip_is_capped_at_twenty_outside_a_batch() {
    let (mut g, _r) = ragga_board();
    let a = put(&mut g, 0, "Lightning Greaves");
    let x = g
        .battlefield
        .iter()
        .copied()
        .find(|&c| g.name_of(c) == "Viridian Joiner")
        .unwrap();
    let y = g
        .battlefield
        .iter()
        .copied()
        .find(|&c| g.name_of(c) == "Jumbo Cactuar")
        .unwrap();
    let mut t = Loops::new(&[0], &[]);
    let mut n = 0;
    while g.legal_actions().contains(&Action::Activate(a, 0)) {
        act(&mut g, &mut t, Action::Activate(a, 0));
        let to = if n % 2 == 0 { x } else { y };
        act(&mut g, &mut t, Action::Target(Target::Object(to)));
        settle(&mut g, &mut t, &[]);
        n += 1;
        assert!(n <= 30);
    }
    assert_eq!(n, 20, "MAX_FREE_ACTIVATIONS");
    assert!(!g.loop_batch);
}

#[test]
fn a_free_ability_loop_runs_fifty_times_in_a_batch() {
    let (mut g, r) = ragga_board();
    let greaves = put(&mut g, 0, "Lightning Greaves");
    let mut t = Loops::new(&[0], &[]);
    for _ in 0..3 {
        ragga_greaves_cycle(&mut g, &mut t, &r, greaves);
    }
    let id = *offers(&g, &t).last().expect("detected");
    let power = g.power(r.joiner);
    t.start_repeat(&g, 0, id, Count::N(50)).unwrap();
    let res = batch(&mut g, &mut t);
    assert_eq!((res.status, res.done), (BatchStatus::Done, 50), "{}", res.json());
    assert_eq!(g.power(r.joiner), power + 350);
    assert!(!g.loop_batch, "the caps are back after the batch");
    assert!(
        !g.legal_actions().contains(&Action::Activate(greaves, 0)),
        "53 equips this turn: capped again outside the batch"
    );
}

// ---- 5. Off: nothing changes ----

#[test]
fn without_a_tracker_nothing_changes() {
    let (g0, r) = ragga_board();
    let (mut a, mut b) = (g0.clone(), g0.clone());
    assert!(!a.loop_batch, "off by default");
    let mut t = Loops::new(&[0], &[1]);
    let mut none = Loops::new(&[], &[]);
    for _ in 0..3 {
        ragga_cycle(&mut a, &mut t, &r);
        ragga_cycle(&mut b, &mut none, &r);
        assert_eq!(a.legal_actions(), b.legal_actions());
        assert_eq!(a.objects, b.objects);
        assert_eq!(a.rng_state(), b.rng_state());
    }
    assert!(!t.loops.is_empty() && none.loops.is_empty());
}
