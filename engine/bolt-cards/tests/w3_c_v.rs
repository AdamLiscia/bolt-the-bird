//! Cards push 3, core lane V: "strange new worlds" (differently named lands). Scripts in
//! src/scripts/w3_c_v.rs, the piece in bolt-core's game/w3c_v.rs. Helpers copied from
//! tests/w3_c_a.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_lands(n, 5, &BASICS)
}

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// `game_n` with `k` of each of these lands per player.
fn game_lands(n: usize, k: usize, lands: &[&str]) -> Game {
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
        for &land in lands {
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

#[test]
fn every_lane_w3_c_v_card_is_supported() {
    // All-Fates Scroll: scripted on core-w3-a
    // The Traveler: scripted on core-w3-a
    // Pah-Wraith: scripted on core-w3-a
    // Christine Chapel, Combat Medic: scripted on core-w3-a
    // Looked at, but parked:
    // Cloak and Phaser: [needs:token=2/2 black Romulan creature] its discount is `Reduction::W3cVPerLandName`; branch tok4-w3 grows the token as "romulan_2_2_black"
    // Lieutenant Nyota Uhura: [needs:zone-cast] a free cast "from among them" must also offer an Adventure or Omen card's instant or sorcery half, which free-cast windows don't
    // Colossal Clone Master: [needs:copy] a copy with a rider that sets power and toughness by a count
    let missing: Vec<&&str> = bolt_cards::scripts::W3_C_V_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// How many of player `p`'s lands are tapped.
fn tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Activates and resolves `id`'s ability `n`: how many lands it took (one mana each).
fn cost_of(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) -> usize {
    let before = tapped(g, 0);
    act(g, Action::Activate(id, n));
    run(g, f);
    tapped(g, 0) - before
}

/// `names` on top of `p`'s library, the first one on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

/// Answers decisions with the first of `want` that's legal now, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// The objects offered by the open decision.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes priority until player `q` has it.
fn pass_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 10, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

// ---- The count ----

#[test]
fn differently_named_lands_counts_current_names_once_each() {
    let mut g = game2();
    assert_eq!(g.w3cv_land_names(0), 5, "five of each basic: five names");
    put(&mut g, 1, "Wastes");
    assert_eq!(g.w3cv_land_names(0), 5, "an opponent's land doesn't count");
    put(&mut g, 0, "Memnite");
    assert_eq!(g.w3cv_land_names(0), 5, "nor a nonland");
    put(&mut g, 0, "Snow-Covered Forest");
    assert_eq!(g.w3cv_land_names(0), 6, "a Forest by type, but not by name");
    put(&mut g, 0, "Command Tower");
    let token = put(&mut g, 0, "Command Tower");
    g.objects[token.0 as usize].copy_token = true;
    assert_eq!(g.w3cv_land_names(0), 7, "a token copy shares the name");
    put(&mut g, 0, "Dryad Arbor");
    assert_eq!(g.w3cv_land_names(0), 8, "a land creature is a land");
    // Two of one double-faced land, then one of them with its other face up.
    let pathway = "Blightstep Pathway // Searstep Pathway";
    put(&mut g, 0, pathway);
    let back = put(&mut g, 0, pathway);
    assert_eq!(g.w3cv_land_names(0), 9);
    g.objects[back.0 as usize].transformed = true;
    assert_eq!(g.w3cv_land_names(0), 10, "each face has its own name");
    // A face-down permanent has no name.
    g.objects[back.0 as usize].face_down = true;
    assert_eq!(g.w3cv_land_names(0), 9);
}

#[test]
fn a_land_that_becomes_a_copy_has_the_copied_name() {
    let mut g = game2();
    let stage = put(&mut g, 0, "Thespian's Stage");
    assert_eq!(g.w3cv_land_names(0), 6);
    let plains = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Plains")
        .expect("a Plains");
    let n = (0..4)
        .find(|&n| g.legal_actions().contains(&Action::Activate(stage, n)))
        .expect("the copy ability");
    activate(&mut g, stage, n, pick(vec![Target::Object(plains)]));
    assert_eq!(g.def_of(stage).name, "Plains");
    assert_eq!(g.w3cv_land_names(0), 5);
}

// ---- Power and toughness ----

#[test]
fn captain_pike_is_as_big_as_the_land_names_and_plays_lands_off_the_top() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Captain Pike, Fullness of Time");
    assert_eq!(pt(&g, card), (5, 5), "in every zone (CR 604.3)");
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    assert_eq!(pt(&g, card), (5, 5));
    let [wastes] = on_top(&mut g, 0, &["Wastes"])[..] else {
        unreachable!()
    };
    act(&mut g, Action::PlayLand(wastes));
    settle(&mut g);
    assert_eq!(zone(&g, wastes), Zone::Battlefield);
    assert_eq!(pt(&g, card), (6, 6));
    let [bears] = on_top(&mut g, 0, &["Grizzly Bears"])[..] else {
        unreachable!()
    };
    assert!(!g.legal_actions().contains(&Action::Cast(bears)), "lands only");
}

// ---- Enters triggers and spells ----

#[test]
fn excalbian_gamemaster_makes_officers_and_grows_on_each_death() {
    let mut g = game2();
    let e = play(&mut g, "Excalbian Gamemaster", first);
    let officers = tokens(&g, 0, "Officer");
    assert_eq!(officers.len(), 5);
    assert_eq!(pt(&g, officers[0]), (1, 1));
    let red = [false, false, false, true, false];
    assert_eq!(g.colors_of(officers[0]), red);
    // One of them dies, then the Gamemaster itself.
    let grow = officers[1];
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Object(officers[0])));
    run(&mut g, pick(vec![Target::Object(grow)]));
    assert_eq!(counters(&g, grow), 1);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(Target::Object(e)));
    run(&mut g, pick(vec![Target::Object(grow)]));
    assert_eq!(zone(&g, e), Zone::Graveyard);
    assert_eq!(counters(&g, grow), 2);
}

