//! Cards push 5, lane PC: Commander precon cards (src/scripts/w5_pc.rs). Helpers from handoff/push4/test_helpers.rs.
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

// ---- Lane PC helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Answers each target or decision with the next of `list` (each must be legal), then the first
/// legal action.
fn answers(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut i = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if i < list.len() {
            let a = list[i];
            assert!(l.contains(&a), "{a:?} isn't legal: {l:?}");
            i += 1;
            a
        } else {
            l[0]
        }
    }
}

/// Passes until `done`, answering targets and decisions with `f` (no blocks).
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => first(g),
        };
        act(g, a);
    }
}

/// `attackers` attack seat `q`, unblocked, through combat damage to the second main phase; targets
/// and decisions are answered with `f`.
fn attack_through(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        assert!(can(g, at), "{a:?} can't attack seat {q}");
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    advance_with(
        g,
        |g| {
            g.step == Step::Main2
                && g.items.is_empty()
                && g.triggered.is_empty()
                && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

// ---- The cards ----

#[test]
fn deep_analysis_draws_two_for_a_far_player_then_flashes_back_for_mana_and_3_life() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Deep Analysis");
    let before = [hand_len(&g, 1), hand_len(&g, 2), hand_len(&g, 3)];
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(
        [hand_len(&g, 1), hand_len(&g, 2), hand_len(&g, 3)],
        [before[0], before[1] + 2, before[2]],
        "only the target player draws"
    );
    assert_eq!(zone(&g, c), Zone::Graveyard);
    let way = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
        .expect("flashback from the graveyard");
    let (life, mine) = (g.players[0].life, hand_len(&g, 0));
    act(&mut g, way);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(0)));
    assert_eq!(g.players[0].life, life - 3, "pay 3 life");
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), mine + 2);
    assert_eq!(zone(&g, c), Zone::Exile, "then exile it");
}

#[test]
fn trygon_predator_may_destroy_an_artifact_of_the_player_it_hit() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Trygon Predator");
    let far = put(&mut g, 2, "Sol Ring");
    let near = put(&mut g, 1, "Sol Ring");
    let mut declined = g.clone();
    attack_through(&mut g, &[t], 2, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Target(obj(near))), "only that player's");
            assert!(l.contains(&Action::Target(obj(far))));
            return Action::Target(obj(far));
        }
        yes_or_first(g)
    });
    assert_eq!(g.players[2].life, 38);
    assert_eq!(
        (zone(&g, far), zone(&g, near)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    attack_through(&mut declined, &[t], 2, no_or_first);
    assert_eq!(zone(&declined, far), Zone::Battlefield, "you may");
}

#[test]
fn dream_pillager_exiles_that_many_and_they_may_be_cast_this_turn() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Dream Pillager");
    let deep = library(&mut g, 0, "Opt");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let shock = library(&mut g, 0, "Shock");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let forest = library(&mut g, 0, "Forest");
    attack_through(&mut g, &[p], 2, first);
    assert_eq!(g.players[2].life, 36);
    for c in [bolt, shock, bears, forest] {
        assert_eq!(zone(&g, c), Zone::Exile, "four damage, four cards");
    }
    assert_eq!(zone(&g, deep), Zone::Library);
    assert!(can(&g, Action::Cast(bears)) && can(&g, Action::Cast(shock)));
    assert!(!can(&g, Action::PlayLand(forest)), "spells only");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(g.players[2].life, 33);
    advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Cast(shock)), "until end of turn");
}

#[test]
fn thelonite_hermit_turns_up_for_four_saprolings_and_pumps_every_saproling() {
    let mut g = game2();
    let sap = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Saproling")
        .expect("a Saproling token");
    let theirs = g.add_card(1, sap, Zone::Battlefield);
    let h = hand(&mut g, 0, "Thelonite Hermit");
    act(&mut g, Action::CastAlternative(h));
    settle(&mut g);
    assert_eq!(
        (g.power(h), g.power(theirs)),
        (2, 1),
        "face down: a 2/2 with no abilities"
    );
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    let mine = tokens(&g, 0, "Saproling");
    assert_eq!(mine.len(), 4);
    for x in mine {
        assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        assert_eq!(g.def_of(x).colors, [false, false, false, false, true], "green");
    }
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2), "all Saprolings");
    assert_eq!((g.power(h), g.toughness(h)), (1, 1));
}

