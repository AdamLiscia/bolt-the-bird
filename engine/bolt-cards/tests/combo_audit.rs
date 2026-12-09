//! Combo audit (lane S, 2026-11-30): the cEDH win lines of Kenrith (lowgame_all deck 426) and
//! Time's Ral (playgroup_all deck 189), each set up on a hand-built board and played through
//! `legal_actions` / `apply` as a seat would, with manual mana and with automatic payment (the net's
//! and the bots' mode: TapForMana is offered once an untap loop can use it, `Game::loop_mana_moves`).
#![allow(dead_code)]

use bolt_cards::set;
use bolt_core::rng::Rng;
use bolt_core::{baseline, Action, Game, ObjId, Outcome, Pending, Step, Target, Zone};

fn cid(name: &str) -> usize {
    let s = set("CMD").unwrap();
    let i = s
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"));
    assert!(s.supported[i], "{name} isn't supported");
    i
}

thread_local! {
    /// Moves made through [`act`] on this test's thread: what a seat would spend on the line.
    static MOVES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn moves() -> usize {
    MOVES.with(|m| m.get())
}

/// The per-turn move cap self-play calls a loop (`src/bolt/play_runner.py`, `BOLT_TURN_MOVES`).
const TURN_MOVES: usize = 1500;

/// Asserts the line took fewer moves than self-play's per-turn cap, and says how many.
fn within_turn_cap(line: &str) {
    let n = moves();
    eprintln!("{line}: {n} moves");
    assert!(n < TURN_MOVES, "{line}: {n} moves, over BOLT_TURN_MOVES");
}

fn act(g: &mut Game, a: Action) {
    MOVES.with(|m| m.set(m.get() + 1));
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered; legal: {:?} (pending {:?})",
        g.legal_actions(),
        g.pending
    );
    g.apply(a).unwrap_or_else(|e| panic!("{e}"));
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// `n` distinct supported nonland card names from the pool, none of them a combo piece here.
fn fillers(n: usize) -> Vec<&'static str> {
    let s = set("CMD").unwrap();
    let skip = [
        "Thassa's Oracle",
        "Demonic Consultation",
        "Tainted Pact",
        "Laboratory Maniac",
        "Jace, Wielder of Mysteries",
    ];
    s.oracle
        .iter()
        .enumerate()
        .map(|(k, o)| (s.card_number(k), o))
        .filter(|(i, o)| s.is_supported(*i) && !s.defs[*i].types.land && !skip.contains(&o.name.as_str()))
        .map(|(_, o)| o.name.as_str())
        .take(n)
        .collect()
}

/// A 40-life game on the CMD pool at player 0's first main phase on turn 3, no lands, each library
/// `lib` distinct cards (so a draw step can't deck anyone by accident).
fn board(lib: usize) -> Game {
    board_with(lib, |_| {})
}

/// [`board`], with `setup` run before the turn starts (so its creatures aren't summoning sick).
fn board_with(lib: usize, setup: impl FnOnce(&mut Game)) -> Game {
    let mut g = Game::empty(set("CMD").unwrap().defs.clone(), 7, 0);
    g.auto_pass = false;
    for p in 0..2 {
        g.players[p].life = 40;
        for name in fillers(lib) {
            g.add_card(p, cid(name), Zone::Library);
        }
    }
    setup(&mut g);
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Passes priority until the stack is empty or a decision is pending.
fn settle(g: &mut Game) {
    while !g.is_over() && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
        act(g, Action::PassPriority);
    }
}

fn won(g: &Game, p: usize) -> bool {
    g.result == Some(Outcome::Winner(p))
}

// ---- 1. Thassa's Oracle + Demonic Consultation / Tainted Pact ----

/// Casts Thassa's Oracle and stops with its enters trigger on the stack, player 0 holding priority.
fn oracle_trigger_on_the_stack(g: &mut Game) -> ObjId {
    let oracle = hand(g, 0, "Thassa's Oracle");
    act(g, Action::Cast(oracle));
    act(g, Action::PassPriority); // both pass: the Oracle resolves
    act(g, Action::PassPriority);
    assert_eq!(g.obj(oracle).zone, Zone::Battlefield);
    assert_eq!(g.items.len(), 1, "its enters trigger");
    assert_eq!(g.pending, Pending::Priority(0));
    oracle
}

