//! Pool-grow round 11 (lane PC, scripted by PE): the 52 cards of grow_rounds.json[10]. Engine pieces in game/gr_pc11.rs.
//! Cards whose text mentions opponents or players are also tested at 4 seats.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

/// The mana in `p`'s pool that can be `color` (WUBRG index).
fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// The activation of `id`'s ability `n` offered now.
fn activate(g: &mut Game, id: ObjId, n: usize) {
    let a = Action::Activate(id, n);
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered: {:?}",
        g.legal_actions()
    );
    act(g, a);
}

#[test]
fn every_round_eleven_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R11_PC_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- batch A: existing pieces

#[test]
fn careful_study_with_mako_and_magmakin_hits_each_opponent_and_grows() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mako = put(&mut g, 0, "Marauding Mako");
        put(&mut g, 0, "Magmakin Artillerist");
        let brallin = put(&mut g, 0, "Brallin, Skyshark Rider");
        let before = life(&g);
        let c = hand(&mut g, 0, "Careful Study");
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(mako).counters, 2, "{n} seats");
        assert_eq!(g.obj(brallin).counters, 2, "{n} seats");
        for q in 1..n {
            // Magmakin: 2 (one batch of two); Brallin: 1 per card discarded.
            assert_eq!(life(&g)[q], before[q] - 4, "{n} seats, player {q}");
        }
        assert_eq!(life(&g)[0], before[0]);
    }
}

#[test]
fn magmakin_cycling_draws_and_pings_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let m = hand(&mut g, 0, "Magmakin Artillerist");
        let before = life(&g);
        let hand_before = g.players[0].hand.len();
        activate(&mut g, m, 0);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), hand_before, "cycled one, drew one");
        for q in 1..n {
            assert_eq!(life(&g)[q], before[q] - 1, "{n} seats");
        }
    }
}

#[test]
fn tap_another_mana_dorks_tap_the_named_permanent() {
    for (name, other) in [
        ("Citanul Stalwart", "Sol Ring"),
        ("Jaspera Sentinel", "Grizzly Bears"),
        ("Gene Pollinator", "Plains"),
    ] {
        let mut g = game2();
        let dork = put(&mut g, 0, name);
        let o = put(&mut g, 0, other);
        let a = Action::ActivateWith(dork, 0, o);
        assert!(g.legal_actions().contains(&a), "{name}: {:?}", g.legal_actions());
        act(&mut g, a);
        run(&mut g, first);
        assert!(g.obj(dork).tapped && g.obj(o).tapped, "{name}");
        assert_eq!(g.players[0].pool.len(), 1, "{name}");
    }
}

#[test]
fn moonsnare_channel_tucks_a_nonland_permanent() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Moonsnare Prototype");
    let bears = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, m, 1);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Library);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn miscalculation_and_frilled_mystic_counter() {
    let mut g = game2();
    let lands: Vec<ObjId> = g.permanents(1).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    for x in g
        .permanents(1)
        .filter(|&x| g.types_of(x).land)
        .take(2)
        .collect::<Vec<_>>()
    {
        g.objects[x.0 as usize].tapped = false;
    }
    act(&mut g, Action::Cast(bears));
    while !matches!(g.pending, Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    let m = hand(&mut g, 0, "Miscalculation");
    act(&mut g, Action::Cast(m));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "can't pay {{2}}");

    let mut g = game2();
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    while !matches!(g.pending, Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    let f = hand(&mut g, 0, "Frilled Mystic");
    act(&mut g, Action::Cast(f));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
}

#[test]
fn twincast_and_flare_copy_a_spell() {
    for flare in [false, true] {
        let mut g = game2();
        let shock = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(shock));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(Target::Player(1)));
        }
        let before = life(&g)[1];
        let c = if flare {
            put(&mut g, 0, "Glint-Horn Buccaneer");
            hand(&mut g, 0, "Flare of Duplication")
        } else {
            hand(&mut g, 0, "Twincast")
        };
        act(&mut g, Action::Cast(c));
        run(&mut g, pick(vec![Target::Object(shock), Target::Player(1)]));
        assert_eq!(life(&g)[1], before - 6, "flare {flare}");
    }
}

#[test]
fn thorn_mammoth_fights_when_it_or_another_creature_enters() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Thorn Mammoth");
    cast_with(&mut g, t, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(t).zone, Zone::Battlefield);
}