#[test]
fn sublime_epiphany_does_all_five_modes() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 2, "Sol Ring");
    // Elvish Visionary's enters trigger is the ability to counter.
    let elf = hand(&mut g, 0, "Elvish Visionary");
    act(&mut g, Action::Cast(elf));
    advance(&mut g, |g| {
        g.obj(elf).zone == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let e = hand(&mut g, 0, "Sublime Epiphany");
    act(&mut g, Action::CastModal(e, 30)); // every mode
    let (h0, h2, h3) = (hand_len(&g, 0), hand_len(&g, 2), hand_len(&g, 3));
    let picks = vec![
        Action::Target(obj(bolt)),
        Action::Target(obj(elf)),
        Action::Target(obj(ring)),
        Action::Target(obj(bears)),
        Action::Target(Target::Player(2)),
    ];
    run(&mut g, answers(picks));
    assert_eq!(g.players[1].life, 40, "the spell was countered");
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h0, "the trigger was countered");
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2, "a copy of the Bears");
    assert_eq!(
        (hand_len(&g, 2), hand_len(&g, 3)),
        (h2 + 2, h3),
        "Sol Ring back, and a card drawn"
    );
}

#[test]
fn sublime_epiphany_may_bounce_and_copy_the_same_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Sublime Epiphany");
    act(&mut g, Action::CastModal(e, 11)); // modes 3 and 4
    run(
        &mut g,
        answers(vec![Action::Target(obj(bears)), Action::Target(obj(bears))]),
    );
    assert_eq!(zone(&g, bears), Zone::Hand);
    let copies = named(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 1);
    assert!(g.is_token(copies[0]));
}

#[test]
fn primal_empathy_counters_until_you_have_the_biggest_then_draws() {
    let mut g = game2();
    put(&mut g, 0, "Primal Empathy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Serra Angel");
    // Seat 0 discards to seven in each cleanup.
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(bears), 3, "a +1/+1 counter on the only creature");
    assert_eq!(hand_len(&g, 0), 8, "the draw step only");
    put(&mut g, 0, "Serra Angel"); // tied for the greatest power
    turn_of(&mut g, 7, 0);
    assert_eq!(hand_len(&g, 0), 9, "draw step and Primal Empathy");
    assert_eq!(g.power(bears), 3);
}

#[test]
fn sulfurous_blast_deals_three_in_your_main_phase_and_two_otherwise_to_every_player() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let b = hand(&mut g, 0, "Sulfurous Blast");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(life(&g), vec![37, 37, 37, 37]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Battlefield, "3 damage on a 4/4");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    let b2 = hand(&mut g, 0, "Sulfurous Blast");
    act(&mut g, Action::Cast(b2));
    settle(&mut g);
    assert_eq!(life(&g), vec![35, 35, 35, 35], "not in a main phase: 2");
}

#[test]
fn oros_may_pay_to_hit_each_nonwhite_creature() {
    let mut g = multi(4);
    let oros = put(&mut g, 0, "Oros, the Avenger");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let lions = put(&mut g, 3, "Savannah Lions");
    let mut declined = g.clone();
    attack_through(&mut g, &[oros], 2, yes_or_first);
    assert_eq!(g.players[2].life, 34);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        (zone(&g, lions), zone(&g, oros)),
        (Zone::Battlefield, Zone::Battlefield),
        "white"
    );
    attack_through(&mut declined, &[oros], 2, no_or_first);
    assert_eq!(zone(&declined, mine), Zone::Battlefield, "you may pay");
}

// ---- Round 2 ----

/// Taps every land of `p`'s that `keep` doesn't name.
fn tap_lands_except(g: &mut Game, p: usize, keep: impl Fn(&str) -> bool) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        let name = g.def_of(x).name.clone();
        g.objects[x.0 as usize].tapped = !keep(&name);
    }
}

#[test]
fn rampaging_ferocidon_pings_the_controller_of_each_other_creature() {
    let mut g = multi(4);
    put(&mut g, 0, "Rampaging Ferocidon");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 40, 40, 40]);
    turn_of(&mut g, 5, 2);
    let theirs = hand(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Cast(theirs));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 40, 39, 40], "that creature's controller");
}