#[test]
fn deep_space_scan_draws_and_lifts_the_maximum_until_your_next_turn() {
    let mut g = game_n(4);
    for _ in 0..6 {
        hand(&mut g, 0, "Murder");
        hand(&mut g, 2, "Murder");
        hand(&mut g, 2, "Murder");
    }
    let before = hn(&g, 0);
    play(&mut g, "Deep Space Scan", first);
    assert_eq!(hn(&g, 0), before + 5);
    assert!(hn(&g, 0) > 7 && hn(&g, 2) > 7);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(hn(&g, 0), before + 5, "nothing discarded at your cleanup");
    let three = g.turn + 2;
    advance(&mut g, |g| g.turn == three);
    assert_eq!(hn(&g, 2), 7, "seat 2 still discards down to seven");
    // Your next turn: the usual maximum again.
    turn_of(&mut g, 7, 0);
    assert!(hn(&g, 0) > 7);
    advance(&mut g, |g| g.turn == 8);
    assert_eq!(hn(&g, 0), 7);
}

#[test]
fn the_destruction_of_praxis_shrinks_everything_and_makes_warriors_at_six() {
    for (extra, size, warriors) in [(None, 1, 0), (Some("Wastes"), 0, 2)] {
        let mut g = game2();
        if let Some(land) = extra {
            put(&mut g, 0, land);
        }
        let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
        let titan = put(&mut g, 1, "Sun Titan"); // 6/6
        play(&mut g, "The Destruction of Praxis", first);
        assert_eq!(
            (zone(&g, mine), zone(&g, theirs)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        if size > 0 {
            assert_eq!(pt(&g, titan), (size, size));
        } else {
            assert_eq!(zone(&g, titan), Zone::Graveyard);
        }
        let made = tokens(&g, 0, "Klingon Warrior");
        assert_eq!(
            made.len(),
            warriors,
            "after the shrinking, so it doesn't hit them"
        );
        for &w in &made {
            assert_eq!(pt(&g, w), (2, 1));
            assert!(g.keywords(w).has(Keywords::HASTE));
        }
        if size > 0 {
            advance(&mut g, |g| g.turn == 4);
            assert_eq!(pt(&g, titan), (6, 6), "until end of turn");
        }
    }
}

// ---- Costs ----

#[test]
fn suus_mahna_practitioner_costs_less_but_never_its_blue() {
    let mut g = game2();
    let s = put(&mut g, 0, "Suus Mahna Practitioner");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let to = Target::Object(bears);
    assert_eq!(
        cost_of(&mut g, s, 0, pick(vec![to])),
        1,
        "{{4}}{{U}} less five: {{U}}"
    );
    assert!(g.obj(bears).tapped && g.obj(s).tapped);
}

#[test]
fn astute_terraformer_costs_less_and_works_once_each_turn() {
    let mut g = game2();
    let t = put(&mut g, 0, "Astute Terraformer");
    assert_eq!(cost_of(&mut g, t, 0, first), 1);
    assert_eq!(pt(&g, t), (4, 4));
    assert!(
        !g.legal_actions().contains(&Action::Activate(t, 0)),
        "once each turn"
    );
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(pt(&g, t), (2, 2));
    turn_of(&mut g, 5, 0);
    put(&mut g, 0, "Wastes");
    assert_eq!(cost_of(&mut g, t, 0, first), 0, "six names: free");
    assert_eq!(pt(&g, t), (4, 4));
}

#[test]
fn the_discount_applies_after_training_grounds() {
    // Training Grounds can't take a cost below one mana, so it goes first: {6}, {4}, nothing.
    let mut g = game2();
    put(&mut g, 0, "Training Grounds");
    let t = put(&mut g, 0, "Astute Terraformer");
    assert_eq!(cost_of(&mut g, t, 0, first), 0);
    assert_eq!(pt(&g, t), (4, 4));
}

#[test]
fn warp_speed_finds_a_planet_untaps_lands_and_cashes_in() {
    let mut g = game2();
    let [bajor, bears] = on_top(&mut g, 0, &["Bajor", "Grizzly Bears"])[..] else {
        unreachable!()
    };
    let w = hand(&mut g, 0, "Warp Speed");
    act(&mut g, Action::Cast(w));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        seen.extend(offered(g));
        choose(vec![Action::Pick(bajor)])(g)
    });
    assert!(
        seen.contains(&bajor) && !seen.contains(&bears),
        "a basic land or Planet card"
    );
    assert_eq!(zone(&g, bajor), Zone::Hand);
    let cove = hand(&mut g, 0, "Tranquil Cove"); // "This land enters tapped."
    act(&mut g, Action::PlayLand(cove));
    settle(&mut g);
    assert!(!g.obj(cove).tapped);
    assert_eq!(g.w3cv_land_names(0), 6);
    let before = hn(&g, 0);
    assert_eq!(cost_of(&mut g, w, 0, first), 3, "{{7}}{{U}}{{U}} less six");
    assert_eq!(hn(&g, 0), before + 2);
    assert_eq!(zone(&g, w), Zone::Graveyard);
}