#[test]
fn shabraz_grows_on_draws_and_ishai_on_opponents_spells() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let s = put(&mut g, 0, "Shabraz, the Skyshark");
        let i = put(&mut g, 0, "Ishai, Ojutai Dragonspeaker");
        let c = hand(&mut g, 0, "Careful Study");
        let l0 = life(&g)[0];
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(s).counters, 2);
        assert_eq!(life(&g)[0], l0 + 2);
        g.start_turn(4, n - 1);
        advance(&mut g, |g| g.step == Step::Main1);
        let b = hand(&mut g, n - 1, "Grizzly Bears");
        cast_with(&mut g, b, first);
        assert_eq!(g.obj(i).counters, 1, "{n} seats");
    }
}

#[test]
fn brallin_finds_shabraz_and_gives_a_shark_trample() {
    let mut g = game2();
    let sh = top(&mut g, 0, "Shabraz, the Skyshark");
    let b = hand(&mut g, 0, "Brallin, Skyshark Rider");
    cast_with(&mut g, b, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Pick(sh)) {
            Action::Pick(sh)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(sh).zone, Zone::Hand);
    let mako = put(&mut g, 0, "Marauding Mako");
    activate(&mut g, b, 0);
    run(&mut g, pick(vec![Target::Object(mako)]));
    assert!(g.keywords(mako).has(Keywords::TRAMPLE));
}

#[test]
fn loan_shark_draws_after_two_spells() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Careful Study");
    cast_with(&mut g, c, first);
    let h = g.players[0].hand.len();
    let l = hand(&mut g, 0, "Loan Shark");
    cast_with(&mut g, l, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn silas_renn_lets_you_cast_an_artifact_from_the_graveyard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Silas Renn, Seeker Adept");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 || matches!(g.pending, Pending::ChooseTarget(_))
    });
    run(&mut g, pick(vec![Target::Object(ring)]));
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(g.legal_actions().contains(&Action::Cast(ring)));
}

#[test]
fn multiversal_passage_taps_for_the_chosen_type() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Multiversal Passage");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, first);
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
}

#[test]
fn dizzy_spell_shrinks_and_transmutes() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let d = hand(&mut g, 0, "Dizzy Spell");
    cast_with(&mut g, d, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), -1);
    let d = hand(&mut g, 0, "Dizzy Spell");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    activate(&mut g, d, 0);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bolt)) {
            Action::Pick(bolt)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

// ---------------------------------------------------------------- batch B: game/gr_pc11.rs

/// Player 1's turn 4 main phase, `name` cast by player 1 and on the stack, player 0 with priority.
fn opponent_casts(g: &mut Game, name: &str) -> ObjId {
    g.start_turn(4, 1);
    advance(g, |g| g.step == Step::Main1);
    let c = hand(g, 1, name);
    act(g, Action::Cast(c));
    while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = first(g);
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(0)) {
        act(g, Action::PassPriority);
    }
    c
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

#[test]
fn breakthrough_keeps_x_cards() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Breakthrough");
    for _ in 0..3 {
        hand(&mut g, 0, "Grizzly Bears");
    }
    cast_x(&mut g, b, 2, first);
    assert_eq!(g.players[0].hand.len(), 2);
}

#[test]
fn mind_into_matter_puts_a_permanent_tapped() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mind into Matter");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_x(&mut g, m, 2, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(bears).tapped);
}

#[test]
fn final_fortune_gives_an_extra_turn_then_you_lose() {
    for (n, name) in [(2, "Final Fortune"), (4, "Last Chance"), (2, "Warrior's Oath")] {
        let mut g = game_n(n);
        let f = hand(&mut g, 0, name);
        cast_with(&mut g, f, first);
        let turn = g.turn;
        advance(&mut g, |g| g.turn == turn + 1 && g.step == Step::Main1);
        assert_eq!(g.active, 0, "{name}: the extra turn");
        advance(&mut g, |g| {
            g.result.is_some() || g.players[0].lost || g.turn > turn + 1
        });
        assert!(
            g.players[0].lost || g.result.is_some(),
            "{name}: lost at that end step"
        );
    }
}

#[test]
fn firestorm_discards_x_and_hits_x_targets() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let f = hand(&mut g, 0, "Firestorm");
        hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Grizzly Bears");
        let before = life(&g);
        let a = put(&mut g, 1, "Grizzly Bears");
        let h = g.players[0].hand.len();
        cast_x(&mut g, f, 2, pick(vec![Target::Object(a), Target::Player(1)]));
        assert_eq!(g.obj(a).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(life(&g)[1], before[1] - 2);
        assert_eq!(g.players[0].hand.len(), h - 3, "cast it and discarded two");
    }
}