#[test]
fn oracle_with_consultation_in_response_wins() {
    let mut g = board(30);
    for land in ["Island", "Island", "Swamp"] {
        put(&mut g, 0, land);
    }
    oracle_trigger_on_the_stack(&mut g);
    let dc = hand(&mut g, 0, "Demonic Consultation");
    act(&mut g, Action::Cast(dc));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    // Choose a card name: `No` names one that isn't in the library, so all of it is exiled.
    act(&mut g, Action::No);
    assert!(g.players[0].library.is_empty(), "the whole library exiled");
    assert!(!g.is_over(), "not yet: the Oracle's trigger is still waiting");
    settle(&mut g);
    assert!(won(&g, 0), "devotion 2 >= 0 cards: {:?}", g.result);
    within_turn_cap("oracle + consultation");
}

#[test]
fn oracle_with_tainted_pact_in_response_wins() {
    let mut g = board(30);
    for land in ["Island", "Island", "Swamp", "Island"] {
        put(&mut g, 0, land);
    }
    oracle_trigger_on_the_stack(&mut g);
    let tp = hand(&mut g, 0, "Tainted Pact");
    let cards = g.players[0].library.len();
    act(&mut g, Action::Cast(tp));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    // A singleton library: decline every card until none is left.
    let mut asked = 0;
    while matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::No);
        asked += 1;
    }
    assert_eq!(asked, cards, "one question per card");
    assert!(g.players[0].library.is_empty());
    settle(&mut g);
    assert!(won(&g, 0), "{:?}", g.result);
    within_turn_cap("oracle + tainted pact");
}

// ---- 2. Devoted Druid + Vizier of Remedies, Walking Ballista ----

const GREEN: u8 = 4;

fn druid_board(manual: bool) -> (Game, ObjId) {
    let mut druid = None;
    let mut g = board_with(10, |g| {
        druid = Some(put(g, 0, "Devoted Druid"));
        put(g, 0, "Vizier of Remedies");
    });
    g.manual_mana[0] = manual;
    (g, druid.unwrap())
}

/// The Druid's "Put a -1/-1 counter on this creature: Untap this creature." (its only activated
/// ability; "{T}: Add {G}" is its mana ability).
const DRUID_UNTAP: usize = 0;
/// Walking Ballista's "Remove a +1/+1 counter from this creature: It deals 1 damage to any target."
const BALLISTA_PING: usize = 1;

/// Loops the Druid `n` times: tap for {G}, then untap it (Vizier: no -1/-1 counter is put on it).
fn druid_loops(g: &mut Game, druid: ObjId, n: usize) {
    for _ in 0..n {
        act(g, Action::TapForMana(druid, GREEN));
        act(g, Action::Activate(druid, DRUID_UNTAP));
        settle(g);
    }
}

/// Pings player 1 with the Ballista until it has no counters left or the game ends.
fn ping_out(g: &mut Game, ballista: ObjId) {
    while !g.is_over() && g.obj(ballista).counters > 0 {
        act(g, Action::Activate(ballista, BALLISTA_PING));
        if matches!(g.pending, Pending::ChooseTarget(0)) {
            act(g, Action::Target(Target::Player(1)));
        }
        settle(g);
    }
}

/// Walking Ballista's "{4}: Put a +1/+1 counter on this creature."
const BALLISTA_PUMP: usize = 0;