#[test]
fn survey_mechan_hits_one_player_and_helps_another() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Survey Mechan");
    let hands: Vec<usize> = (0..4).map(|p| hn(&g, p)).collect();
    let mut wanted = vec![Target::Player(3), Target::Player(2)].into_iter();
    let spent = cost_of(&mut g, m, 0, |_| {
        Action::Target(wanted.next().expect("two targets"))
    });
    assert_eq!(spent, 5, "{{10}} less five");
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(life(&g), [40, 40, 43, 37]);
    let drew: Vec<usize> = (0..4).map(|p| hn(&g, p) - hands[p]).collect();
    assert_eq!(drew, [0, 0, 3, 0]);
}

#[test]
fn fungal_colossus_costs_less_per_land_name() {
    let mut g = game2();
    let before = tapped(&g, 0);
    let f = play(&mut g, "Fungal Colossus", first);
    assert_eq!(tapped(&g, 0) - before, 2, "{{6}}{{G}} less five");
    assert_eq!(pt(&g, f), (5, 5));
}

// ---- Other activated abilities ----

#[test]
fn emil_makes_a_fractal_with_a_counter_per_name() {
    let mut g = game2();
    let e = put(&mut g, 0, "Emil, Vastlands Roamer");
    assert_eq!(cost_of(&mut g, e, 0, first), 5, "no discount here");
    let [fractal] = tokens(&g, 0, "Fractal")[..] else {
        panic!("one Fractal")
    };
    assert_eq!((counters(&g, fractal), pt(&g, fractal)), (5, (5, 5)));
    assert_eq!(g.colors_of(fractal), [false, true, false, false, true]);
    assert!(g.keywords(fractal).has(Keywords::TRAMPLE));
    assert!(!g.keywords(e).has(Keywords::TRAMPLE), "no counters on Emil");
}