#[test]
fn crater_hellion_hits_each_other_creature_and_has_echo() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let h = hand(&mut g, 0, "Crater Hellion");
    act(&mut g, Action::Cast(h));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bears), zone(&g, angel)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(zone(&g, h), Zone::Battlefield, "each other creature");
    advance_with(&mut g, |g| g.turn == 5 && g.step == Step::Main1, no_or_first);
    assert_eq!(zone(&g, h), Zone::Graveyard, "echo not paid");
}

#[test]
fn persistent_constrictor_drains_each_opponent_on_their_upkeep_and_persists() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Persistent Constrictor");
    let near = put(&mut g, 1, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield, "persist");
    assert_eq!((g.power(c), g.toughness(c)), (4, 2));
    advance_with(
        &mut g,
        |g| g.turn == 5 && g.step == Step::Main1,
        |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                let l = g.legal_actions();
                let (mine, other) = if g.turn == 4 { (near, far) } else { (far, near) };
                assert!(
                    !l.contains(&Action::Target(obj(other))),
                    "a creature they control"
                );
                return Action::Target(obj(mine));
            }
            first(g)
        },
    );
    assert_eq!(
        life(&g),
        vec![40, 39, 39, 40],
        "each opponent's upkeep, not yours"
    );
    assert_eq!((g.power(near), g.power(far)), (1, 1));
}

#[test]
fn court_hussar_looks_at_three_and_is_sacrificed_unless_white_was_spent() {
    let mut g = game2();
    tap_lands_except(&mut g, 0, |n| n != "Plains");
    let h = hand(&mut g, 0, "Court Hussar");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(h));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n, "Hussar left, one card came");
    assert_eq!(zone(&g, h), Zone::Graveyard, "no {{W}} spent");
    tap_lands_except(&mut g, 0, |n| n == "Plains" || n == "Island");
    let w = hand(&mut g, 0, "Court Hussar");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Battlefield, "{{W}} spent");
}

// ---- Round 3 ----

#[test]
fn nessian_wanderer_may_take_a_land_when_an_enchantment_enters() {
    let mut g = game2();
    put(&mut g, 0, "Nessian Wanderer");
    let forest = library(&mut g, 0, "Forest");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let opt = library(&mut g, 0, "Opt");
    let a = hand(&mut g, 0, "Glorious Anthem");
    act(&mut g, Action::Cast(a));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            assert!(
                !l.contains(&Action::Pick(bears)) && !l.contains(&Action::Pick(opt)),
                "a land card"
            );
            return Action::Pick(forest);
        }
        l[0]
    });
    assert_eq!(zone(&g, forest), Zone::Hand);
    let lib = &g.players[0].library;
    for c in [bears, opt] {
        assert_eq!(zone(&g, c), Zone::Library);
        assert!(lib.iter().position(|&x| x == c).unwrap() < 2, "on the bottom");
    }
}

#[test]
fn pollenbright_wings_gives_flying_and_saprolings_for_the_damage() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Pollenbright Wings");
    act(&mut g, Action::Cast(w));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    attack_through(&mut g, &[bears], 2, first);
    assert_eq!(g.players[2].life, 38);
    let saps = tokens(&g, 0, "Saproling");
    assert_eq!(saps.len(), 2, "that many");
    assert_eq!(g.def_of(saps[0]).colors, [false, false, false, false, true]);
}

#[test]
fn spectral_steel_pumps_and_returns_another_aura_or_equipment_from_the_graveyard() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s1 = hand(&mut g, 0, "Spectral Steel");
    act(&mut g, Action::Cast(s1));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    let steel = graveyard(&mut g, 0, "Spectral Steel");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    assert!(
        !can(&g, Action::Activate(steel, 0)),
        "no other Aura or Equipment card"
    );
    let boots = graveyard(&mut g, 0, "Swiftfoot Boots");
    act(&mut g, Action::Activate(steel, 0));
    run(&mut g, |g| {
        let t = object_targets(g);
        if !t.is_empty() {
            assert!(!t.contains(&ring) && !t.contains(&steel));
            return Action::Target(obj(boots));
        }
        first(g)
    });
    assert_eq!((zone(&g, steel), zone(&g, boots)), (Zone::Exile, Zone::Hand));
}

// ---- Round 4 ----

