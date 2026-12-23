//! Push 4, lane bugs72: how much mana was spent on a spell with {2/W}-type symbols. Helpers copied from
//! tests/w4_c_bugs3.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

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

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// The first of `want` that's legal now, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Passes until `p` has priority in this step, then casts `name` with `answers`.
fn respond(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    supported(name);
    respond_only(g, p, name, answers.clone());
    run(g, want(answers));
}

/// As `respond`, but only until the spell itself has resolved.
fn respond_only(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, now);
    }
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    let mut f = want(answers);
    let mut guard = 0;
    while g.obj(c).zone == Zone::Stack || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn at(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// `p`'s lands are tapped, but for new ones: `names`, untapped (mana rocks and creatures too).
fn only_mana(g: &mut Game, p: usize, names: &[&str]) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    for n in names {
        supported(n);
        put(g, p, n);
    }
}

/// How much mana seat 0 has spent on spells this turn (what expend counts, CR 700.14).
fn spent(g: &Game) -> u32 {
    let (turn, n) = g.mana_spent_on_spells[0];
    assert_eq!(turn, g.turn);
    n
}

/// Seat 0 casts `spell` with only `mana`, `watcher` (tapped) on the battlefield, and it resolves.
fn cast_from(n: usize, watcher: Option<&str>, spell: &str, mana: &[&str]) -> (Game, Option<ObjId>) {
    supported(spell);
    let mut g = game_n(n);
    let w = watcher.map(|name| {
        supported(name);
        let w = put(&mut g, 0, name);
        g.objects[w.0 as usize].tapped = true; // it pays for nothing
        w
    });
    only_mana(&mut g, 0, mana);
    let c = hand(&mut g, 0, spell);
    act(&mut g, Action::Cast(c));
    run(&mut g, yes_or_first);
    let there = [Zone::Graveyard, Zone::Battlefield];
    assert!(there.contains(&g.obj(c).zone), "{spell} resolved");
    (g, w)
}

const WWW: &[&str] = &["Plains"; 3];
/// {W}, {W} and {2}.
const WW2: &[&str] = &["Plains", "Plains", "Island", "Island"];
/// {2}, three times.
const SIX: &[&str] = &["Island"; 6];

// CR 107.4e: "a monocolored hybrid symbol such as {2/B} can be paid with either one black mana or two
// mana of any type." Its mana value is 2 either way (CR 202.3f), the mana spent isn't.

#[test]
fn a_two_or_one_symbol_is_as_much_mana_as_paid_for_it() {
    for n in [2, 4] {
        for (spell, mana, want) in [
            ("Spectral Procession", WWW, 3),
            ("Spectral Procession", WW2, 4),
            (
                "Spectral Procession",
                &["Plains", "Island", "Island", "Island", "Island"][..],
                5,
            ),
            ("Spectral Procession", SIX, 6),
            ("Beseech the Queen", &["Swamp"; 3][..], 3),
            ("Beseech the Queen", SIX, 6),
            (
                "Karn, Gilded Guardian",
                &["Plains", "Island", "Swamp", "Mountain", "Forest"][..],
                5,
            ),
            ("Karn, Gilded Guardian", &["Plains"; 9][..], 9),
        ] {
            let (g, _) = cast_from(n, None, spell, mana);
            assert_eq!(spent(&g), want, "{n} seats: {spell} with {mana:?}");
        }
    }
}