#[test]
fn seven_of_nine_keeps_the_card_with_five_names() {
    for (lands, kept) in [(&BASICS[..], 1), (&BASICS[..4], 0)] {
        let mut g = game_lands(2, 5, lands);
        put(&mut g, 0, "Seven of Nine, Unassimilated");
        advance(&mut g, |g| {
            g.turn == 5 && g.step == Step::Draw && g.items.is_empty()
        });
        while g.step == Step::Draw {
            act(&mut g, Action::PassPriority);
        }
        let before = hn(&g, 0);
        let mut discards = 0;
        run(&mut g, |g| {
            assert!(
                matches!(g.decision, Some(Decision::Discard { .. })),
                "{:?}",
                g.decision
            );
            discards += 1;
            first(g)
        });
        assert_eq!(g.step, Step::Main1);
        assert_eq!((hn(&g, 0), discards), (before + kept, 1 - kept));
    }
}

#[test]
fn seven_of_nine_becomes_7_9_for_good_with_seven_names() {
    let mut g = game2();
    let s = put(&mut g, 0, "Seven of Nine, Unassimilated");
    put(&mut g, 0, "Wastes");
    put(&mut g, 0, "Plains");
    assert!(!g.legal_actions().contains(&Action::Activate(s, 0)), "six names");
    put(&mut g, 0, "Command Tower");
    activate(&mut g, s, 0, first);
    assert_eq!(pt(&g, s), (7, 9));
    g.objects[s.0 as usize].counters = 1;
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, s), (8, 10), "a base, with no duration");
}

// ---- Species 8472 ----

#[test]
fn species_8472_gains_life_and_artifact_creatures_cant_block_it() {
    let mut g = game2();
    play(&mut g, "Species 8472", first);
    assert_eq!(life(&g), [45, 40]);
    let species = put(&mut g, 0, "Species 8472");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let (memnite, wall) = (put(&mut g, 1, "Memnite"), put(&mut g, 1, "Grizzly Bears"));
    attack(&mut g, &[species, bears], 1, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let l = g.legal_actions();
    let can = |blocker, attacker| l.contains(&Action::Block { blocker, attacker });
    assert!(!can(memnite, species));
    assert!(can(wall, species));
    assert!(can(memnite, bears), "another attacker is blocked as before");
}

#[test]
fn species_8472_hides_from_opponents_artifact_abilities_only() {
    let mut g = game_n(4);
    let (species, bears) = (put(&mut g, 0, "Species 8472"), put(&mut g, 0, "Grizzly Bears"));
    let mine = put(&mut g, 0, "Triskelion");
    let theirs = put(&mut g, 2, "Triskelion");
    for t in [mine, theirs] {
        g.objects[t.0 as usize].counters = 3;
    }
    let sanctum = put(&mut g, 2, "Sanctum of Tranquil Light"); // an enchantment's ability
    act(&mut g, Action::Activate(mine, 0));
    assert!(object_targets(&g).contains(&species), "your own artifact");
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    pass_to(&mut g, 2);
    act(&mut g, Action::Activate(theirs, 0));
    let t = object_targets(&g);
    assert!(!t.contains(&species));
    assert!(t.contains(&bears), "another creature is a target as before");
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    pass_to(&mut g, 2);
    act(&mut g, Action::Activate(sanctum, 0));
    assert!(object_targets(&g).contains(&species));
    act(&mut g, Action::Target(Target::Object(species)));
    settle(&mut g);
    // An artifact spell or any other spell isn't an ability.
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    pass_to(&mut g, 2);
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&species));
}