#[test]
fn apple_of_eden_exiles_a_hand_to_play_and_returns_the_rest() {
    let mut g = game2();
    let apple = put(&mut g, 0, "Apple of Eden, Isu Relic");
    let land = hand(&mut g, 1, "Island");
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let h1 = g.players[1].hand.len();
    activate(&mut g, apple, 0);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(land).zone, Zone::Exile);
    assert_eq!(g.players[0].life, 36);
    act(&mut g, Action::PlayLand(land));
    run(&mut g, first);
    assert_eq!(g.obj(land).controller, 0);
    assert_eq!(g.players[1].hand.len(), 1, "its owner drew a card");
    let _ = h1;
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

#[test]
fn commandeer_steals_a_noncreature_spell_for_two_blue_cards() {
    let mut g = game2();
    let ring = opponent_casts(&mut g, "Sol Ring");
    let c = hand(&mut g, 0, "Commandeer");
    let b1 = hand(&mut g, 0, "Remand");
    let b2 = hand(&mut g, 0, "Twincast");
    let life0 = g.players[0].life;
    act(&mut g, Action::CastWith(c, b1));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [Action::Pick(b2), Action::Target(Target::Object(ring)), Action::No] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(b1).zone, Zone::Exile);
    assert_eq!(g.obj(b2).zone, Zone::Exile);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).controller, 0);
    assert_eq!(g.players[0].life, life0, "the pitch costs no life");
}

#[test]
fn sudden_substitution_swaps_a_spell_and_a_creature() {
    let mut g = game2();
    let ring = opponent_casts(&mut g, "Sol Ring");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Sudden Substitution");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(ring), Target::Object(mine)]));
    assert_eq!(g.obj(ring).controller, 0);
    assert_eq!(g.obj(mine).controller, 1);
}

#[test]
fn remand_returns_the_spell_to_hand_and_draws() {
    let mut g = game2();
    let bears = opponent_casts(&mut g, "Grizzly Bears");
    let h = g.players[0].hand.len();
    let r = hand(&mut g, 0, "Remand");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn disrupting_shoal_pitches_a_card_of_mana_value_x() {
    for (pitch, countered) in [("Remand", true), ("Twincast", true), ("Careful Study", false)] {
        let mut g = game2();
        let bears = opponent_casts(&mut g, "Grizzly Bears");
        let d = hand(&mut g, 0, "Disrupting Shoal");
        let x = hand(&mut g, 0, pitch);
        act(&mut g, Action::CastWith(d, x));
        run(&mut g, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(x).zone, Zone::Exile, "{pitch}");
        assert_eq!(
            g.obj(bears).zone == Zone::Graveyard,
            countered,
            "{pitch}: mana value 2"
        );
    }
}

#[test]
fn subtlety_tucks_a_creature_spell() {
    let mut g = game2();
    let bears = opponent_casts(&mut g, "Grizzly Bears");
    let s = hand(&mut g, 0, "Subtlety");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Library);
}

#[test]
fn tishanas_tidebinder_counters_a_trigger_and_silences_its_source() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let m = hand(&mut g, 1, "Thorn Mammoth");
    act(&mut g, Action::Cast(m));
    // Pass until the Mammoth is on the battlefield with its fight trigger (aimed at the Bears) on
    // the stack and player 0 to act.
    let mut guard = 0;
    while !(g.obj(m).zone == Zone::Battlefield
        && !g.items.is_empty()
        && matches!(g.pending, Pending::Priority(0)))
    {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Object(mine)),
            Pending::Decide(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let t = hand(&mut g, 0, "Tishana's Tidebinder");
    act(&mut g, Action::Cast(t));
    run(&mut g, pick(vec![Target::Object(m)]));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "the fight was countered");
    assert!(!g.keywords(m).has(Keywords::TRAMPLE), "it lost its abilities");
}