/// The biggest X offered for `card` now.
fn max_x(g: &Game, card: ObjId) -> u8 {
    g.legal_actions()
        .iter()
        .filter_map(|a| match *a {
            Action::CastX(c, x) if c == card => Some(x),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn druid_and_vizier_with_manual_mana_make_unbounded_green_and_ballista_wins() {
    let (mut g, druid) = druid_board(true);
    druid_loops(&mut g, druid, 100);
    assert_eq!(g.players[0].pool.len(), 100, "{{G}} x100 floating");
    assert_eq!(g.obj(druid).counters, 0, "Vizier: no -1/-1 counters");
    let ballista = hand(&mut g, 0, "Walking Ballista");
    // X is offered only up to 30 (game.rs, `cast_modes`: `.min(30)`), whatever the pool holds.
    assert_eq!(max_x(&g, ballista), 30);
    act(&mut g, Action::CastX(ballista, 30));
    settle(&mut g);
    assert_eq!(g.obj(ballista).counters, 30);
    // The rest of the 40 through its {4} ability, paid from the 40 {G} left.
    for _ in 0..10 {
        act(&mut g, Action::Activate(ballista, BALLISTA_PUMP));
        settle(&mut g);
    }
    assert_eq!(g.obj(ballista).counters, 40);
    ping_out(&mut g, ballista);
    assert!(won(&g, 0), "40 pings at 40 life: {:?}", g.result);
    within_turn_cap("druid + vizier (manual mana)");
}

#[test]
fn druid_and_vizier_with_auto_pay_make_unbounded_green_and_ballista_wins() {
    // Automatic payment offers TapForMana on a mana source that can untap itself (the Druid), and on
    // every source once an effect has untapped one this turn (`Game::loop_mana_moves`).
    let (mut g, druid) = druid_board(false);
    let forest = put(&mut g, 0, "Forest");
    let taps = |g: &Game| -> Vec<Action> {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::TapForMana(..)))
            .collect()
    };
    assert_eq!(
        taps(&g),
        vec![Action::TapForMana(druid, GREEN)],
        "the Druid's only, not the Forest's"
    );
    druid_loops(&mut g, druid, 1);
    assert_eq!(g.mana_untapped_turn[0], Some(g.turn));
    assert!(
        taps(&g).contains(&Action::TapForMana(forest, GREEN)),
        "every source now"
    );
    druid_loops(&mut g, druid, 99);
    assert_eq!(g.players[0].pool.len(), 100, "{{G}} x100 floating");
    assert_eq!(g.obj(druid).counters, 0, "Vizier: no -1/-1 counters");
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 30));
    settle(&mut g);
    for _ in 0..10 {
        act(&mut g, Action::Activate(ballista, BALLISTA_PUMP));
        settle(&mut g);
    }
    assert_eq!(g.obj(ballista).counters, 40);
    ping_out(&mut g, ballista);
    assert!(won(&g, 0), "40 pings at 40 life: {:?}", g.result);
    within_turn_cap("druid + vizier (auto pay)");
}

// ---- 3. Isochron Scepter + Dramatic Reversal + Sol Ring + Arcane Signet ----

/// Makes Kenrith (WUBRG) player 0's commander, so Arcane Signet makes mana.
fn kenrith_commander(g: &mut Game) {
    let k = g.add_card(0, cid("Kenrith, the Returned King"), Zone::Command);
    g.commanders[0] = Some(k);
}

const COLORLESS: u8 = 5;

struct Scepter {
    scepter: ObjId,
    sol: ObjId,
    signet: ObjId,
}

/// Sol Ring and Arcane Signet in play, Isochron Scepter cast (from two Wastes) with Dramatic
/// Reversal imprinted.
fn scepter_board(manual: bool) -> (Game, Scepter) {
    scepter_board_with(manual, &[])
}

/// [`scepter_board`] with `extra` permanents in play too.
fn scepter_board_with(manual: bool, extra: &[&str]) -> (Game, Scepter) {
    let mut ids = Vec::new();
    let mut g = board_with(10, |g| {
        kenrith_commander(g);
        for name in ["Sol Ring", "Arcane Signet", "Wastes", "Wastes"] {
            ids.push(put(g, 0, name));
        }
        for name in extra {
            put(g, 0, name);
        }
    });
    g.manual_mana[0] = true;
    let reversal = hand(&mut g, 0, "Dramatic Reversal");
    let scepter = hand(&mut g, 0, "Isochron Scepter");
    act(&mut g, Action::TapForMana(ids[2], COLORLESS));
    act(&mut g, Action::TapForMana(ids[3], COLORLESS));
    act(&mut g, Action::Cast(scepter));
    settle(&mut g);
    act(&mut g, Action::Pick(reversal)); // imprint it
    settle(&mut g);
    assert_eq!(g.obj(reversal).zone, Zone::Exile);
    g.manual_mana[0] = manual;
    let s = Scepter {
        scepter,
        sol: ids[0],
        signet: ids[1],
    };
    (g, s)
}

/// One Scepter loop: (manual mana: tap both rocks first), activate the Scepter, cast the copy of
/// Dramatic Reversal, and let it untap everything.
fn scepter_loop(g: &mut Game, s: &Scepter, manual: bool) {
    if manual {
        act(g, Action::TapForMana(s.sol, COLORLESS));
        act(g, Action::TapForMana(s.signet, GREEN));
    }
    act(g, Action::Activate(s.scepter, 0));
    settle(g);
    assert_eq!(g.pending, Pending::FreeCast(0));
    let copy = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Cast(c) => Some(c),
            _ => None,
        })
        .expect("the copy is offered");
    act(g, Action::Cast(copy));
    settle(g);
    assert!(g.is_over() || !g.obj(s.scepter).tapped && !g.obj(s.sol).tapped && !g.obj(s.signet).tapped);
}