// ---- Ensign Pavel Chekov (`Decision::ChooseExiledToPlay`) ----

#[test]
fn ensign_chekov_takes_a_land_from_each_opponent_for_as_long_as_its_exiled() {
    let mut g = game_n(4);
    let one = on_top(
        &mut g,
        1,
        &["Murder", "Wastes", "Bajor", "Murder", "Murder", "Orion"],
    );
    let two = on_top(
        &mut g,
        2,
        &["Command Tower", "Murder", "Bajor", "Murder", "Murder"],
    );
    let three = on_top(
        &mut g,
        3,
        &["Murder", "Murder", "Murder", "Grizzly Bears", "Murder"],
    );
    let mut asked = Vec::new();
    let c = hand(&mut g, 0, "Ensign Pavel Chekov");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(0), "you choose");
        assert!(matches!(g.decision, Some(Decision::ChooseExiledToPlay { .. })));
        assert_eq!(g.legal_actions().len(), offered(g).len(), "a land must be chosen");
        asked.push(offered(g));
        choose(vec![Action::Pick(one[2]), Action::Pick(two[0])])(g)
    });
    assert_eq!(
        asked,
        [vec![one[1], one[2]], vec![two[0], two[2]]],
        "no land from seat 3: not asked"
    );
    for x in one[..5].iter().chain(&two).chain(&three) {
        assert_eq!(zone(&g, *x), Zone::Exile);
    }
    assert_eq!(zone(&g, one[5]), Zone::Library, "five each");
    let playable = |g: &Game, x| g.legal_actions().contains(&Action::PlayLand(x));
    assert!(playable(&g, one[2]) && playable(&g, two[0]));
    assert!(
        !playable(&g, one[1]) && !playable(&g, two[2]),
        "only the chosen ones"
    );
    act(&mut g, Action::PlayLand(two[0]));
    settle(&mut g);
    assert_eq!(
        (zone(&g, two[0]), g.obj(two[0]).controller),
        (Zone::Battlefield, 0)
    );
    // Two turns of yours later, still.
    turn_of(&mut g, 11, 0);
    assert!(playable(&g, one[2]));
}

#[test]
fn end_blaze_epiphanys_card_still_expires_with_chekov_around() {
    // The same decision, asked by an existing card: until the end of your next turn.
    let mut g = game2();
    put(&mut g, 0, "Ensign Pavel Chekov");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let top = on_top(&mut g, 0, &["Wastes", "Grizzly Bears"]);
    let e = hand(&mut g, 0, "End-Blaze Epiphany");
    act(&mut g, Action::CastX(e, 2));
    act(&mut g, Action::Target(Target::Object(bears)));
    run(&mut g, choose(vec![Action::Pick(top[0])]));
    let playable = |g: &Game| g.legal_actions().contains(&Action::PlayLand(top[0]));
    assert!(playable(&g));
    turn_of(&mut g, 5, 0);
    assert!(playable(&g));
    turn_of(&mut g, 7, 0);
    assert!(!playable(&g));
}

// ---- Branching Timeline (`Decision::ExiledAuraEntersAttachedTo`) ----