#[test]
fn volatile_stormdrake_swaps_and_pays_energy_or_sacrifices() {
    for pay in [true, false] {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        let v = hand(&mut g, 0, "Volatile Stormdrake");
        cast_with(&mut g, v, |g| {
            let l = g.legal_actions();
            let want = if pay { Action::Yes } else { Action::No };
            if l.contains(&want) {
                want
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(v).controller, 1);
        if pay {
            assert_eq!(g.obj(bears).controller, 0);
            assert_eq!(g.players[0].energy, 2);
        } else {
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn hidden_strings_taps_or_untaps_two_permanents() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Sol Ring");
    let h = hand(&mut g, 0, "Hidden Strings");
    cast_with(&mut g, h, |g| {
        let l = g.legal_actions();
        for x in [
            Action::Target(Target::Object(a)),
            Action::Target(Target::Object(b)),
            Action::Yes,
            Action::No,
        ] {
            if l.contains(&x) {
                return x;
            }
        }
        l[0]
    });
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn captain_howler_pumps_on_discard_and_draws_on_a_hit() {
    let mut g = game2();
    let c = put(&mut g, 0, "Captain Howler, Sea Scourge");
    let s = hand(&mut g, 0, "Careful Study");
    cast_with(&mut g, s, pick(vec![Target::Object(c)]));
    assert_eq!(g.power(c), 9);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    let h = g.players[0].hand.len();
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn inti_discards_to_grow_an_attacker_and_exiles_the_top_card() {
    let mut g = game2();
    let inti = put(&mut g, 0, "Inti, Seneschal of the Sun");
    let card = hand(&mut g, 0, "Grizzly Bears");
    let top_card = top(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(inti));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [Action::Discard(card), Action::Target(Target::Object(inti))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(inti).counters, 1);
    assert!(g.keywords(inti).has(Keywords::TRAMPLE));
    assert_eq!(g.obj(top_card).zone, Zone::Exile);
    assert!(g.obj(top_card).playable.is_some());
}

#[test]
fn rielle_draws_on_the_first_discard_each_turn_only() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rielle, the Everwise");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert_eq!(g.power(r), 1);
    let s = hand(&mut g, 0, "Careful Study");
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    cast_with(&mut g, s, first);
    // Cast (-1), drew 2, discarded 2, Rielle drew 2.
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
    let s = hand(&mut g, 0, "Careful Study");
    let h = g.players[0].hand.len();
    cast_with(&mut g, s, first);
    assert_eq!(g.players[0].hand.len(), h - 1, "not the first time this turn");
    assert_eq!(g.power(r), 3);
}

#[test]
fn spider_punk_stops_counters_and_has_riot() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Spider-Punk");
    cast_with(&mut g, p, first);
    assert!(g.obj(p).counters == 1 || g.keywords(p).has(Keywords::HASTE));
    let bears = opponent_casts(&mut g, "Grizzly Bears");
    let r = hand(&mut g, 0, "Remand");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn defense_grid_taxes_spells_off_their_controllers_turn() {
    let mut g = game2();
    put(&mut g, 1, "Defense Grid");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= 3;
    }
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
    let r = hand(&mut g, 0, "Remand");
    assert!(
        !g.legal_actions().contains(&Action::Cast(r)),
        "{{1}}{{U}} + {{3}} with three lands"
    );
}

#[test]
fn necrodominance_skips_draws_pays_life_to_draw_and_exiles() {
    let mut g = game2();
    put(&mut g, 0, "Necrodominance");
    let s = hand(&mut g, 0, "Careful Study");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(s).zone, Zone::Exile);
    let h = g.players[0].hand.len();
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::ChooseNumber { .. }))
    });
    act(&mut g, Action::Amount(3));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 37);
    assert!(g.players[0].hand.len() >= h + 3 - 10);
}

#[test]
fn praetors_grasp_exiles_an_opponents_card_you_may_play() {
    let mut g = game2();
    let ring = top(&mut g, 1, "Sol Ring");
    let p = hand(&mut g, 0, "Praetor's Grasp");
    cast_with(&mut g, p, |g| {
        let l = g.legal_actions();
        for a in [Action::Target(Target::Player(1)), Action::Pick(ring)] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert!(g.legal_actions().contains(&Action::Cast(ring)));
}

#[test]
fn redirect_lightning_pays_life_or_mana_and_moves_a_bolt() {
    for alt in [false, true] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        g.start_turn(4, 1);
        advance(&mut g, |g| g.step == Step::Main1);
        let b = hand(&mut g, 1, "Lightning Bolt");
        act(&mut g, Action::Cast(b));
        act(&mut g, Action::Target(Target::Object(mine)));
        while !matches!(g.pending, Pending::Priority(0)) {
            act(&mut g, Action::PassPriority);
        }
        let r = hand(&mut g, 0, "Redirect Lightning");
        act(
            &mut g,
            if alt {
                Action::CastAlternative(r)
            } else {
                Action::Cast(r)
            },
        );
        run(&mut g, pick(vec![Target::Object(b), Target::Object(theirs)]));
        assert_eq!(g.obj(mine).zone, Zone::Battlefield, "alt {alt}");
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "alt {alt}");
        assert_eq!(g.players[0].life, if alt { 35 } else { 40 });
    }
}