#[test]
fn scepter_reversal_with_manual_mana_nets_one_a_loop_and_ballista_wins() {
    let (mut g, s) = scepter_board(true);
    for k in 1..=100 {
        scepter_loop(&mut g, &s, true);
        assert_eq!(
            g.players[0].pool.len(),
            k,
            "Sol Ring 2 + Signet 1 - Scepter 2 = +1"
        );
    }
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 30));
    settle(&mut g);
    for _ in 0..10 {
        act(&mut g, Action::Activate(ballista, BALLISTA_PUMP));
        settle(&mut g);
    }
    assert_eq!(g.obj(ballista).counters, 40);
    ping_out(&mut g, ballista);
    assert!(won(&g, 0), "{:?}", g.result);
    within_turn_cap("scepter + reversal + rocks (manual mana)");
}

#[test]
fn scepter_reversal_with_auto_pay_nets_one_a_loop_and_ballista_wins() {
    // The first loop pays the Scepter from Sol Ring and nets nothing, but its Reversal untaps a mana
    // source: from then on this turn the rocks are offered as TapForMana, and each loop nets {1}.
    let (mut g, s) = scepter_board(false);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::TapForMana(..))));
    scepter_loop(&mut g, &s, false);
    assert!(g.players[0].pool.is_empty());
    for k in 1..=100 {
        scepter_loop(&mut g, &s, true);
        assert_eq!(
            g.players[0].pool.len(),
            k,
            "Sol Ring 2 + Signet 1 - Scepter 2 = +1"
        );
    }
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 30));
    settle(&mut g);
    for _ in 0..10 {
        act(&mut g, Action::Activate(ballista, BALLISTA_PUMP));
        settle(&mut g);
    }
    assert_eq!(g.obj(ballista).counters, 40);
    ping_out(&mut g, ballista);
    assert!(won(&g, 0), "{:?}", g.result);
    within_turn_cap("scepter + reversal + rocks (auto pay)");
}

// ---- 4. Underworld Breach + Lion's Eye Diamond + Brain Freeze ----

const BLUE: u8 = 1;

/// Answers whatever the Breach loop asks, until player 0 has priority again with an empty stack:
/// targets go to `target`, escape's exile picks skip `keep`, Lion's Eye Diamond makes blue.
/// Returns the moves made.
fn breach_settle(g: &mut Game, target: usize, keep: &[ObjId]) -> usize {
    let mut moves = 0;
    while !g.is_over() {
        let legal = g.legal_actions();
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(target)),
            Pending::Decide(_) => *legal
                .iter()
                .find(|a| match a {
                    Action::Pick(c) => !keep.contains(c),
                    Action::Mode(m) => *m == BLUE,
                    _ => false,
                })
                .unwrap_or_else(|| panic!("no answer in {legal:?}")),
            Pending::Priority(_) if !g.items.is_empty() => Action::PassPriority,
            _ => break,
        };
        act(g, a);
        moves += 1;
    }
    moves
}

#[test]
fn breach_led_brain_freeze_mills_the_opponent_out_and_wins() {
    let mut ids = Vec::new();
    let mut g = board_with(100, |g| {
        for name in ["Underworld Breach", "Lion's Eye Diamond", "Island", "Island"] {
            ids.push(put(g, 0, name));
        }
        for _ in 0..10 {
            grave(g, 0, "Wastes");
        }
    });
    let led = ids[1];
    let bf = hand(&mut g, 0, "Brain Freeze");
    let keep = [led, bf];
    let opp = g.players[1].library.len();
    assert_eq!(opp, 100);
    let mut moves = 0;
    let mut storm = 0; // spells cast before this Brain Freeze
                       // From hand off the two Islands, milling yourself for fuel.
    act(&mut g, Action::Cast(bf));
    moves += 1 + breach_settle(&mut g, 0, &keep);
    storm += 1;
    let mut loops = 0;
    while !g.players[1].library.is_empty() {
        loops += 1;
        assert!(loops <= 20, "the loop stalled");
        // Lion's Eye Diamond for {U}{U}{U}, then escape it ({0} + exile three).
        act(&mut g, Action::Activate(led, 0));
        moves += 1 + breach_settle(&mut g, 0, &keep);
        act(&mut g, Action::CastFromGraveyard(led));
        moves += 1 + breach_settle(&mut g, 0, &keep);
        storm += 1;
        // Escape Brain Freeze ({1}{U} + exile three): at the opponent once its copies reach their
        // library, else at yourself for fuel.
        let at = if 3 * (storm + 1) >= g.players[1].library.len() {
            1
        } else {
            0
        };
        act(&mut g, Action::CastFromGraveyard(bf));
        moves += 1 + breach_settle(&mut g, at, &keep);
        storm += 1;
    }
    assert!(
        g.players[1].library.is_empty(),
        "milled out in {loops} loops, {moves} moves"
    );
    eprintln!("breach: {loops} loops; {moves} moves to mill out");
    within_turn_cap("breach + led + brain freeze");
    // Player 1 loses drawing from the empty library (CR 704.5b).
    while !g.is_over() {
        let a = g.legal_actions()[0];
        g.apply(a).unwrap();
    }
    assert!(won(&g, 0), "{:?}", g.result);
}