#[test]
fn radical_idea_draws_then_jump_starts_from_the_graveyard() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Radical Idea");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(r));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n, "Radical Idea left, one card came");
    let way = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == r && k >= bolt_core::W3CE_WAY))
        .expect("jump-start");
    act(&mut g, way);
    run(&mut g, first); // the card to discard
    if g.obj(r).zone == Zone::Graveyard {
        act(&mut g, Action::Cast(r));
    }
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n, "one discarded, one drawn");
    assert_eq!(zone(&g, r), Zone::Exile);
}

#[test]
fn fury_divides_four_damage_and_evokes_by_pitching_a_red_card() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fury");
    let red = hand(&mut g, 0, "Lightning Bolt");
    let blue = hand(&mut g, 0, "Opt");
    assert!(!can(&g, Action::CastWith(f, blue)), "a red card");
    act(&mut g, Action::CastWith(f, red));
    let mut picked = 0;
    run(&mut g, move |g| {
        let l = g.legal_actions();
        match g.pending {
            Pending::ChooseTarget(_) => {
                picked += 1;
                match picked {
                    1 => Action::Target(obj(a)),
                    2 => Action::Target(obj(b)),
                    _ if l.contains(&Action::No) => Action::No,
                    _ => l[0],
                }
            }
            Pending::Divide(_) if l.contains(&Action::Amount(2)) => Action::Amount(2),
            _ => l[0],
        }
    });
    assert_eq!(zone(&g, red), Zone::Exile, "the pitched card");
    assert_eq!(
        (zone(&g, a), zone(&g, b)),
        (Zone::Graveyard, Zone::Graveyard),
        "2 and 2"
    );
    assert_eq!(zone(&g, f), Zone::Graveyard, "evoked: sacrificed");
}