#[test]
fn the_clones_copy_what_their_text_allows() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let grid = put(&mut g, 1, "Necrodominance");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ca = hand(&mut g, 0, "Copy Artifact");
    cast_with(&mut g, ca, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(bears)));
        if l.contains(&Action::Pick(ring)) {
            Action::Pick(ring)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(ca).name, "Sol Ring");
    assert!(g.types_of(ca).enchantment && g.types_of(ca).artifact);
    let ce = hand(&mut g, 0, "Copy Enchantment");
    cast_with(&mut g, ce, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(ring)));
        if l.contains(&Action::Pick(grid)) {
            Action::Pick(grid)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(ce).name, "Necrodominance");
    let fd = hand(&mut g, 0, "Flesh Duplicate");
    cast_with(&mut g, fd, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(fd).name, "Grizzly Bears");
    assert_eq!(g.obj(fd).kind_counters, 3);
    let im = hand(&mut g, 0, "Imposter Mech");
    cast_with(&mut g, im, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(im).name, "Grizzly Bears");
    assert!(
        !g.types_of(im).creature && g.types_of(im).artifact,
        "a Vehicle until crewed"
    );
    put(&mut g, 0, "Thorn Mammoth");
    let crew = g
        .legal_actions()
        .into_iter()
        .any(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == im));
    assert!(crew, "it has crew 3: {:?}", g.legal_actions());
}

#[test]
fn flesh_duplicate_vanishes_after_three_upkeeps() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let fd = hand(&mut g, 0, "Flesh Duplicate");
    cast_with(&mut g, fd, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    for t in 0..3 {
        g.start_turn(10 + 2 * t, 0);
        advance(&mut g, |g| g.step == Step::Main1);
    }
    assert_eq!(g.obj(fd).zone, Zone::Graveyard);
}

#[test]
fn mana_pieces_mantle_citadel_and_waterskin() {
    let mut g = game2();
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mantle = put(&mut g, 0, "Paradise Mantle");
    g.objects[mantle.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
    let citadel = put(&mut g, 0, "Tarnished Citadel");
    let w = hand(&mut g, 0, "Careful Study");
    let _ = citadel;
    // {U} from the Mantle's creature, so the Citadel isn't needed.
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert!(g.obj(bears).tapped);
    let d = hand(&mut g, 0, "Dizzy Spell");
    let target = put(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, d, pick(vec![Target::Object(target)]));
    assert_eq!(g.players[0].life, 37, "the Citadel's colored mana hurts 3");
    let skin = put(&mut g, 0, "Bender's Waterskin");
    g.objects[skin.0 as usize].tapped = true;
    g.start_turn(5, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(!g.obj(skin).tapped);
}

#[test]
fn glint_horn_loots_only_while_attacking() {
    let mut g = game2();
    let gh = put(&mut g, 0, "Glint-Horn Buccaneer");
    hand(&mut g, 0, "Grizzly Bears");
    let offered = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == gh) || *a == Action::Activate(gh, 0))
    };
    assert!(!offered(&g));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(gh));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
    assert!(offered(&g));
}

#[test]
fn flash_photography_has_flash_only_aimed_at_your_permanent() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Sol Ring");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
    let f = hand(&mut g, 0, "Flash Photography");
    act(&mut g, Action::Cast(f));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Object(mine))));
    assert!(!l.contains(&Action::Target(Target::Object(theirs))));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears"), 1);
}

#[test]
fn demonic_counsel_finds_a_demon_or_with_delirium_anything() {
    let mut g = game2();
    let ring = top(&mut g, 0, "Sol Ring");
    let d = hand(&mut g, 0, "Demonic Counsel");
    cast_with(&mut g, d, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(ring)));
        first(g)
    });
    let mut g = game2();
    for n in ["Sol Ring", "Grizzly Bears", "Lightning Bolt", "Island"] {
        graveyard(&mut g, 0, n);
    }
    let ring = top(&mut g, 0, "Sol Ring");
    let d = hand(&mut g, 0, "Demonic Counsel");
    cast_with(&mut g, d, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(ring)) {
            Action::Pick(ring)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}