// ---- 5. Time's Ral deck (playgroup_all deck 189, "Monsoon") ----

#[test]
fn ral_scepter_reversal_electrostatic_field_pings_the_opponent_out() {
    // The deck's deterministic kill: each cast of the Dramatic Reversal copy is an instant cast,
    // and Electrostatic Field deals 1 to each opponent. Sol Ring alone pays the Scepter, so it runs
    // with automatic payment (the net's mode).
    let (mut g, s) = scepter_board_with(false, &["Electrostatic Field"]);
    let mut loops = 0;
    while !g.is_over() {
        scepter_loop(&mut g, &s, false);
        loops += 1;
        assert_eq!(g.players[1].life, 40 - loops, "1 a loop");
        assert!(loops <= 40);
    }
    assert!(won(&g, 0), "{:?}", g.result);
    assert_eq!(loops, 40);
    within_turn_cap("ral: scepter + reversal + electrostatic field");
}

/// Palinchron's granted soulbond ability, "{1}{U}: Exile this creature, then return it to the
/// battlefield under your control." (its own "{2}{U}{U}: Return this creature" is 0).
const PAIRED_FLICKER: usize = 1;

/// Deadeye Navigator and seven Islands in play; Palinchron cast off them and paired. Returns the
/// game, Palinchron, and the Islands.
fn deadeye_palinchron(manual: bool) -> (Game, ObjId, Vec<ObjId>) {
    let mut lands = Vec::new();
    let mut g = board_with(10, |g| {
        put(g, 0, "Deadeye Navigator");
        for _ in 0..7 {
            lands.push(put(g, 0, "Island"));
        }
    });
    g.manual_mana[0] = manual;
    let pal = hand(&mut g, 0, "Palinchron");
    act(&mut g, Action::Cast(pal));
    settle_yes(&mut g);
    assert_eq!(g.obj(pal).zone, Zone::Battlefield);
    assert!(
        lands.iter().all(|&l| !g.obj(l).tapped),
        "its enters untapped all seven"
    );
    (g, pal, lands)
}

/// Passes until the stack is empty, answering `Yes` (soulbond: pair them) to each question.
fn settle_yes(g: &mut Game) {
    while !g.is_over() {
        match g.pending {
            Pending::Decide(_) => act(g, Action::Yes),
            Pending::Priority(_) if !g.items.is_empty() => act(g, Action::PassPriority),
            _ => break,
        }
    }
}

#[test]
fn ral_deadeye_palinchron_with_manual_mana_nets_five_a_loop() {
    let (mut g, pal, lands) = deadeye_palinchron(true);
    for k in 1..=40 {
        for &l in &lands {
            act(&mut g, Action::TapForMana(l, BLUE));
        }
        act(&mut g, Action::Activate(pal, PAIRED_FLICKER));
        settle_yes(&mut g);
        assert_eq!(g.players[0].pool.len(), 5 * k, "7 made, 2 spent, 7 untapped");
        assert!(lands.iter().all(|&l| !g.obj(l).tapped));
    }
}

#[test]
fn ral_deadeye_palinchron_with_auto_pay_nets_five_a_loop() {
    // Palinchron's enters untapped the Islands, so they're offered as TapForMana for the turn.
    let (mut g, pal, lands) = deadeye_palinchron(false);
    assert_eq!(g.mana_untapped_turn[0], Some(g.turn));
    for k in 1..=40 {
        for &l in &lands {
            act(&mut g, Action::TapForMana(l, BLUE));
        }
        act(&mut g, Action::Activate(pal, PAIRED_FLICKER));
        settle_yes(&mut g);
        assert_eq!(g.players[0].pool.len(), 5 * k, "7 made, 2 spent, 7 untapped");
        assert!(lands.iter().all(|&l| !g.obj(l).tapped));
    }
}