#[test]
fn branching_timeline_puts_every_permanent_in_tapped() {
    let mut g = game2();
    let (mine, theirs) = (put(&mut g, 0, "Memnite"), put(&mut g, 1, "Grizzly Bears"));
    let top = on_top(
        &mut g,
        0,
        &[
            "Murder",
            "Grizzly Bears",
            "Pacifism",
            "Wastes",
            "Shock",
            "Memnite",
        ],
    );
    let library = g.players[0].library.len();
    let mut asked = Vec::new();
    let t = hand(&mut g, 0, "Branching Timeline");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| {
        assert_eq!(zone(g, top[1]), Zone::Library, "nothing has entered yet");
        asked.push(offered(g));
        Action::Pick(theirs)
    });
    assert_eq!(asked, [vec![mine, theirs]], "a host already on the battlefield");
    for x in [top[1], top[2], top[3]] {
        assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, 0));
        assert!(g.obj(x).tapped, "{}", g.def_of(x).name);
    }
    assert_eq!(g.obj(top[2]).attached_to.map(|a| a.0), Some(theirs));
    assert_eq!(zone(&g, top[5]), Zone::Library, "five cards");
    assert_eq!(g.players[0].library.last(), Some(&top[5]));
    assert_eq!(g.players[0].library.len(), library - 3);
    let mut bottom = g.players[0].library[..2].to_vec();
    bottom.sort_unstable_by_key(|x| x.0);
    let mut rest = vec![top[0], top[4]];
    rest.sort_unstable_by_key(|x| x.0);
    assert_eq!(bottom, rest);
}

#[test]
fn branching_timeline_leaves_an_aura_with_no_host_and_warp_speed_untaps_the_lands() {
    let mut g = game2();
    put(&mut g, 0, "Warp Speed");
    let top = on_top(
        &mut g,
        0,
        &["Pacifism", "Grizzly Bears", "Wastes", "Shock", "Murder"],
    );
    play(&mut g, "Branching Timeline", |g| {
        panic!("nothing to ask: {:?}", g.decision)
    });
    assert_eq!(
        zone(&g, top[0]),
        Zone::Library,
        "the Bears enter with it, too late to enchant"
    );
    assert!(
        g.players[0].library[..3].contains(&top[0]),
        "to the bottom with the rest"
    );
    assert!(g.obj(top[1]).tapped);
    assert!(!g.obj(top[2]).tapped, "lands you control enter untapped");
}

#[test]
fn deep_space_9_still_asks_for_its_own_auras() {
    // The same decision, asked by an existing card, right after Branching Timeline asked it.
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    on_top(&mut g, 0, &["Pacifism", "Shock", "Shock", "Shock", "Shock"]);
    play(&mut g, "Branching Timeline", choose(vec![Action::Pick(theirs)]));
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
    let top = on_top(&mut g, 0, &["Wastes", "Pacifism", "Shock", "Memnite"]);
    play(&mut g, "Deep Space 9", choose(vec![Action::Pick(theirs)]));
    for x in [top[0], top[1], top[3]] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert!(!g.obj(x).tapped);
    }
    assert_eq!(g.obj(top[1]).attached_to.map(|a| a.0), Some(theirs));
    assert_eq!(zone(&g, top[2]), Zone::Exile);
}

// ---- From hand (`Decision::PutFromAmong`) ----

#[test]
fn lt_arex_draws_three_and_puts_up_to_three_lands_in_tapped() {
    let mut g = game2();
    on_top(&mut g, 0, &["Bajor", "Murder", "Murder"]);
    let kept = hand(&mut g, 0, "Wastes");
    let tower = hand(&mut g, 0, "Command Tower");
    let arbor = hand(&mut g, 0, "Dryad Arbor");
    let extra = hand(&mut g, 0, "Plains");
    let a = hand(&mut g, 0, "Lt. Arex, Ever-Adapting");
    assert_eq!(pt(&g, a), (5, 5));
    act(&mut g, Action::Cast(a));
    let before = hn(&g, 0);
    let mut asked = 0;
    run(&mut g, |g| {
        assert!(offered(g).iter().all(|&x| g.def_of(x).types.land));
        assert!(g.legal_actions().contains(&Action::No));
        asked += 1;
        choose(vec![
            Action::Pick(tower),
            Action::Pick(arbor),
            Action::Pick(extra),
        ])(g)
    });
    assert_eq!(asked, 3, "up to three");
    assert_eq!(hn(&g, 0), before + 3 - 3);
    for x in [tower, arbor, extra] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert!(g.obj(x).tapped);
    }
    assert_eq!(zone(&g, kept), Zone::Hand);
    assert_eq!(pt(&g, a), (7, 7));
    assert!(g.keywords(a).has(Keywords::TRAMPLE));
}