#[test]
fn uncover_the_moon_letters_draws_what_was_spent() {
    // "you may draw X cards, where X is the amount of mana spent to cast that spell"
    for n in [2, 4] {
        for (mana, want) in [(WWW, 3), (WW2, 4), (SIX, 6)] {
            let full = game_n(n).players[0].library.len();
            let (g, _) = cast_from(n, Some("Uncover the Moon-Letters"), "Spectral Procession", mana);
            assert_eq!(full - g.players[0].library.len(), want, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn at_least_four_or_five_spent_counts_what_was_spent() {
    for n in [2, 4] {
        for (mana, four, five) in [(WWW, 0, 0), (WW2, 1, 0), (SIX, 1, 1)] {
            // "if at least four mana was spent to cast it"
            for name in ["Sahagin", "Blazing Bomb"] {
                let (g, w) = cast_from(n, Some(name), "Spectral Procession", mana);
                assert_eq!(g.obj(w.unwrap()).counters, four, "{n} seats: {name}, {mana:?}");
            }
            let (g, _) = cast_from(n, Some("Prompto Argentum"), "Spectral Procession", mana);
            assert_eq!(
                tokens(&g, 0, "Treasure").len(),
                four as usize,
                "{n} seats: {mana:?}"
            );
            // "If five or more mana was spent to cast that spell, create a token that's a copy"
            let (g, _) = cast_from(n, Some("Colorstorm Stallion"), "Spectral Procession", mana);
            let copies = tokens(&g, 0, "Colorstorm Stallion").len();
            assert_eq!(copies, five, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn at_least_seven_spent_counts_what_was_spent() {
    // Raggadragga (4/4): "if at least seven mana was spent to cast it, untap target creature. It gets
    // +7/+7". Karn's mana value is 10.
    let seven = ["Plains", "Island", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"];
    for n in [2, 4] {
        for (mana, power) in [
            (&["Plains", "Island", "Swamp", "Mountain", "Forest"][..], 4),
            (&seven[..], 11),
        ] {
            let (g, w) = cast_from(
                n,
                Some("Raggadragga, Goreguts Boss"),
                "Karn, Gilded Guardian",
                mana,
            );
            assert_eq!(g.power(w.unwrap()), power, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn more_spent_than_its_power_counts_what_was_spent() {
    for n in [2, 4] {
        for (mana, more) in [(WWW, 0), (SIX, 1)] {
            // Increment, a 3/4: "if the amount of mana you spent is greater than this creature's
            // power or toughness"
            let (g, w) = cast_from(n, Some("Hungry Graffalon"), "Spectral Procession", mana);
            assert_eq!(g.obj(w.unwrap()).counters, more, "{n} seats: {mana:?}");
        }
    }
    // Liberator (1/2, here 3/4): "greater than Liberator's power"
    supported("Liberator, Urza's Battlethopter");
    for n in [2, 4] {
        for (mana, counters) in [(WWW, 2), (SIX, 3)] {
            let mut g = game_n(n);
            let w = put(&mut g, 0, "Liberator, Urza's Battlethopter");
            g.objects[w.0 as usize].counters = 2;
            only_mana(&mut g, 0, mana);
            let c = hand(&mut g, 0, "Spectral Procession");
            act(&mut g, Action::Cast(c));
            run(&mut g, yes_or_first);
            assert_eq!(g.obj(w).counters, counters, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn expend_counts_what_was_spent() {
    // "Whenever you expend 4, this creature deals 2 damage to each opponent."
    for n in [2, 4] {
        let hurt = |by: i32| {
            let mut v = vec![40 - by; n];
            v[0] = 40;
            v
        };
        let (mut g, _) = cast_from(n, Some("Teapot Slinger"), "Spectral Procession", WWW);
        assert_eq!(life(&g), hurt(0), "{n} seats: three mana");
        // The fourth mana of the turn is the next spell's.
        only_mana(&mut g, 0, &["Island"]);
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(ring));
        run(&mut g, yes_or_first);
        assert_eq!(life(&g), hurt(2), "{n} seats: the fourth");
        let (g, _) = cast_from(n, Some("Teapot Slinger"), "Spectral Procession", WW2);
        assert_eq!(life(&g), hurt(2), "{n} seats: four at once");
    }
}

#[test]
fn mana_sculpt_gives_what_another_player_spent() {
    // "add an amount of {C} equal to the amount of mana spent to cast that spell at the beginning of
    // your next main phase"
    for n in [2, 4] {
        for (mana, want) in [(WWW, 3), (SIX, 6)] {
            let q = seat(n);
            let mut g = game_n(n);
            supported("Snapcaster Mage");
            put(&mut g, q, "Snapcaster Mage"); // a Wizard
            only_mana(&mut g, 0, mana);
            let c = hand(&mut g, 0, "Spectral Procession");
            act(&mut g, Action::Cast(c));
            respond(&mut g, q, "Mana Sculpt", vec![at(c)]);
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert!(tokens(&g, 0, "Spirit").is_empty(), "{n} seats: countered");
            turn_of(&mut g, 3 + q as u32, q);
            let pool = &g.players[q].pool;
            assert!(pool.iter().all(|m| m.colorless));
            assert_eq!(pool.len(), want, "{n} seats: {mana:?}");
        }
    }
}

// ---------------------------------------------------------------- each way to pay

#[test]
fn a_signets_white_mana_pays_a_two_or_one_symbol_alone() {
    // The Forest pays the Signet's {1}, which isn't spent on the spell.
    let mana = ["Plains", "Plains", "Forest", "Azorius Signet"];
    for n in [2, 4] {
        let (g, _) = cast_from(n, None, "Spectral Procession", &mana);
        assert_eq!(spent(&g), 3, "{n} seats");
    }
}

#[test]
fn improvising_half_of_a_two_or_one_symbol() {
    // "Each artifact you tap ... pays for {1}", and isn't mana spent (CR 702.126a).
    for n in [2, 4] {
        for (mana, want) in [
            // Both artifacts pay one {2/W}.
            (&["Plains", "Plains", "Inspiring Statuary", "Scroll Rack"][..], 2),
            // An artifact and a Swamp pay it.
            (&["Plains", "Plains", "Swamp", "Inspiring Statuary"][..], 3),
        ] {
            let (g, _) = cast_from(n, None, "Spectral Procession", mana);
            assert_eq!(spent(&g), want, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn convoking_for_a_two_or_one_symbol() {
    // Chief Engineer: "Artifact spells you cast have convoke." One creature pays for the one colored
    // mana, or two for the {2} (CR 702.51a), and the four lands' mana is spent.
    let lands = ["Plains", "Swamp", "Mountain", "Forest"];
    for n in [2, 4] {
        for more in [
            &["Chief Engineer"][..],                    // blue: the {2/U}
            &["Chief Engineer", "Snapcaster Mage"][..], // the player picks one or both
        ] {
            let mana = [&lands[..], more].concat();
            let (g, _) = cast_from(n, None, "Karn, Gilded Guardian", &mana);
            assert_eq!(spent(&g), 4, "{n} seats: {mana:?}");
        }
        // Neither is blue: together they pay {2}.
        let mana = [&lands[..], &["Shivan Dragon", "Grizzly Bears"]].concat();
        let (g, _) = cast_from(n, Some("Chief Engineer"), "Karn, Gilded Guardian", &mana);
        assert_eq!(spent(&g), 4, "{n} seats: {mana:?}");
    }
}

#[test]
fn creature_mana_for_a_two_or_one_symbol() {
    // Somberwald Sage: "Add three mana of any one color. Spend this mana only to cast creature spells."
    supported("Somberwald Sage");
    for n in [2, 4] {
        let mut g = game_n(n);
        only_mana(&mut g, 0, &["Plains", "Island", "Swamp", "Mountain"]);
        let sage = put(&mut g, 0, "Somberwald Sage");
        act(&mut g, Action::Activate(sage, 4)); // green
        run(&mut g, first);
        let karn = hand(&mut g, 0, "Karn, Gilded Guardian");
        act(&mut g, Action::Cast(karn));
        run(&mut g, first);
        assert_eq!(g.obj(karn).zone, Zone::Battlefield);
        assert_eq!(spent(&g), 5, "{n} seats: one {{G}} for the {{2/G}}");
    }
}

// ---------------------------------------------------------------- what doesn't change

#[test]
fn other_symbols_are_one_mana_each() {
    for n in [2, 4] {
        for (spell, mana, want) in [
            ("Painful Truths", &["Swamp", "Island", "Forest"][..], 3), // {2}{B}
            ("Kitchen Finks", &["Forest"; 3][..], 3),                  // {1}{G/W}{G/W}
        ] {
            let (g, _) = cast_from(n, None, spell, mana);
            assert_eq!(spent(&g), want, "{n} seats: {spell}");
        }
        // Chromatic Orrery: "You may spend mana as though it were mana of any color."
        let (g, _) = cast_from(n, Some("Chromatic Orrery"), "Spectral Procession", &["Island"; 3]);
        assert_eq!(spent(&g), 3, "{n} seats");
    }
}

// ---------------------------------------------------------------- assist
//
// CR 702.132a: "Before you begin to pay the total cost of the spell, the player you chose may pay for
// any amount of the generic mana in the spell's total cost." That mana was spent to cast the spell,
// but by the helper: CR 700.14 counts "the amount of mana that player spent this turn to cast spells".

/// Seat 0 casts Game Plan ({5}{U}); seat `q` pays `n` of it, seat 0 the rest.
fn game_plan(g: &mut Game, q: usize, n: u8) -> ObjId {
    supported("Game Plan");
    let c = hand(g, 0, "Game Plan");
    act(g, Action::Cast(c));
    act(g, Action::ChoosePlayer(q));
    assert_eq!(g.pending, Pending::Decide(q));
    act(g, Action::Amount(n));
    assert_eq!(g.obj(c).zone, Zone::Stack);
    c
}

/// A tapped `name` for `p`: it pays for nothing.
fn put_tapped(g: &mut Game, p: usize, name: &str) -> ObjId {
    supported(name);
    let x = put(g, p, name);
    g.objects[x.0 as usize].tapped = true;
    x
}

/// Everyone at 40 but the opponents of `p`, who lost `by`.
fn opponents_lost(n: usize, p: usize, by: i32) -> Vec<i32> {
    (0..n).map(|q| if q == p { 40 } else { 40 - by }).collect()
}

#[test]
fn a_helpers_mana_was_spent_to_cast_the_spell() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        // "if at least four mana was spent to cast it, create a Treasure token"
        put_tapped(&mut g, 0, "Prompto Argentum");
        only_mana(&mut g, 0, &["Island"]);
        only_mana(&mut g, q, &["Forest"; 5]);
        let c = game_plan(&mut g, q, 5);
        assert_eq!(g.obj(c).mana_spent, 6, "{n} seats");
        assert_eq!(
            g.colors_spent(c),
            1 << 1 | 1 << 4,
            "{n} seats: {{U}} and the helper's {{G}}"
        );
        run(&mut g, yes_or_first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "{n} seats");
    }
}

#[test]
fn a_helper_expends_what_they_paid() {
    // "Whenever you expend 4, this creature deals 2 damage to each opponent."
    for n in [2, 4] {
        let q = seat(n);
        for (helped, whose) in [(5, q), (4, q), (2, 0)] {
            let mut g = game_n(n);
            put_tapped(&mut g, 0, "Teapot Slinger");
            put_tapped(&mut g, q, "Teapot Slinger");
            only_mana(&mut g, 0, &["Island"; 6][..6 - helped as usize]);
            game_plan(&mut g, q, helped);
            assert_eq!(
                spent(&g),
                6 - u32::from(helped),
                "{n} seats: the caster's own mana"
            );
            assert_eq!(
                g.mana_spent_on_spells[q],
                (g.turn, u32::from(helped)),
                "{n} seats"
            );
            run(&mut g, yes_or_first);
            assert_eq!(life(&g), opponents_lost(n, whose, 2), "{n} seats: {helped} paid");
        }
        // Three to help, and the fourth for a spell of the helper's own.
        let mut g = game_n(n);
        put_tapped(&mut g, 0, "Teapot Slinger");
        put_tapped(&mut g, q, "Teapot Slinger");
        only_mana(&mut g, 0, &["Island"; 3]);
        game_plan(&mut g, q, 3);
        respond_only(&mut g, q, "Brainstorm", vec![]);
        run(&mut g, yes_or_first);
        assert_eq!(
            life(&g),
            opponents_lost(n, q, 2),
            "{n} seats: the helper's fourth"
        );
    }
}

#[test]
fn increment_counts_only_what_its_player_spent() {
    // A 3/4: "Whenever you cast a spell, if the amount of mana you spent is greater than this
    // creature's power or toughness, put a +1/+1 counter on this creature."
    for n in [2, 4] {
        let q = seat(n);
        for (helped, counters) in [(4, 0), (1, 1)] {
            let mut g = game_n(n);
            let mine = put_tapped(&mut g, 0, "Hungry Graffalon");
            let theirs = put_tapped(&mut g, q, "Hungry Graffalon");
            only_mana(&mut g, 0, &["Island"; 6][..6 - helped as usize]);
            let c = game_plan(&mut g, q, helped);
            assert_eq!(g.obj(c).mana_spent, 6, "{n} seats: both together");
            run(&mut g, yes_or_first);
            assert_eq!(
                g.obj(mine).counters,
                counters,
                "{n} seats: {helped} paid by the helper"
            );
            assert_eq!(g.obj(theirs).counters, 0, "{n} seats: they cast nothing");
        }
    }
}

#[test]
fn mana_sculpt_gives_what_both_players_spent() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        supported("Snapcaster Mage");
        put(&mut g, q, "Snapcaster Mage"); // a Wizard
        only_mana(&mut g, 0, &["Island"]);
        let c = game_plan(&mut g, q, 5);
        respond(&mut g, q, "Mana Sculpt", vec![at(c)]);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(g.players[q].pool.len(), 6, "{n} seats");
    }
}

#[test]
fn a_helpers_treasure_mana_was_spent_to_cast_the_spell() {
    // "Whenever you cast a spell, if mana from a Treasure was spent to cast it, you draw a card and
    // lose 1 life."
    for n in [2, 4] {
        let q = seat(n);
        for treasure in [true, false] {
            let mut g = game_n(n);
            put_tapped(&mut g, 0, "Smaug, Wicked Worm");
            act(&mut g, Action::PassPriority);
            if n == 4 {
                act(&mut g, Action::PassPriority); // seat 1
            }
            assert_eq!(g.pending, Pending::Priority(q));
            supported("Big Score");
            let (score, discard) = (hand(&mut g, q, "Big Score"), hand(&mut g, q, "Plains"));
            act(&mut g, Action::CastWith(score, discard));
            run(&mut g, yes_or_first);
            let made = tokens(&g, q, "Treasure");
            assert_eq!((made.len(), g.step), (2, Step::Main1));
            only_mana(&mut g, 0, &["Island"; 4]);
            only_mana(&mut g, q, if treasure { &[] } else { &["Island"; 2] });
            if !treasure {
                for t in made {
                    g.objects[t.0 as usize].tapped = true;
                }
            }
            let c = game_plan(&mut g, q, 2);
            assert_eq!(g.treasure_mana_spent(c), treasure, "{n} seats");
            run(&mut g, yes_or_first);
            assert_eq!(life(&g)[0], if treasure { 39 } else { 40 }, "{n} seats");
        }
    }
}

#[test]
fn a_spell_nobody_helped_with_forgets_the_helper() {
    // Cast with help, returned to hand, cast again alone in the same turn.
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        only_mana(&mut g, 0, &["Island"; 7]);
        let c = game_plan(&mut g, q, 5);
        respond(&mut g, 0, "Remand", vec![at(c)]);
        assert_eq!(g.obj(c).zone, Zone::Hand);
        only_mana(&mut g, 0, &["Island"; 6]);
        let mine = put_tapped(&mut g, 0, "Hungry Graffalon");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::No); // nobody helps
        assert_eq!(g.obj(c).mana_spent, 6);
        assert_eq!(g.colors_spent(c), 1 << 1);
        assert_eq!(
            g.mana_spent_on_spells[q],
            (g.turn, 5),
            "{n} seats: still from the first cast"
        );
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(mine).counters, 1, "{n} seats: all six were its caster's");
    }
}

// ---------------------------------------------------------------- expend 6

#[test]
fn pyreswipe_hawk_steals_an_artifact_at_the_sixth_mana() {
    // "Whenever you expend 6, gain control of up to one target artifact for as long as you control
    // this creature."
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        put_tapped(&mut g, 0, "Pyreswipe Hawk");
        let stone = put_tapped(&mut g, q, "Mind Stone");
        only_mana(&mut g, 0, &["Island"; 5]);
        let book = hand(&mut g, 0, "Mind Stone");
        let next = hand(&mut g, 0, "Mind Stone");
        let last = hand(&mut g, 0, "Mind Stone");
        for c in [book, next] {
            act(&mut g, Action::Cast(c));
            run(&mut g, want(vec![at(stone)]));
        }
        assert_eq!(spent(&g), 4);
        assert_eq!(g.obj(stone).controller, q, "{n} seats: only four mana");
        only_mana(&mut g, 0, &["Island"; 2]);
        act(&mut g, Action::Cast(last));
        run(&mut g, want(vec![at(stone)]));
        assert_eq!(g.obj(stone).controller, 0, "{n} seats: the fifth and sixth");
    }
}