// ---- 6. Automatic payment's TapForMana stays off outside untap loops ----

#[test]
fn an_opponents_untap_of_its_own_mana_source_offers_nothing_to_you() {
    // Player 1 loops its own Devoted Druid on player 0's turn: that's player 1's loop, not player 0's.
    let mut opp_druid = None;
    let mut g = board_with(10, |g| {
        opp_druid = Some(put(g, 1, "Devoted Druid"));
        put(g, 0, "Forest");
        put(g, 0, "Sol Ring");
    });
    let druid = opp_druid.unwrap();
    act(&mut g, Action::PassPriority); // player 1 gets priority in player 0's main phase
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::TapForMana(druid, GREEN));
    act(&mut g, Action::Activate(druid, DRUID_UNTAP));
    settle(&mut g);
    assert!(!g.obj(druid).tapped);
    assert_eq!(g.mana_untapped_turn[..2], [None, Some(g.turn)]);
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(g.step, Step::Main1);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::TapForMana(..))));
}

/// The playable decks: (commanders, the other cards, the line's comment).
fn playable_decks() -> Vec<(Vec<usize>, Vec<usize>, String)> {
    include_str!("../../../handoff/cmd/playable_decks.txt")
        .lines()
        .filter(|l| l.contains(" | "))
        .map(|l| {
            let (body, note) = l.split_once('#').unwrap_or((l, ""));
            let (cmd, cards) = body.split_once(" | ").expect("commanders | cards");
            let ids = |s: &str| {
                s.split_whitespace()
                    .map(|x| x.parse().expect("a card number"))
                    .collect()
            };
            (ids(cmd), ids(cards), note.trim().to_string())
        })
        .collect()
}

#[test]
fn auto_pay_seats_get_no_tap_for_mana_in_real_decks_without_untap_loops() {
    // Before `loop_mana_moves`, an automatic-payment seat was never offered TapForMana, and nothing
    // else in its legal actions changed. So "no TapForMana offered at any stop" is exactly "every
    // legal-action list is what it was". Three real playgroup decks with no mana source that untaps
    // itself and no effect that untaps one, each against the others, seeded, half baseline pilot and
    // half random moves, played to the end. (Not Korvold's deck: its Deserted Temple, "{1}, {T}:
    // Untap target land.", untaps mana sources, and does turn TapForMana on for that turn.)
    let decks = playable_decks();
    let named = ["DonSpider: Glarb", "Grande: Ygra", "Adam: Xenagos"];
    let picked: Vec<_> = named
        .iter()
        .map(|n| {
            decks
                .iter()
                .find(|d| d.2 == *n)
                .unwrap_or_else(|| panic!("{n} isn't playable"))
        })
        .collect();
    let defs = set("CMD").unwrap().defs.clone();
    let (mut stops, mut games) = (0usize, 0usize);
    for (i, a) in picked.iter().enumerate() {
        for (j, b) in picked.iter().enumerate() {
            if i == j {
                continue;
            }
            for seed in 0..2u64 {
                let seed = seed + 10 * (3 * i + j) as u64;
                let mut g = Game::new_commander_with(
                    defs.clone(),
                    [&a.1, &b.1],
                    [&a.0, &b.0],
                    bolt_core::CommanderOptions::default(),
                    seed,
                    (seed % 2) as usize,
                );
                let mut rng = Rng::new(seed);
                for _ in 0..4000 {
                    if g.is_over() {
                        break;
                    }
                    let legal = g.legal_actions();
                    if matches!(g.pending, Pending::Priority(_)) {
                        stops += 1;
                        assert!(
                            !legal.iter().any(|a| matches!(a, Action::TapForMana(..))),
                            "{} vs {} seed {seed}: TapForMana offered on turn {} ({:?})",
                            a.2,
                            b.2,
                            g.turn,
                            g.mana_untapped_turn
                        );
                    }
                    let act = if seed % 2 == 1 {
                        legal[rng.below(legal.len())]
                    } else {
                        baseline::choose(&g, &legal)
                    };
                    g.apply(act).unwrap_or_else(|e| panic!("{e}"));
                }
                games += 1;
            }
        }
    }
    eprintln!("{games} games, {stops} priority stops, no TapForMana");
    assert_eq!(games, 12);
}