#[test]
fn lt_arexs_lands_are_optional_and_warp_speed_untaps_them() {
    let mut g = game2();
    put(&mut g, 0, "Warp Speed");
    let (tower, wastes) = (hand(&mut g, 0, "Command Tower"), hand(&mut g, 0, "Wastes"));
    let mut picks = vec![Action::Pick(tower), Action::No].into_iter();
    play(&mut g, "Lt. Arex, Ever-Adapting", |_| {
        picks.next().expect("two questions")
    });
    assert_eq!(
        (zone(&g, tower), zone(&g, wastes)),
        (Zone::Battlefield, Zone::Hand)
    );
    assert!(!g.obj(tower).tapped);
}

#[test]
fn chief_scott_builds_a_creature_or_a_ship() {
    let mut g = game2();
    let scott = put(&mut g, 0, "Chief Montgomery Scott");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let ship = hand(&mut g, 0, "Sledge-Class Seedship");
    let other = hand(&mut g, 0, "Training Grounds");
    act(&mut g, Action::Activate(scott, 0));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        seen = offered(g);
        Action::Pick(bears)
    });
    assert!(seen.contains(&bears) && seen.contains(&ship) && !seen.contains(&other));
    assert_eq!((counters(&g, bears), pt(&g, bears)), (5, (7, 7)));
    assert!(!g.obj(bears).tapped);
    // The Spacecraft gets charge counters instead.
    g.objects[scott.0 as usize].tapped = false;
    activate(&mut g, scott, 0, choose(vec![Action::Pick(ship)]));
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    assert_eq!((g.obj(ship).kind_counters, counters(&g, ship)), (5, 0));
    // Declining, then a creature cast the usual way: no counters.
    let more = hand(&mut g, 0, "Grizzly Bears");
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
    activate(&mut g, scott, 0, |_| Action::No);
    assert_eq!(zone(&g, more), Zone::Hand);
    cast_with(&mut g, more, first);
    assert_eq!((zone(&g, more), counters(&g, more)), (Zone::Battlefield, 0));
}

#[test]
fn expand_the_sphere_still_uses_the_same_question_its_own_way() {
    // `Decision::PutFromAmong` from an existing card, right after Lt. Arex asked it.
    let mut g = game2();
    let tower = hand(&mut g, 0, "Command Tower");
    play(
        &mut g,
        "Lt. Arex, Ever-Adapting",
        choose(vec![Action::Pick(tower), Action::No]),
    );
    let top = on_top(
        &mut g,
        0,
        &["Wastes", "Bajor", "Murder", "Murder", "Murder", "Murder"],
    );
    play(
        &mut g,
        "Expand the Sphere",
        choose(vec![Action::Pick(top[0]), Action::Pick(top[1]), Action::Yes]),
    );
    for x in [top[0], top[1]] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert!(g.obj(x).tapped);
    }
    assert_eq!(
        zone(&g, top[2]),
        Zone::Library,
        "the rest to the bottom, not to hand"
    );
}

// ---- Existing cards at the other hooks ----

#[test]
fn sanctum_of_tranquil_lights_cost_is_unchanged() {
    let mut g = game2();
    put(&mut g, 0, "Suus Mahna Practitioner");
    let sanctum = put(&mut g, 0, "Sanctum of Tranquil Light");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let to = pick(vec![Target::Object(bears)]);
    assert_eq!(cost_of(&mut g, sanctum, 0, to), 5, "{{5}}{{W}} less one Shrine");
}