#[test]
fn every_lane_w5_pc_card_is_supported() {
    for name in bolt_cards::scripts::W5_PC_SCRIPTED {
        supported(name);
    }
    // Parked, one line per card:
    // Mentor of the Meek: [needs:keyword-trigger] "another creature you control with power 2 or less enters" (W3cH's power trigger includes the source).
    // Arcane Lighthouse: [needs:other] until end of turn, opponents' creatures lose hexproof and shroud and can't have them (Shadowspear's effect is hexproof and indestructible).
    // Champion's Helm: [needs:other] no static condition "as long as equipped creature is legendary".
    // Spell Crumple: [needs:other] counter a spell to the bottom of its owner's library; the spell itself to the bottom as it resolves.
    // Curse of Inertia: [needs:choice] the attacking player chooses the target and tap or untap; once per combat when a player attacks enchanted player.
    // Mimic Vat: [needs:copy] imprint on any nontoken creature dying, return the others, token copy of a card exiled with it (haste, exile at end step).
    // Icon of Ancestry: [needs:other] look at the top three and reveal a creature card of the chosen type (no chosen-type Pick).
    // Scroll of Fate: [needs:other] manifest a card from your hand.
    // Scythe Specter: [needs:count][needs:multiplayer] each player who discarded the greatest mana value loses that much.
    // Hooded Horror: [needs:other] can't be blocked while defending player controls the most creatures or is tied.
    // Warmonger Hellkite: [needs:other] static "all creatures attack each combat if able".
    // Champion of Stray Souls: [needs:cost][needs:count] sacrifice X other creatures for X targets; graveyard ability putting it on top of the library.
    // Grip of Phyresis: [needs:other] gain control of target Equipment, then attach it to the Germ just created.
    // Den Protector: [needs:counters] megamorph (the +1/+1 counter when turned face up for its megamorph cost).
    // Overgrowth: [needs:other] enchanted land adds two additional {G} (the mana Aura adds one).
    // Elder Deep-Fiend: [needs:cost] emerge.
    // Forgotten Creation: [needs:other] skulk.
    // Metalwork Colossus: [needs:cost] {X} less for the total mana value of noncreature artifacts; sacrifice two artifacts from the graveyard.
    // Era of Innovation: [needs:keyword-trigger] "an artifact or Artificer you control enters" (one trigger for an artifact Artificer).
    // Summon: Valefor: [needs:choice] each opponent chooses a creature with the greatest mana value they control to bounce.
    // Cait Sith, Fortune Teller: [needs:count] reflexive pump by the exiled card's mana value.
    // Hero's Heirloom: [needs:other] no static condition "as long as equipped creature is legendary".
    // Furious Rise: [needs:zone-cast] playable until another card is exiled with it.
    // The Warring Triad: [needs:other] not a creature with fewer than eight cards in your graveyard; target player adds the mana; mill as a cost.
    // Astrologian's Planisphere: [needs:keyword-trigger] granted "whenever you draw your third card each turn" trigger.
    // Magma Opus: [needs:other] divided damage among any number of targets alongside two separate tap targets.
    // Shigeki, Jukai Visionary: [needs:count][needs:cost] return-self cost; channel {X}{X} for X targets.
    // Whisperwood Elemental: [needs:other] manifest the top card of your library; granted dies-manifest until end of turn.
    // Telling Time: [needs:other] one to hand, one on top, one on the bottom (no such LookRest).
    // Szadek, Lord of Secrets: [needs:other] combat damage to a player replaced by counters and mill.
    // Desecrator Hag: [needs:choice] the creature card with the greatest power in your graveyard, ties chosen.
    // Spinal Embrace: [needs:other] delayed sacrifice that gains life equal to its toughness if you do.
    // Djinn of Infinite Deceits: [needs:other] "You can't activate this ability during combat."
    // Leafdrake Roost: [needs:other][needs:token=2/2 green and blue Drake creature token with flying] enchanted land's granted activated ability.
    // Volcanic Offering: [needs:choice] targets of an opponent's choice.
    // Benevolent Offering: [needs:multiplayer] choose an opponent for the Spirits and the life (only Intellectual Offering's effects exist).
    // Tornado Elemental: [needs:other] this creature may assign combat damage as though unblocked (Zilortha's covers every non-Human).
    // Round 2:
    // Grab the Prize: [needs:branch] no condition on the discarded card being a nonland card.
    // Suspended Sentence: [needs:other] exile itself with three time counters as it resolves.
    // Kardur, Doomscourge: [needs:other][needs:multiplayer] opponents' creatures attack a player other than you until your next turn.
    // Barbflare Gremlin: [needs:other] mana trigger on any player's lands while tapped.
    // Star Athlete: [needs:choice] its controller may sacrifice it, else 5 damage; blitz.
    // Fear of Burning Alive: [needs:keyword-trigger] delirium noncombat-damage trigger.
    // Skaab Ruinator: [needs:cost] exile three creature cards as an additional cost from both zones.
    // Giggling Skitterspike: [needs:counters] Monstrosity 5 (only Monstrosity X exists).
    // Glitch Interpreter: [needs:other] manifest dread; colorless creatures' combat damage trigger.
    // Growing Dread: [needs:keyword-trigger] manifest dread; "whenever you turn a permanent face up".
    // Disorienting Choice: [needs:choice][needs:multiplayer] each controller may exile; search for that many.
    // Shriekwood Devourer: [needs:count] untap up to X lands by the greatest attacking power.
    // Curator Beastie: [needs:other] manifest dread; colorless creatures enter with two more counters.
    // Athreos, Shroud-Veiled: [needs:counters] coin counters and their return trigger.
    // Ancient Cellarspawn: [needs:count] mana spent less than mana value.
    // Metamorphosis Fanatic: [needs:cost][needs:counters] miracle; lifelink counter.
    // Fear of Sleep Paralysis: [needs:keyword-trigger] eerie; stun counters can't be removed.
    // Thirst for Meaning: [needs:branch] discard two unless you discard an enchantment.
    // Cramped Vents // Access Maze: [needs:other] Room with excess-damage life gain.
    // Vish Kal, Blood Arbiter: [needs:count] counters by sacrificed power; remove all for -X/-X.
    // Chorus of the Conclave: [needs:cost] pay any amount extra for counters on creature spells.
    // Footbottom Feast: [needs:count] any number of graveyard targets to the top.
    // Sigil Captain: [needs:keyword-trigger] "if that creature is 1/1".
    // Alliance of Arms: [needs:count] join forces tokens by the total paid (Liege's version is per player).
    // Trench Gorger: [needs:count] base P/T by lands exiled.
    // Vengeful Rebirth: [needs:branch][needs:count] damage by the returned card's mana value.
    // Crescendo of War: [needs:counters] strife counters scaling attackers and your blockers.
    // Trade Secrets: [needs:choice][needs:multiplayer] repeat at the opponent's choice.
    // Scattering Stroke: [needs:random] clash.
    // Goblin Cadets: [needs:other] target opponent gains control of the source (no plain effect).
    // Jötun Grunt: [needs:cost] cumulative upkeep with graveyard cards.
    // Punishing Fire: [needs:zone-cast] return from graveyard when an opponent gains life.
    // Prison Term: [needs:other] move the Aura onto an entering creature.
    // Gomazoa: [needs:other] blocked creatures to library tops.
    // Spurnmage Advocate: [needs:other] two cards from one opponent's graveyard plus an attacking creature.
    // Lim-Dûl's Vault: [needs:other] repeated look-and-bottom for life.
    // Augury Adept: [needs:other] reveal top to hand and gain life by mana value (only the lose version exists).
    // Act of Authority: [needs:branch] if you do, its controller gains control of this.
    // Survival Cache: [needs:branch] "if you have more life than an opponent".
    // Springjack Pasture: [needs:cost][needs:token=0/1 white Goat creature token] sacrifice X Goats for mana.
    // Stormscape Battlemage: [needs:cost] two separate kickers.
    // Serene Master: [needs:other] exchange powers until end of combat.
    // Fiery Justice: [needs:other] divided damage among any number alongside an opponent gaining life.
    // Furnace Celebration: [needs:keyword-trigger] whenever you sacrifice another permanent.
    // Fell Shepherd: [needs:other] return creature cards put into the graveyard from the battlefield this turn.
    // Brooding Saurian: [needs:other] each player gains control of the nontoken permanents they own.
    // Night Soil: [needs:cost] exile two creature cards from a single graveyard.
    // Twilight Shepherd: [needs:other] return cards put into your graveyard from the battlefield this turn.
    // Celestial Crusader: [needs:other] "other white creatures" of every player (no such scope).
    // Crown of Doom: [needs:other] attackers of you or your planeswalkers; give to a player other than its owner.
    // Fathom Seer: [needs:cost] morph by returning two Islands.
    // Phyrexian Ingester: [needs:count] +X/+Y from the exiled card.
    // Dulcet Sirens: [needs:other] target creature attacks target opponent this turn if able.
    // Promise of Power: [needs:count][needs:token=X/X black Demon creature token with flying] X the cards in your hand.
    // Xathrid Demon: [needs:branch] sacrifice another, else tap and lose 7.
    // Urza's Rage: [needs:other] kicked damage can't be prevented.
    // Round 3:
    // Investigator's Journal: [needs:count][needs:counters] suspect counters by the most creatures a player controls.
    // Battle for Bretagard: [needs:copy][needs:choice] chapter III copies of differently named tokens.
    // Battle at the Helvault: [needs:multiplayer][needs:token=Avacyn, legendary 8/8 white Angel with flying, vigilance, indestructible] exile until the Saga leaves, per player.
    // Starfield of Nyx: [needs:count] enchantments become creatures with base P/T by mana value.
    // The Binding of the Titans: [needs:count] chapter II life per creature card exiled.
    // Cacophony Unleashed: [needs:other] becomes a 6/6 Nightmare God until end of turn.
    // Calix, Destiny's Hand: [needs:other] -3 exile until target enchantment leaves.
    // Nyxborn Behemoth: [needs:cost] {X} less for noncreature enchantments' mana value.
    // Jaya's Phoenix: [needs:copy][needs:zone-cast] copy a loyalty ability; return on casting a planeswalker.
    // Oath of Gideon: [needs:counters] planeswalkers enter with an additional loyalty counter.
    // Guff Rewrites History: [needs:multiplayer][needs:zone-cast] per player shuffle and free cast.
    // The Wanderer: [needs:other] prevent noncombat damage to you and your other permanents.
    // Leori, Sparktouched Hunter: [needs:copy] copy planeswalker abilities of a chosen type.
    // Teyo, Geometric Tactician: [needs:multiplayer] attack only the nearest opponent.
    // Hatchery Sliver: [needs:copy][needs:cost] replicate for Sliver spells.
    // Quick Sliver: [needs:other] any player may cast Slivers as though they had flash.
    // Harsh Mercy: [needs:choice][needs:multiplayer] each player chooses a creature type.
    // For the Ancestors: [needs:other] look at six and take any number of the chosen type.
    // Synapse Sliver: [needs:keyword-trigger] any Sliver's combat damage, its controller draws.
    // Nettling Nuisance: [needs:other][needs:token=4/2 red Pirate creature token that can't block] goaded for the rest of the game.
    // Tegwyll's Scouring: [needs:cost] flash by tapping three fliers.
    // Glen Elendra Liege: [needs:other] "other blue / other black creatures you control" (no color lord excluding the source).
    // Shadow Puppeteers: [needs:other] attacking fliers become 4/4 red Dragons.
    // Nymris, Oona's Trickster: [needs:keyword-trigger] first spell during each opponent's turn.
    // Thrilling Encore: [needs:other] all creature cards put into graveyards from the battlefield this turn.
    // Blightwing Bandit: [needs:keyword-trigger] first spell during each opponent's turn.
    // Quickling: [needs:branch] sacrifice unless you return another creature.
    // Ox Drover: [needs:token=2/4 white Ox creature token] for target opponent (only a 2/2 Ox is grown).
    // Careful Cultivation: [needs:other] granted mana ability while a creature; channel token.
    // Liberated Livestock: [needs:other][needs:token=2/4 white Ox creature token] Auras onto each token.
    // Warbriar Blessing: [needs:other] the enchanted creature fights a target (fight is source or two slots only).
    // Timber Paladin: [needs:count] base P/T by Auras attached.
    // Knickknack Ouphe: [needs:other] put Auras from the top X onto the battlefield.
    // The Caves of Androzani: [needs:counters] stun counters on two; add a counter of a chosen kind.
    // Jo Grant: [needs:cost] granted cycling for historic cards.
    // The First Doctor: [needs:other] search library and/or graveyard for TARDIS.
    // The Third Doctor: [needs:count][needs:choice] noncreature tokens; choice of token.
    // Exterminate!: [needs:cost][needs:copy] replicate by tapping a Dalek.
    // The Valeyard: [needs:other] villainous choices and voting twice.
    // Time Reaper: [needs:other] face-up exiled card to the library bottom.
    // Vislor Turlough: [needs:branch][needs:count] give it away goaded; life by hand size.
    // Clockwork Droid: [needs:other] exert as it attacks for unblockable and scry.
    // The Master, Formed Anew: [needs:copy] takeover counter copy.
    // Don't Blink: [needs:other] creatures entering from exile are shuffled away.
    // The Rani: [needs:other] Mark of the Rani Aura token; goaded creature's damage trigger.
    // Confession Dial: [needs:zone-cast] grant escape to a legendary creature card.
    // Lunar Hatchling: [needs:cost] escape exiling a land you control.
    // Impending Flux: [needs:count][needs:cost] paradox count; foretell.
    // Frost Fair Lure Fish: [needs:cost][needs:other] foretell; Fish can't be blocked by Humans.
    // Me, the Immortal: [needs:counters] counters kept between zones.
    // Wibbly-wobbly, Timey-wimey: [needs:counters] time travel.
    // As Foretold: [needs:cost] free cast by time counters.
    // Sibylline Soothsayer: [needs:other] give suspend to the revealed card.
    // The Parting of the Ways: [needs:counters] give suspend; time travel.
    // The Eleventh Hour: [needs:copy] copy as a legendary Alien named Prisoner Zero.
    // Sally Sparrow: [needs:keyword-trigger] other creatures leave, once each turn; flash for creatures.
    // Out of Time: [needs:other] phase out until it leaves; vanishing.
    // Round 4:
    // Vault 87: Forced Evolution: [needs:count] Mutant gains and draw by greatest Mutant power.
    // Strong, the Brutish Thespian: [needs:other] gain life rather than lose it from radiation.
    // Glowing One: [needs:keyword-trigger] whenever a player mills a nonland card.
    // Agent Frank Horrigan: [needs:other] indestructible as long as it attacked this turn.
    // Hancock, Ghoulish Mayor: [needs:count] +X/+X by counters on it to Zombies or Mutants.
    // Bloatfly Swarm: [needs:counters] damage replaced by removing counters and rad.
    // Vault 112: Sadistic Simulation: [needs:cost][needs:zone-cast] pay any amount of energy; free play.
    // Plasma Caster: [needs:random] coin flip.
    // Expert-Level Safe: [needs:choice][needs:multiplayer] secret number choice.
    // The Motherlode, Excavator: [needs:count] energy by that player's nonbasic lands.
    // Curie, Emergent Intelligence: [needs:copy] becomes a copy with an extra ability.
    // Vault 13: Dweller's Journey: [needs:multiplayer][needs:choice] per-player exile; return two chosen.
    // Overencumbered: [needs:multiplayer][needs:token=Junk] enchant opponent; pay per artifact or no attacks.
    // Vault 101: Birthday Party: [needs:zone-cast] Aura or Equipment from hand or graveyard.
    // Duchess, Wayward Tavernkeep: [needs:counters] quest counter on the damaging creature; Junk token.
    // Megaton's Fate: [needs:other] each player gets four rad counters (no rad-each-player effect).
    // Grim Reaper's Sprint: [needs:cost][needs:branch] morbid reduction; extra combat if main phase.
    // Vault 21: House Gambit: [needs:count] Treasures by matching mana values.
    // Acquired Mutation: [needs:other] goaded by an Aura; defending player gets rad counters.
    // Cataclysmic Prospecting: [needs:count] Treasures by Desert mana spent.
    // Magmatic Insight: [needs:cost] discard a land card as an additional cost.
    // Winding Way: [needs:choice] choose creature or land.
    // Dune Chanter: [needs:other] lands and land cards are Deserts.
    // Silhana Ledgewalker: [needs:other] can't be blocked except by fliers.
    // Dream-Thief's Bandana: [needs:zone-cast] exile that player's top card face down, playable.
    // Pteramander: [needs:cost][needs:counters] adapt with a graveyard reduction.
    // Crackling Spellslinger: [needs:copy] grant storm.
    // Leyline Dowser: [needs:cost] tap a legendary creature to untap.
    // Forger's Foundry: [needs:zone-cast] exile and free-cast instants.
    // Rot Hulk: [needs:count] X targets by number of opponents.
    // God-Pharaoh's Gift: [needs:copy] copy as a 4/4 black Zombie.
    // Gate to the Afterlife: [needs:other] search graveyard, hand and/or library for a named card.
    // Zombie Master: [needs:other] grant swampwalk and regeneration to other Zombies.
    // Lost Monarch of Ifnir: [needs:keyword-trigger] afflict grant; Zombie combat damage condition.
    // Peema Aether-Seer: [needs:count][needs:other] energy by greatest power; target blocks if able.
    // Solar Array: [needs:other] sunburst grant.
    // Depthshaker Titan: [needs:other] melee; animate any number of artifacts.
    // Long-Range Sensor: [needs:zone-cast] discover 4.
    // Lux Artillery: [needs:count] sunburst; thirty counters.
    // Pentad Prism: [needs:counters] sunburst charge counters.
    // Moxite Refinery: [needs:counters][needs:cost] remove X counters.
    // Cloud Key: [needs:choice] choose a card type.
    // Soul of Windgrace: [needs:other] a land card from any graveyard (only your graveyard exists).
    // Evendo Brushrazer: [needs:keyword-trigger][needs:zone-cast] sacrifice trigger and exiled plays.
    // Worldsoul's Rage: [needs:count] up to X lands from hand and/or graveyard.
    // Groundskeeper: [needs:other] basic_only isn't checked on graveyard cards (any land card would match).
    // Grave Venerations: [needs:branch] intervening "if you're the monarch" (only a resolution check exists).
    // The Reaper, King No More: [needs:counters][needs:keyword-trigger] -1/-1 counter creature dies, once each turn.
    // Kulrath Knight: [needs:other] wither; creatures with counters can't attack or block.
    // Flourishing Defenses: [needs:keyword-trigger] whenever a -1/-1 counter is put on a creature.
    // The Scorpion God: [needs:keyword-trigger] creature with a -1/-1 counter dies.
    // Incandescent Soulstoke: [needs:other] Elemental from hand with haste, sacrifice at end step.
    // Jegantha, the Wellspring: [needs:other] mana that can't pay generic costs.
    // Horde of Notions: [needs:zone-cast] play an Elemental from the graveyard free.
    // Abundant Countryside: [needs:other][needs:token=1/1 colorless Shapeshifter with changeling] creature-only mana.
    // Titan of Industry: [needs:other] shield counter on a creature you control (not targeted).
    // Haunting Voyage: [needs:choice][needs:cost] chosen type; foretell.
    // Continue?: [needs:other] up to four creature cards put there from the battlefield this turn.
}
