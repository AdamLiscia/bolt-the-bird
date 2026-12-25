//! Cards push 5, lane AF: the next most-used Commander cards (pool round 6). Scripts in src/scripts/w5_af.rs.
//! Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

/// Activates `src`'s ability `n`, answering with `f`, and resolves everything.
fn activate(g: &mut Game, src: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(src, n));
    run(g, f);
}

/// Casts `aura` from hand onto `host`.
fn enchant(g: &mut Game, aura: ObjId, host: ObjId) {
    cast_with(g, aura, want(vec![at(host)]));
}

// ---- Batch 1 ----

#[test]
fn poison_the_blade_grants_deathtouch_and_draws() {
    supported("Poison the Blade");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Poison the Blade");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::DEATHTOUCH));
    assert_eq!(hand_len(&g, 0), n - 1 + 1);
}

#[test]
fn mark_of_fury_grants_haste_and_returns_at_the_end_step() {
    supported("Mark of Fury");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mark of Fury");
    enchant(&mut g, m, bear);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(
        zone(&g, m),
        Zone::Hand,
        "back to its owner's hand at the end step"
    );
}

#[test]
fn rohirrim_lancer_tempts_you_when_it_dies() {
    supported("Rohirrim Lancer");
    let mut g = game2();
    let l = put(&mut g, 0, "Rohirrim Lancer");
    put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(l).has(Keywords::MENACE));
    murder(&mut g, l, first);
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn carrier_thrall_leaves_an_eldrazi_scion() {
    supported("Carrier Thrall");
    let mut g = game2();
    let c = put(&mut g, 0, "Carrier Thrall");
    murder(&mut g, c, first);
    let scions = tokens(&g, 0, "Eldrazi Scion");
    assert_eq!(scions.len(), 1);
    assert_eq!(pt(&g, scions[0]), (1, 1));
}

#[test]
fn mineshaft_spider_may_mill_two() {
    supported("Mineshaft Spider");
    for yes in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Mineshaft Spider");
        let n = g.players[0].library.len();
        cast_with(&mut g, c, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.players[0].library.len(), if yes { n - 2 } else { n });
    }
}

#[test]
fn walker_of_secret_ways_returns_a_ninja_only_on_your_turn() {
    supported("Walker of Secret Ways");
    let mut g = game2();
    let w = put(&mut g, 0, "Walker of Secret Ways");
    let bear = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, w, 1, want(vec![at(w)]));
    assert_eq!(zone(&g, w), Zone::Hand);
    let w2 = put(&mut g, 0, "Walker of Secret Ways");
    turn_of(&mut g, 4, 1);
    // Seat 0 gets priority on seat 1's turn: the ability isn't offered.
    act(&mut g, Action::PassPriority);
    assert!(!g.legal_actions().contains(&Action::Activate(w2, 1)));
    let _ = bear;
}

#[test]
fn hookblade_veteran_flies_only_on_your_turn() {
    supported("Hookblade Veteran");
    let mut g = game2();
    let h = put(&mut g, 0, "Hookblade Veteran");
    assert!(g.keywords(h).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(h).has(Keywords::FLYING));
}

#[test]
fn bhaals_invoker_hits_each_opponent_for_four() {
    supported("Bhaal's Invoker");
    let mut g = game_with(4, 2);
    let b = put(&mut g, 0, "Bhaal's Invoker");
    let before = life(&g);
    activate(&mut g, b, 0, first);
    let after = life(&g);
    assert_eq!(after[0], before[0]);
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 4, "seat {q}");
    }
}

#[test]
fn aspect_of_gorgon_gives_plus_one_plus_three_and_deathtouch() {
    supported("Aspect of Gorgon");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aspect of Gorgon");
    enchant(&mut g, a, bear);
    assert_eq!(pt(&g, bear), (3, 5));
    assert!(g.keywords(bear).has(Keywords::DEATHTOUCH));
}

#[test]
fn amaranthine_wall_gains_indestructible() {
    supported("Amaranthine Wall");
    let mut g = game2();
    let w = put(&mut g, 0, "Amaranthine Wall");
    activate(&mut g, w, 0, first);
    assert!(g.keywords(w).has(Keywords::INDESTRUCTIBLE));
    murder(&mut g, w, first);
    assert_eq!(zone(&g, w), Zone::Battlefield);
}

#[test]
fn kargan_warleader_and_chief_of_the_edge_pump_other_warriors() {
    supported("Kargan Warleader");
    supported("Chief of the Edge");
    let mut g = game2();
    let k = put(&mut g, 0, "Kargan Warleader");
    let c = put(&mut g, 0, "Chief of the Edge");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, k), (4, 3), "Kargan gets +1/+0 from the Chief");
    assert_eq!(pt(&g, c), (4, 3), "the Chief gets +1/+1 from Kargan");
    assert_eq!(pt(&g, bear), (2, 2), "not a Warrior");
    let theirs = put(&mut g, 1, "Chief of the Edge");
    assert_eq!(
        pt(&g, theirs),
        (3, 2),
        "seat 0's lords don't reach seat 1's Warrior"
    );
}

#[test]
fn sunhome_stalwart_mentors_a_weaker_attacker() {
    supported("Sunhome Stalwart");
    let mut g = game2();
    let s = put(&mut g, 0, "Sunhome Stalwart");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[s, elf, bear], 1, want(vec![at(bear), at(elf)]));
    assert_eq!(g.obj(elf).counters, 1, "only the 1/1 has lesser power");
    assert_eq!(g.obj(bear).counters, 0);
}

// ---- Batch 2 ----

#[test]
fn myojin_of_seeing_winds_draws_one_per_permanent() {
    supported("Myojin of Seeing Winds");
    let mut g = game_with(2, 3);
    let m = hand(&mut g, 0, "Myojin of Seeing Winds");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).kind_counters, 1, "cast from hand");
    assert!(g.keywords(m).has(Keywords::INDESTRUCTIBLE));
    let perms = g.permanents(0).count();
    let n = hand_len(&g, 0);
    activate(&mut g, m, 0, first);
    assert_eq!(hand_len(&g, 0), n + perms);
    assert!(!g.keywords(m).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn myojin_of_seeing_winds_put_onto_the_battlefield_has_no_counter() {
    let mut g = game2();
    let m = put(&mut g, 0, "Myojin of Seeing Winds");
    assert_eq!(g.obj(m).kind_counters, 0);
}

#[test]
fn reckless_scholar_loots_a_non_adjacent_opponent() {
    supported("Reckless Scholar");
    let mut g = multi(4);
    let r = put(&mut g, 0, "Reckless Scholar");
    hand(&mut g, 2, "Plains");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    activate(&mut g, r, 0, want(vec![face(2)]));
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), hands[p], "seat {p}'s hand size");
        let drew = usize::from(p == 2);
        assert_eq!(g.players[p].library.len(), libs[p] - drew, "seat {p} drew");
    }
    assert_eq!(g.players[2].graveyard.len(), 1, "seat 2 discarded");
}

#[test]
fn capture_sphere_taps_and_locks_the_creature() {
    supported("Capture Sphere");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Capture Sphere");
    enchant(&mut g, c, bear);
    assert!(g.obj(bear).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bear).tapped, "doesn't untap");
}

#[test]
fn retreat_to_valakut_pumps_or_stops_a_blocker_on_landfall() {
    supported("Retreat to Valakut");
    for mode in [0u8, 1] {
        let mut g = game2();
        put(&mut g, 0, "Retreat to Valakut");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let land = hand(&mut g, 0, "Mountain");
        act(&mut g, Action::PlayLand(land));
        let mut picked = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if !picked && l.contains(&Action::Mode(mode)) {
                picked = true;
                return Action::Mode(mode);
            }
            want(vec![at(bear)])(g)
        });
        if mode == 0 {
            assert_eq!(pt(&g, bear), (4, 2));
        } else {
            assert_eq!(pt(&g, bear), (2, 2));
            assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
        }
    }
}

#[test]
fn daring_apprentice_counters_a_spell() {
    supported("Daring Apprentice");
    let mut g = game2();
    let d = put(&mut g, 0, "Daring Apprentice");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, d), Zone::Graveyard);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
}

#[test]
fn ley_weaver_untaps_two_lands() {
    supported("Ley Weaver");
    let mut g = game2();
    let w = put(&mut g, 0, "Ley Weaver");
    let a = put(&mut g, 0, "Forest");
    let b = put(&mut g, 0, "Island");
    g.objects[a.0 as usize].tapped = true;
    g.objects[b.0 as usize].tapped = true;
    activate(&mut g, w, 0, want(vec![at(a), at(b)]));
    assert!(!g.obj(a).tapped && !g.obj(b).tapped);
}

#[test]
fn ley_weaver_partner_with_lets_a_non_adjacent_player_search() {
    // Lore Weaver isn't in the CMD pool, so the target player's search finds nothing; the point is who decides.
    let mut g = multi(4);
    let w = hand(&mut g, 0, "Ley Weaver");
    act(&mut g, Action::Cast(w));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "its controller chooses the player"
    );
    for p in 0..4 {
        assert!(g.legal_actions().contains(&face(p)), "seat {p}");
    }
    act(&mut g, face(2));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(2), "the target player searches");
    let offered = g.legal_actions();
    assert!(offered.contains(&Action::No), "may");
    assert!(
        !offered.iter().any(|a| matches!(a, Action::Pick(_))),
        "no Lore Weaver to find"
    );
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Battlefield);
}

#[test]
fn voidmage_prodigy_sacrifices_a_wizard_to_counter() {
    supported("Voidmage Prodigy");
    let mut g = game2();
    let v = put(&mut g, 0, "Voidmage Prodigy");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::ActivateWith(v, 0, v));
    run(&mut g, first);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert_eq!(zone(&g, v), Zone::Graveyard, "the only Wizard, itself");
}

#[test]
fn banewhip_punisher_withers_then_destroys() {
    supported("Banewhip Punisher");
    let mut g = game2();
    let ogre = put(&mut g, 1, "Alpine Grizzly");
    let wall = put(&mut g, 1, "Glacial Wall");
    let b = hand(&mut g, 0, "Banewhip Punisher");
    cast_with(&mut g, b, want(vec![Action::Yes, at(ogre)]));
    assert_eq!(pt(&g, ogre), (3, 1));
    act(&mut g, Action::Activate(b, 0));
    assert!(!object_targets(&g).contains(&wall), "no -1/-1 counter");
    assert!(object_targets(&g).contains(&ogre));
    run(&mut g, want(vec![at(ogre)]));
    assert_eq!(zone(&g, ogre), Zone::Graveyard);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn hit_monkey_cant_be_countered() {
    supported("Hit-Monkey");
    let mut g = game2();
    let h = hand(&mut g, 0, "Hit-Monkey");
    let d = put(&mut g, 0, "Daring Apprentice");
    act(&mut g, Action::Cast(h));
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, h), Zone::Battlefield);
}

#[test]
fn dismissive_denial_counters_and_landcycles() {
    supported("Dismissive Denial");
    let mut g = game2();
    let c = hand(&mut g, 0, "Dismissive Denial");
    let mine = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(mine));
    cast_with(&mut g, c, want(vec![Action::Target(Target::Object(mine))]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    let c2 = hand(&mut g, 0, "Dismissive Denial");
    let island = g.add_card(0, cid("Island"), Zone::Library);
    act(&mut g, Action::Activate(c2, 0));
    run(&mut g, want(vec![Action::Pick(island)]));
    assert_eq!(zone(&g, c2), Zone::Graveyard);
    assert_eq!(zone(&g, island), Zone::Hand);
}

#[test]
fn nurturing_bristleback_makes_a_dinosaur_and_forestcycles() {
    supported("Nurturing Bristleback");
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Nurturing Bristleback");
    cast_with(&mut g, c, first);
    let dinos = tokens(&g, 0, "Dinosaur");
    assert_eq!(dinos.len(), 1);
    assert_eq!(pt(&g, dinos[0]), (3, 3));
    let c2 = hand(&mut g, 0, "Nurturing Bristleback");
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(c2, 0));
    run(&mut g, want(vec![Action::Pick(forest)]));
    assert_eq!(zone(&g, forest), Zone::Hand);
}

#[test]
fn knightly_valor_makes_a_knight_and_pumps() {
    supported("Knightly Valor");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Knightly Valor");
    enchant(&mut g, k, bear);
    assert_eq!(pt(&g, bear), (4, 4));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    let knights = tokens(&g, 0, "Knight");
    assert_eq!(knights.len(), 1);
    assert_eq!(pt(&g, knights[0]), (2, 2));
    assert!(g.keywords(knights[0]).has(Keywords::VIGILANCE));
}

#[test]
fn leos_guidance_counters_and_untaps_three() {
    supported("Leo's Guidance");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let c = put(&mut g, 1, "Alpine Grizzly");
    for x in [a, b, c] {
        g.objects[x.0 as usize].tapped = true;
    }
    let l = hand(&mut g, 0, "Leo's Guidance");
    act(&mut g, Action::Cast(l));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [a, b, c] {
            if l.contains(&at(x)) && !seen.contains(&x) {
                seen.push(x);
                return at(x);
            }
        }
        l[0]
    });
    for x in [a, b, c] {
        assert_eq!(g.obj(x).counters, 1);
        assert!(!g.obj(x).tapped);
    }
}

#[test]
fn orchard_warden_gains_life_for_another_treefolk() {
    supported("Orchard Warden");
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Orchard Warden");
    let before = g.players[0].life;
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, yes_or_first);
    assert_eq!(g.players[0].life, before, "not a Treefolk");
    let tree = hand(&mut g, 0, "Orchard Warden");
    cast_with(&mut g, tree, yes_or_first);
    assert_eq!(g.players[0].life, before + 6, "the other Warden's toughness");
}

// ---- Batch 3 ----

#[test]
fn magmatic_chasm_stops_ground_blockers() {
    supported("Magmatic Chasm");
    for chasm in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 1, "Grizzly Bears");
        if chasm {
            let c = hand(&mut g, 0, "Magmatic Chasm");
            cast_with(&mut g, c, first);
        }
        let a = put(&mut g, 0, "Alpine Grizzly");
        attack_with(&mut g, &[a], 1, first);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
        });
        let can_block = matches!(g.pending, Pending::DeclareBlockers(_))
            && g.legal_actions()
                .iter()
                .any(|x| matches!(x, Action::Block { blocker, .. } if *blocker == bear));
        assert_eq!(can_block, !chasm);
    }
}

#[test]
fn dross_skullbomb_draws_or_regrows() {
    supported("Dross Skullbomb");
    let mut g = game2();
    let a = put(&mut g, 0, "Dross Skullbomb");
    let n = hand_len(&g, 0);
    activate(&mut g, a, 0, first);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    let b = put(&mut g, 0, "Dross Skullbomb");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    activate(&mut g, b, 1, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn aradara_express_crews_with_four_power() {
    supported("Aradara Express");
    let mut g = game2();
    let v = put(&mut g, 0, "Aradara Express");
    put(&mut g, 0, "Alpine Grizzly");
    put(&mut g, 0, "Llanowar Elves");
    assert!(!g.types_of(v).creature);
    let grizzly = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Alpine Grizzly")
        .unwrap();
    act(&mut g, Action::ActivateWith(v, 0, grizzly));
    run(&mut g, first);
    assert!(g.types_of(v).creature);
    assert!(g.keywords(v).has(Keywords::MENACE));
    assert_eq!(pt(&g, v), (8, 6));
}

#[test]
fn volatile_wanderglyph_may_rummage_when_tapped() {
    supported("Volatile Wanderglyph");
    let mut g = game2();
    let w = put(&mut g, 0, "Volatile Wanderglyph");
    hand(&mut g, 0, "Plains");
    let n = hand_len(&g, 0);
    let gy = g.players[0].graveyard.len();
    attack_with(&mut g, &[w], 1, yes_or_first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn oreskos_sun_guide_gains_two_when_it_untaps() {
    supported("Oreskos Sun Guide");
    let mut g = game2();
    let o = put(&mut g, 0, "Oreskos Sun Guide");
    g.objects[o.0 as usize].tapped = true;
    let before = g.players[0].life;
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].life, before + 2);
}

#[test]
fn smash_destroys_an_artifact_and_draws() {
    supported("Smash");
    let mut g = game2();
    let a = put(&mut g, 1, "Dross Skullbomb");
    let c = hand(&mut g, 0, "Smash");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn nest_invader_makes_a_spawn() {
    supported("Nest Invader");
    let mut g = game2();
    let c = hand(&mut g, 0, "Nest Invader");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (0, 1));
}

#[test]
fn inspiring_cleric_gains_four() {
    supported("Inspiring Cleric");
    let mut g = game2();
    let c = hand(&mut g, 0, "Inspiring Cleric");
    let before = g.players[0].life;
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, before + 4);
}

#[test]
fn bile_urchin_drains_a_non_adjacent_opponent() {
    supported("Bile Urchin");
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bile Urchin");
    let before = life(&g);
    activate(&mut g, b, 0, want(vec![face(2)]));
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - i32::from(q == 2), "seat {q}");
    }
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn deadeye_duelist_pings_a_non_adjacent_opponent_only() {
    supported("Deadeye Duelist");
    let mut g = multi(4);
    let d = put(&mut g, 0, "Deadeye Duelist");
    act(&mut g, Action::Activate(d, 0));
    let l = g.legal_actions();
    assert!(!l.contains(&face(0)), "an opponent only");
    let before = life(&g);
    run(&mut g, want(vec![face(2)]));
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - i32::from(q == 2), "seat {q}");
    }
}

#[test]
fn shimmer_of_possibility_takes_one_of_four() {
    supported("Shimmer of Possibility");
    let mut g = game2();
    let c = hand(&mut g, 0, "Shimmer of Possibility");
    let n = hand_len(&g, 0);
    let lib = g.players[0].library.len();
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 1);
    assert_eq!(g.players[0].library.len(), lib - 1);
}

#[test]
fn fireslinger_pings_a_target_and_you() {
    supported("Fireslinger");
    let mut g = multi(4);
    let f = put(&mut g, 0, "Fireslinger");
    let before = life(&g);
    activate(&mut g, f, 0, want(vec![face(2)]));
    let after = life(&g);
    assert_eq!(after[0], before[0] - 1);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!(after[1], before[1]);
}

#[test]
fn brittle_effigy_exiles_itself_and_a_creature() {
    supported("Brittle Effigy");
    let mut g = game2();
    let e = put(&mut g, 0, "Brittle Effigy");
    let bear = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, e, 0, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(zone(&g, e), Zone::Exile);
}

#[test]
fn shamble_back_exiles_a_card_makes_a_zombie_and_gains_two() {
    supported("Shamble Back");
    let mut g = game2();
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shamble Back");
    let before = g.players[0].life;
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(pt(&g, z[0]), (2, 2));
    assert_eq!(g.players[0].life, before + 2);
}

#[test]
fn pilfering_imp_makes_a_non_adjacent_opponent_discard_your_pick() {
    supported("Pilfering Imp");
    let mut g = multi(4);
    let imp = put(&mut g, 0, "Pilfering Imp");
    let bear = hand(&mut g, 2, "Grizzly Bears");
    let land = hand(&mut g, 2, "Plains");
    activate(&mut g, imp, 0, want(vec![face(2), Action::Pick(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, land), Zone::Hand);
    assert_eq!(zone(&g, imp), Zone::Graveyard);
}

#[test]
fn priest_of_the_blood_rite_makes_a_demon_and_bleeds_you() {
    supported("Priest of the Blood Rite");
    let mut g = game2();
    let c = hand(&mut g, 0, "Priest of the Blood Rite");
    cast_with(&mut g, c, first);
    let d = tokens(&g, 0, "Demon");
    assert_eq!(d.len(), 1);
    assert_eq!(pt(&g, d[0]), (5, 5));
    assert!(g.keywords(d[0]).has(Keywords::FLYING));
    let before = g.players[0].life;
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].life, before - 2);
}

#[test]
fn phyrexian_vatmother_poisons_you_each_upkeep() {
    supported("Phyrexian Vatmother");
    let mut g = game2();
    put(&mut g, 0, "Phyrexian Vatmother");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].poison, 1);
}

#[test]
fn bad_deal_draws_two_strips_each_opponent_and_drains_everyone() {
    supported("Bad Deal");
    let mut g = game_with(4, 2);
    let c = hand(&mut g, 0, "Bad Deal");
    let hands: Vec<usize> = (0..4).map(|q| hand_len(&g, q)).collect();
    let n = hand_len(&g, 0);
    let before = life(&g);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - 2, "seat {q}");
    }
    for q in 1..4 {
        assert_eq!(hand_len(&g, q), hands[q] - 2, "seat {q} discards two");
    }
}

#[test]
fn woodland_liege_draws_for_a_beast() {
    supported("Woodland Liege");
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Woodland Liege");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    cast_with(&mut g, bear, first);
    assert_eq!(hand_len(&g, 0), n - 1, "a Bear isn't a Beast");
    let krushok = hand(&mut g, 0, "Battlefront Krushok");
    let n = hand_len(&g, 0);
    cast_with(&mut g, krushok, first);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn goblin_arsonist_may_ping_when_it_dies() {
    supported("Goblin Arsonist");
    let mut g = multi(4);
    let a = put(&mut g, 0, "Goblin Arsonist");
    let before = life(&g);
    murder(&mut g, a, want(vec![Action::Yes, face(2)]));
    assert_eq!(life(&g)[2], before[2] - 1);
}

#[test]
fn threads_of_disloyalty_steals_a_small_creature() {
    supported("Threads of Disloyalty");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ogre = put(&mut g, 1, "Alpine Grizzly");
    let t = hand(&mut g, 0, "Threads of Disloyalty");
    act(&mut g, Action::Cast(t));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear));
    assert!(!offered.contains(&ogre), "mana value 3");
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).controller, 0);
}

#[test]
fn sage_of_lat_nam_sacrifices_an_artifact_to_draw() {
    supported("Sage of Lat-Nam");
    let mut g = game2();
    let s = put(&mut g, 0, "Sage of Lat-Nam");
    let a = put(&mut g, 0, "Dross Skullbomb");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(s, 0, a));
    run(&mut g, first);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn ecologists_terrarium_finds_a_land_then_grows_a_creature() {
    supported("Ecologist's Terrarium");
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let t = hand(&mut g, 0, "Ecologist's Terrarium");
    cast_with(&mut g, t, want(vec![Action::Yes, Action::Pick(forest)]));
    assert_eq!(zone(&g, forest), Zone::Hand);
    let bear = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, t, 0, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    assert_eq!(zone(&g, t), Zone::Graveyard);
}

#[test]
fn high_stride_pumps_grants_reach_and_untaps() {
    supported("High Stride");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "High Stride");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 5));
    assert!(g.keywords(bear).has(Keywords::REACH));
    assert!(!g.obj(bear).tapped);
}

#[test]
fn far_away_bounces_and_edicts_when_fused() {
    supported("Far // Away");
    let mut g = multi(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ogre = put(&mut g, 2, "Alpine Grizzly");
    let c = hand(&mut g, 0, "Far // Away");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, ogre), Zone::Battlefield);
    let _ = ogre;
}

#[test]
fn far_away_away_alone_edicts_a_non_adjacent_player() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Far // Away");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, want(vec![face(2)]));
    for (k, &b) in bears.iter().enumerate() {
        let q = k + 1;
        let want = if q == 2 {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(zone(&g, b), want, "seat {q}");
    }
}

#[test]
fn far_away_fused_bounces_and_edicts_a_non_adjacent_player() {
    let mut g = multi(4);
    let bounced = put(&mut g, 1, "Grizzly Bears");
    let bears: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Alpine Grizzly")).collect();
    let c = hand(&mut g, 0, "Far // Away");
    assert!(g.legal_actions().contains(&Action::CastKicked(c)), "fused");
    act(&mut g, Action::CastKicked(c));
    act(&mut g, at(bounced));
    act(&mut g, face(2));
    settle(&mut g);
    assert_eq!(zone(&g, bounced), Zone::Hand, "Far");
    for (k, &b) in bears.iter().enumerate() {
        let q = k + 1;
        let want = if q == 2 {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(zone(&g, b), want, "Away, seat {q}");
    }
}

#[test]
fn galestrike_bounces_only_a_tapped_creature() {
    supported("Galestrike");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ogre = put(&mut g, 1, "Alpine Grizzly");
    g.objects[ogre.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Galestrike");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(!offered.contains(&bear));
    run(&mut g, want(vec![at(ogre)]));
    assert_eq!(zone(&g, ogre), Zone::Hand);
}

#[test]
fn index_reorders_the_top_five() {
    supported("Index");
    let mut g = game2();
    let c = hand(&mut g, 0, "Index");
    let lib = g.players[0].library.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), lib);
}

// ---- Batch 4 ----

/// Foretells `c` (turn 3), then checks it can be cast from exile on seat 0's next turn.
fn foretell_then_castable(g: &mut Game, c: ObjId) {
    act(g, Action::Activate(c, 0));
    settle(g);
    assert_eq!(zone(g, c), Zone::Exile, "foretold");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == c)),
        "not the turn it was foretold"
    );
    turn_of(g, 5, 0);
    assert!(
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == c)),
        "castable for its foretell cost"
    );
}

#[test]
fn kayas_onslaught_pumps_double_strike_and_foretells() {
    supported("Kaya's Onslaught");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kaya's Onslaught");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    let c2 = hand(&mut g, 0, "Kaya's Onslaught");
    foretell_then_castable(&mut g, c2);
}

#[test]
fn vengeful_reaper_foretells() {
    supported("Vengeful Reaper");
    let mut g = game2();
    let c = hand(&mut g, 0, "Vengeful Reaper");
    foretell_then_castable(&mut g, c);
}

#[test]
fn goblin_champion_and_ardent_plea_are_exalted() {
    supported("Goblin Champion");
    supported("Ardent Plea");
    let mut g = game2();
    put(&mut g, 0, "Goblin Champion");
    put(&mut g, 0, "Ardent Plea");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bear], 1, first);
    assert_eq!(pt(&g, bear), (4, 4), "two exalted instances");
}

#[test]
fn ardent_plea_cascades() {
    let mut g = game_with(2, 3);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let lib = &mut g.players[0].library;
    lib.retain(|&x| x != bears);
    lib.push(bears); // on top
    let c = hand(&mut g, 0, "Ardent Plea");
    act(&mut g, Action::Cast(c));
    let mut cast = false;
    for _ in 0..50 {
        if g.legal_actions().contains(&Action::Cast(bears)) {
            act(&mut g, Action::Cast(bears));
            cast = true;
            break;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert!(cast, "cascade offers the Bears");
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "cast free by cascade");
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn deputy_of_acquittals_may_return_another_creature() {
    supported("Deputy of Acquittals");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Deputy of Acquittals");
    act(&mut g, Action::Cast(d));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&d), "another creature");
        want(vec![Action::Yes, at(bear)])(g)
    });
    assert_eq!(zone(&g, bear), Zone::Hand);
}

#[test]
fn skyswimmer_koi_loots_when_an_artifact_enters() {
    supported("Skyswimmer Koi");
    let mut g = game2();
    put(&mut g, 0, "Skyswimmer Koi");
    let a = hand(&mut g, 0, "Dross Skullbomb");
    let gy = g.players[0].graveyard.len();
    let n = hand_len(&g, 0);
    cast_with(&mut g, a, yes_or_first);
    assert_eq!(hand_len(&g, 0), n - 1);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn atarka_pummeler_needs_total_power_eight() {
    supported("Atarka Pummeler");
    let mut g = game_with(2, 2);
    let p = put(&mut g, 0, "Atarka Pummeler");
    assert!(!g.legal_actions().contains(&Action::Activate(p, 0)), "power 4");
    let bear = put(&mut g, 0, "Alpine Grizzly");
    assert!(g.legal_actions().contains(&Action::Activate(p, 0)));
    activate(&mut g, p, 0, first);
    assert!(g.keywords(bear).has(Keywords::MENACE));
    assert!(g.keywords(p).has(Keywords::MENACE));
}

#[test]
fn horses_of_the_bruinen_bounces_two_scries_and_tempts() {
    supported("Horses of the Bruinen");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Alpine Grizzly");
    let c = hand(&mut g, 0, "Horses of the Bruinen");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [a, b] {
            if l.contains(&at(x)) && !seen.contains(&x) {
                seen.push(x);
                return at(x);
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, a), Zone::Hand);
    assert_eq!(zone(&g, b), Zone::Hand);
    assert_eq!(g.ring_tempted[0], 1);
}

#[test]
fn druid_of_the_anima_taps_for_red_green_or_white() {
    supported("Druid of the Anima");
    let mut g = game2();
    let d = put(&mut g, 0, "Druid of the Anima");
    let m = g.def_of(d).mana.expect("a mana ability");
    assert_eq!(m.colors, [true, false, false, true, true], "W, R and G");
    assert!(!m.colorless);
}

#[test]
fn triumphant_chomp_deals_two_or_the_biggest_dinosaur() {
    supported("Triumphant Chomp");
    for (dino, n) in [(false, 2), (true, 5)] {
        let mut g = game2();
        if dino {
            put(&mut g, 0, "Trapjaw Tyrant");
        }
        let wall = put(&mut g, 1, "Glacial Wall");
        let c = hand(&mut g, 0, "Triumphant Chomp");
        cast_with(&mut g, c, want(vec![at(wall)]));
        assert_eq!(g.obj(wall).damage, n);
    }
}

#[test]
fn basris_acolyte_counters_two_other_creatures() {
    supported("Basri's Acolyte");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Alpine Grizzly");
    let c = hand(&mut g, 0, "Basri's Acolyte");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(
            !l.contains(&at(c)) && !l.contains(&at(theirs)),
            "other creatures you control"
        );
        for x in [a, b] {
            if l.contains(&at(x)) && !seen.contains(&x) {
                seen.push(x);
                return at(x);
            }
        }
        l[0]
    });
    assert_eq!(g.obj(a).counters, 1);
    assert_eq!(g.obj(b).counters, 1);
}

#[test]
fn sanctuary_smasher_cycles_into_a_first_strike_counter() {
    supported("Sanctuary Smasher");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sanctuary Smasher");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(hand_len(&g, 0), n, "discarded it, drew one");
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    turn_of(&mut g, 4, 1);
    assert!(
        g.keywords(bear).has(Keywords::FIRST_STRIKE),
        "a counter, for good"
    );
}

#[test]
fn riftburst_hellion_is_disguised() {
    supported("Riftburst Hellion");
    let mut g = game2();
    let m = hand(&mut g, 0, "Riftburst Hellion");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert!(g.obj(m).face_down);
    assert_eq!(g.power(m), 2);
}

#[test]
fn complicate_taxes_three_and_its_cycle_taxes_one() {
    supported("Complicate");
    let mut g = game2();
    let opt = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Complicate");
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::Cast(c));
    run(
        &mut g,
        want(vec![Action::Target(Target::Object(opt)), Action::No]),
    );
    assert_eq!(zone(&g, opt), Zone::Graveyard, "countered: {{3}} not paid");
    let opt2 = hand(&mut g, 0, "Opt");
    let c2 = hand(&mut g, 0, "Complicate");
    act(&mut g, Action::Cast(opt2));
    act(&mut g, Action::Activate(c2, 0));
    run(
        &mut g,
        want(vec![
            Action::Yes,
            Action::Target(Target::Object(opt2)),
            Action::No,
        ]),
    );
    assert_eq!(zone(&g, c2), Zone::Graveyard, "cycled");
    assert_eq!(zone(&g, opt2), Zone::Graveyard, "countered: {{1}} not paid");
}

#[test]
fn zhentarim_bandit_may_pay_one_life_for_a_treasure() {
    supported("Zhentarim Bandit");
    let mut g = game2();
    let z = put(&mut g, 0, "Zhentarim Bandit");
    let before = g.players[0].life;
    attack_with(&mut g, &[z], 1, yes_or_first);
    assert_eq!(g.players[0].life, before - 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn sentinel_of_the_eternal_watch_taps_the_active_opponents_creature() {
    supported("Sentinel of the Eternal Watch");
    let mut g = multi(4);
    put(&mut g, 0, "Sentinel of the Eternal Watch");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 2, "Grizzly Bears");
    let b3 = put(&mut g, 3, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    assert!(!g.obj(b2).tapped && !g.obj(b3).tapped);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert!(g.obj(b2).tapped, "seat 2's creature, on seat 2's turn");
    assert!(!g.obj(b3).tapped && !g.obj(mine).tapped);
    let _ = b1;
}

#[test]
fn haru_onna_draws_and_returns_on_a_spirit_spell() {
    supported("Haru-Onna");
    let mut g = game_with(2, 3);
    let h = hand(&mut g, 0, "Haru-Onna");
    let n = hand_len(&g, 0);
    cast_with(&mut g, h, first);
    assert_eq!(hand_len(&g, 0), n);
    let urchin = hand(&mut g, 0, "Bile Urchin");
    cast_with(&mut g, urchin, yes_or_first);
    assert_eq!(zone(&g, h), Zone::Hand, "Bile Urchin is a Spirit");
}

#[test]
fn haru_onna_returns_on_a_changeling_spell_but_not_another_spell() {
    let mut g = game_with(2, 3);
    let h = put(&mut g, 0, "Haru-Onna");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    assert!(g.triggered.is_empty(), "a Bear isn't a Spirit or Arcane spell");
    settle(&mut g);
    assert_eq!(zone(&g, h), Zone::Battlefield);
    let victim = put(&mut g, 1, "Grizzly Bears");
    let swap = hand(&mut g, 0, "Crib Swap");
    act(&mut g, Action::Cast(swap));
    act(&mut g, at(victim));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, h), Zone::Hand, "Crib Swap is a Spirit (changeling)");
    assert_eq!(zone(&g, victim), Zone::Exile);
}

#[test]
fn haru_onna_may_stay_on_a_spirit_spell() {
    let mut g = game_with(2, 3);
    let h = put(&mut g, 0, "Haru-Onna");
    let urchin = hand(&mut g, 0, "Bile Urchin");
    cast_with(&mut g, urchin, no_or_first);
    assert_eq!(zone(&g, h), Zone::Battlefield, "declined");
}

#[test]
fn vanguard_of_brimaz_makes_a_cat_when_targeted_by_your_spell() {
    supported("Vanguard of Brimaz");
    let mut g = game2();
    let v = put(&mut g, 0, "Vanguard of Brimaz");
    let c = hand(&mut g, 0, "High Stride");
    cast_with(&mut g, c, want(vec![at(v)]));
    let cats = tokens(&g, 0, "Cat Soldier");
    assert_eq!(cats.len(), 1);
    assert_eq!(pt(&g, cats[0]), (1, 1));
    assert!(g.keywords(cats[0]).has(Keywords::VIGILANCE));
}

#[test]
fn trapjaw_tyrant_exiles_until_it_leaves() {
    supported("Trapjaw Tyrant");
    let mut g = game2();
    let t = put(&mut g, 0, "Trapjaw Tyrant");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let f = put(&mut g, 0, "Fireslinger");
    activate(&mut g, f, 0, want(vec![at(t), at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    murder(&mut g, t, first);
    assert_eq!(zone(&g, bear), Zone::Battlefield, "back when the Tyrant leaves");
}

#[test]
fn lone_rider_transforms_after_three_life() {
    supported("Lone Rider // It That Rides as One");
    let mut g = game2();
    let l = put(&mut g, 0, "Lone Rider // It That Rides as One");
    let c = hand(&mut g, 0, "Inspiring Cleric");
    cast_with(&mut g, c, first);
    advance(&mut g, |g| g.turn > 3 || g.step == Step::Cleanup);
    assert!(g.obj(l).transformed);
    assert_eq!(pt(&g, l), (4, 4));
}

#[test]
fn invasion_of_moag_counters_your_creatures() {
    supported("Invasion of Moag // Bloomwielder Dryads");
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Invasion of Moag // Bloomwielder Dryads");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(a).counters, 1);
    assert_eq!(g.obj(theirs).counters, 0);
    assert_eq!(g.def_of(c).defense, Some(5));
}

#[test]
fn bloomwielder_dryads_has_ward_and_grows_a_creature_at_your_end_step() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Invasion of Moag // Bloomwielder Dryads");
    g.objects[c.0 as usize].transformed = true;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let back = g.def_of(c);
    assert_eq!(back.name, "Bloomwielder Dryads", "the transformed face");
    assert_eq!(back.ward.as_ref().map(|w| w.mana_value()), Some(2), "ward {{2}}");
    assert_eq!(pt(&g, c), (3, 3));
    advance(&mut g, |g| g.step == Step::End);
    // The end-step trigger: only your creatures are offered.
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "no end-step trigger");
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && offered.contains(&c));
    assert!(!offered.contains(&theirs));
    act(&mut g, at(bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).counters, 1);
    assert_eq!(g.obj(theirs).counters, 0);
    // Not at an opponent's end step.
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.turn > 4 || (g.step == Step::End && g.items.is_empty() && g.triggered.is_empty())
    });
    assert_eq!(g.obj(bear).counters, 1);
}

// ---- Batch 5 ----

#[test]
fn thallid_grows_spores_and_makes_a_saproling() {
    supported("Thallid");
    let mut g = game2();
    let t = put(&mut g, 0, "Thallid");
    turn_of(&mut g, 5, 0);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(t).kind_counters, 2);
    assert!(!g.legal_actions().contains(&Action::Activate(t, 0)), "two spores");
    turn_of(&mut g, 9, 0);
    assert_eq!(g.obj(t).kind_counters, 3);
    activate(&mut g, t, 0, first);
    assert_eq!(g.obj(t).kind_counters, 0);
    let s = tokens(&g, 0, "Saproling");
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (1, 1));
}

#[test]
fn cerulean_drake_counters_a_spell_aimed_at_you() {
    supported("Cerulean Drake");
    let mut g = game2();
    let d = put(&mut g, 0, "Cerulean Drake");
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Activate(d, 0)));
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(zone(&g, d), Zone::Graveyard);
}

#[test]
fn cerulean_drake_ignores_a_spell_aimed_at_another_seat() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Cerulean Drake");
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, face(3));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(d, 0)),
        "it targets seat 3"
    );
    settle(&mut g);
    assert_eq!(g.players[3].life, 37);
    let bolt2 = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt2));
    act(&mut g, face(0));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        g.legal_actions().contains(&Action::Activate(d, 0)),
        "it targets seat 0"
    );
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, bolt2), Zone::Graveyard);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn cerulean_drake_has_protection_from_red() {
    let mut g = game2();
    let d = put(&mut g, 0, "Cerulean Drake");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&d));
}

#[test]
fn vulturous_aven_exploits_to_draw_two() {
    supported("Vulturous Aven");
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vulturous Aven");
    let n = hand_len(&g, 0);
    let before = g.players[0].life;
    cast_with(
        &mut g,
        v,
        want(vec![
            Action::Yes,
            Action::Pick(bear),
            Action::Target(Target::Object(bear)),
        ]),
    );
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    assert_eq!(g.players[0].life, before - 2);
}

#[test]
fn crop_sigil_mills_and_regrows_with_delirium() {
    supported("Crop Sigil");
    let mut g = game2();
    let c = put(&mut g, 0, "Crop Sigil");
    let lib = g.players[0].library.len();
    turn_of(&mut g, 5, 0);
    assert!(g.players[0].library.len() < lib, "the may mill (and the draw)");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let forest = graveyard(&mut g, 0, "Forest");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no delirium yet"
    );
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Dross Skullbomb");
    activate(&mut g, c, 0, want(vec![at(bear), at(forest)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, forest), Zone::Hand);
}

#[test]
fn stolen_vitality_tramples_on_your_turn_and_first_strikes_otherwise() {
    supported("Stolen Vitality");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stolen Vitality");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (5, 3));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bear).has(Keywords::FIRST_STRIKE));
    turn_of(&mut g, 4, 1);
    let c2 = hand(&mut g, 0, "Stolen Vitality");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(c2));
    run(&mut g, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(bear).has(Keywords::TRAMPLE));
}

#[test]
fn befriending_the_moths_pumps_twice_then_becomes_the_moth() {
    supported("Befriending the Moths // Imperial Moth");
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Befriending the Moths // Imperial Moth");
    cast_with(&mut g, m, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    turn_of(&mut g, 5, 0);
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, m), Zone::Battlefield);
    assert!(g.obj(m).transformed);
    assert!(g.types_of(m).creature);
    assert_eq!(pt(&g, m), (2, 4));
    assert!(g.keywords(m).has(Keywords::FLYING));
}

// ---- Batch 6 ----

#[test]
fn sickening_dreams_deals_x_for_x_discards_to_everything() {
    supported("Sickening Dreams");
    let mut g = multi(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let wall = put(&mut g, 2, "Glacial Wall");
    let c = hand(&mut g, 0, "Sickening Dreams");
    hand(&mut g, 0, "Plains");
    hand(&mut g, 0, "Plains");
    let before = life(&g);
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, first);
    let after = life(&g);
    for q in 0..4 {
        assert_eq!(after[q], before[q] - 2, "seat {q}");
    }
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.obj(wall).damage, 2);
}

#[test]
fn grave_strength_counts_creature_cards_after_milling() {
    supported("Grave Strength");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Alpine Grizzly");
    for _ in 0..3 {
        g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    }
    let c = hand(&mut g, 0, "Grave Strength");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(g.obj(bear).counters, 4, "one in the graveyard plus three milled");
}

#[test]
fn renegade_rallier_returns_a_cheap_permanent_with_revolt() {
    supported("Renegade Rallier");
    for revolt in [false, true] {
        let mut g = game_with(2, 2);
        // In hand first: lane W3cF tracks what leaves once a card with its pieces is in the game.
        let r = hand(&mut g, 0, "Renegade Rallier");
        let skull = graveyard(&mut g, 0, "Dross Skullbomb");
        if revolt {
            let a = put(&mut g, 0, "Dross Skullbomb");
            activate(&mut g, a, 0, first);
            assert_eq!(zone(&g, a), Zone::Graveyard);
        }
        cast_with(&mut g, r, want(vec![at(skull)]));
        assert_eq!(zone(&g, skull) == Zone::Battlefield, revolt);
    }
}

#[test]
fn rokus_mastery_scries_only_for_x_four_or_more() {
    supported("Roku's Mastery");
    for x in [3u8, 4] {
        let mut g = game_with(2, 2);
        let wall = put(&mut g, 1, "Glacial Wall");
        let c = hand(&mut g, 0, "Roku's Mastery");
        act(&mut g, Action::CastX(c, x));
        let mut scried = false;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::Scry { .. })) {
                scried = true;
            }
            want(vec![at(wall)])(g)
        });
        assert_eq!(g.obj(wall).damage, i32::from(x));
        assert_eq!(scried, x >= 4);
    }
}

#[test]
fn squash_costs_less_with_a_giant() {
    supported("Squash");
    let mut g = game_with(2, 1);
    let wall = put(&mut g, 1, "Glacial Wall");
    let c = hand(&mut g, 0, "Squash");
    for l in g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.def_of(x).name != "Mountain")
        .skip(1)
        .collect::<Vec<_>>()
    {
        g.objects[l.0 as usize].tapped = true;
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "two lands, no Giant"
    );
    put(&mut g, 0, "Sentinel of the Eternal Watch");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{1}}{{R}} with a Giant"
    );
    cast_with(&mut g, c, want(vec![at(wall)]));
    assert_eq!(g.obj(wall).damage, 6);
}

#[test]
fn picnic_ruiner_double_strikes_beside_a_big_creature() {
    supported("Picnic Ruiner // Stolen Goodies");
    for big in [false, true] {
        let mut g = game2();
        let r = put(&mut g, 0, "Picnic Ruiner // Stolen Goodies");
        if big {
            put(&mut g, 0, "Alpine Grizzly");
        }
        attack_with(&mut g, &[r], 1, first);
        assert_eq!(g.keywords(r).has(Keywords::DOUBLE_STRIKE), big);
    }
}

#[test]
fn stolen_goodies_distributes_three_counters() {
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Picnic Ruiner // Stolen Goodies");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&at(a)) {
            return at(a);
        }
        l[0]
    });
    assert_eq!(g.obj(a).counters, 3);
    assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");
}

#[test]
fn every_lane_w5_af_card_is_supported() {
    for name in bolt_cards::scripts::W5_AF_SCRIPTED {
        supported(name);
    }
    // Already supported (keyword lines only):
    supported("Breakneck Berserker");
    // Parked, one line per card:
    // Havoc Jester: [needs:other] look-back "whenever you sacrifice" for the source's own sacrifice.
    // Familiar Ground: [needs:other] "each creature you control can't be blocked by more than one creature" (only a creature's own `lph_max_one_blocker` exists).
    // Sunder the Gateway: [needs:choice] "transform an Incubator token you control" (only TransformYourIncubators, which transforms every one).
    // Gideon, the Oathsworn: [needs:other] "whenever you attack with two or more non-Gideon creatures" counters on those creatures; +2 becomes a 5/5 creature with all damage to him prevented.
    // Debt of Loyalty: [needs:branch] gain control "if it regenerates this way".
    // Hypothesizzle: [needs:other] "you may discard a nonland card" (the reflexive discard lets a land be discarded).
    // Simulacrum: [needs:count] the damage dealt to you this turn.
    // Gideon of the Trials: [needs:other] "until your next turn, prevent all damage target permanent would deal"; becoming a creature with damage prevented; the can't-lose emblem.
    // Boros Strike-Captain: [needs:keyword-trigger][needs:zone-cast] battalion; play the exiled card during any turn you attacked with three or more creatures.
    // Shaman en-Kor: [needs:other] damage redirection ("the next 1 damage ... is dealt to target creature you control instead").
    // Sage of the Falls: [needs:other] "this creature or another non-Human creature you control enters" trigger.
    // Endless Whispers: [needs:other] each creature's granted dies trigger; target opponent puts it onto the battlefield at the next end step.
    // Water Whip: [needs:cost] waterbend {5} as an additional cost.
    // Battlefront Krushok: [needs:other] granting "can't be blocked by more than one creature" to your creatures with +1/+1 counters.
    // Death's Oasis: [needs:other] return a creature card with lesser mana value than the creature that died.
    // Golem's Heart: [needs:other] "whenever a player casts an artifact spell" (only your own artifact-cast trigger).
    // Commander Eesha: [needs:other] protection from creatures on itself (only an Aura's attached_type_protection exists).
    // Harnessed Snubhorn: [needs:other] an "artifact or enchantment card" graveyard target (only the non-Aura variant exists).
    // Darkheart Sliver: [needs:other] "All Slivers have ..." (Sliver scopes miss changelings; parked per review).
    // Alora, Merry Thief: [needs:other] a delayed "return that creature to its owner's hand at the beginning of the next end step" for the targeted attacker.
    // Frontier Seeker: [needs:other] a look-at pick of "a Mount creature card or a Plains card".
    // Alex Wilder, Runaway: [needs:other] the enter trigger's "if you cast it from anywhere other than your hand".
    // Godsend: [needs:other] exiling a creature blocking or blocked by the equipped creature; opponents can't cast spells with an exiled card's name.
    // Koth of the Hammer: [needs:other] the -2's {R} per Mountain from a loyalty ability; the -5 emblem granting Mountains a ping.
    // Chronic Flooding: [needs:other] "whenever enchanted land becomes tapped".
    // God-Eternal Kefnet: [needs:other] revealing the first card drawn each turn to copy and cast it; the third-from-top tuck.
    // Peerless Samurai: [needs:keyword-trigger] "a Samurai or Warrior you control attacks alone"; [needs:cost] the next spell this turn costs {1} less.
    // Bargaining Table: [needs:multiplayer][needs:cost] X equal to the cards in the hand of an opponent of your choice.
    // Llanowar Greenwidow: [needs:zone-cast][needs:cost] the domain-discounted return from the graveyard with the leave-the-battlefield exile.
    // Reaper of Sheoldred: [needs:other] "whenever a source deals damage to this creature, that source's controller gets a poison counter".
    // Seasons Past: [needs:other] returning any number of cards with different mana values; putting itself on the bottom of the library.
    // Sparring Regimen: [needs:other] learn (a Lesson from outside the game).
    // Mortarpod: [needs:other] an Equipment granting an activated ability ("Sacrifice this creature: This creature deals 1 damage to any target").
    // Fanatic of the Harrowing: [needs:branch] "if you discarded a card this way, draw a card" after each player discards.
    // Bob, Reluctant HYDRA Agent: [needs:keyword-trigger] "attacks alone"; [needs:branch] "if you do".
    // Homicide Investigator: [needs:keyword-trigger] "one or more nontoken creatures you control die", once each turn.
    // Consuming Blob: [needs:token=green Ooze creature token with "This token's power is equal to the number of card types among cards in your graveyard and its toughness is equal to that number plus 1."]
    // Ellyn Harbreeze, Busybody: [needs:count] the number of tokens you created this turn.
    // Seasinger: [needs:other] "when you control no Islands" sacrifice; "you may choose not to untap"; control while it stays tapped.
    // Volcano Hellion: [needs:other] echo equal to your life total; damage of your choice to you and the target.
    // Lantern of Revealing: [needs:other] look at the top card, a land onto the battlefield tapped, else may put it on the bottom.
    // Oath of Chandra: [needs:other] "if a planeswalker entered the battlefield under your control this turn".
    // Celebr-8000: [needs:random] two d6 rolls choosing abilities, doubles adding double strike.
    // Mwonvuli Beast Tracker: [needs:other] search for a creature card with deathtouch, hexproof, reach, or trample and put it on top.
    // Containment Breach: [needs:branch] the Pest only "if its mana value is 2 or less" (t.pest is the token).
    // Kashi-Tribe Elite: [needs:other] "legendary Snakes you control have shroud"; freezing a creature it deals combat damage to.
    // Haze Frog: [needs:other] prevent the combat damage other creatures would deal this turn.
    // Phantom Interference: [needs:token=2/2 white Spirit creature token with flying] (Spree as Return the Favor's otherwise).
    // Avalanche Caller: [needs:other] a snow land you control becomes a 4/4 Elemental creature with hexproof and haste.
    // Mogg Flunkies: [needs:other] "can't attack or block alone".
    // Dragon Breath: [needs:zone-cast] returning from the graveyard attached to a creature with mana value 6 or greater; [needs:other] the {R} pump of the enchanted creature.
    // Turn to Slag: [needs:other] "destroy all Equipment attached to that creature".
    // Bounty Hunter: [needs:counters] bounty counters.
    // Mythos of Illuna: [needs:copy][needs:branch] token copy of a permanent; "if {R}{G} was spent" fight version.
    // Earth Surge: [needs:other] "each land gets +2/+2 as long as it's a creature".
    // Eligeth, Crossroads Augur: [needs:other] replacing a scry with that many draws.
    // Urza, Powerstone Prodigy: [needs:keyword-trigger] "whenever you discard one or more artifact cards", once each turn.
    // Flurry of Wings: [needs:count][needs:token=1/1 white Bird Soldier creature token with flying] X = the number of attacking creatures.
    // Arcbound Overseer: [needs:other] "each creature you control with modular"; modular needs lane W3cH's hooks.
    // Paragon of Fierce Defiance: [needs:other] "other red creatures you control" (the colour scope includes itself).
    // Wolf-Skull Shaman: [needs:other] kinship (shares a creature type with the top card).
    // Curious Homunculus // Voracious Reader: [needs:other] {C} spendable only on instants and sorceries; the back's instant/sorcery discount.
    // Give // Take: [needs:counters] remove all +1/+1 counters and draw that many.
    // Tolarian Entrancer: [needs:other] gain control of a creature blocking it at end of combat.
    // Circuits Act: [needs:random] three d6, a token for each different result.
    // Lazav, Familiar Stranger: [needs:keyword-trigger] committing a crime; [needs:copy] becoming a copy until end of turn.
    // Increasing Confusion: [needs:branch] doubled when cast from a graveyard.
    // The Princess Takes Flight: [needs:other] chapter III returning the card chapter I exiled.
    // Bond of Revival: [needs:other] haste "until your next turn" on the returned creature.
    // Dreadhorde Twins: [needs:choice] amass (the Army is picked by the engine).
    // Visions of Dread: [needs:other] the opponent picks a creature card from their graveyard to put under your control; flashback reduced by a commander's mana value.
    // Defossilize: [needs:other] explore twice (explore's graveyard choice is broken in core, review pass 3).
    // Interpret the Signs: [needs:count] draw cards equal to the revealed top card's mana value.
    // Wheel of Torture: [needs:count] 3 minus the cards in that player's hand (N::Sum clamps each term).
    // Brain Maggot: [needs:other] the hand exile must be mandatory (ExileFromHandUntilSourceLeaves offers No).
    // Confound: [needs:other] "counter target spell that targets a creature".
    // Worst Fears: [needs:other] controlling another player's turn.
    // Ancestral Katana: [needs:keyword-trigger] "a Samurai or Warrior you control attacks alone".
    // Revive the Fallen: [needs:random] clash.
    // Magus of the Unseen: [needs:other] untap and steal an artifact until end of turn, tapping it when control is lost.
    // Waking the Trolls: [needs:count][needs:token=4/4 green Troll Warrior creature token with trample] the land-count difference.
    // Arlinn, Voice of the Pack: [needs:other] Wolves and Werewolves you control enter with an additional +1/+1 counter.
    // Lightning Phoenix: [needs:zone-cast] the end-step return from the graveyard "if an opponent was dealt 3 or more damage this turn".
    // Apocalypse Hydra: [needs:count] an additional X +1/+1 counters if X is 5 or more.
    // Sanguine Spy: [needs:count] "five or more mana values among cards in your graveyard" as an end-step condition.
    // Inga Rune-Eyes: [needs:count] "if three or more creatures died this turn" on its dies trigger.
    // Cranial Archive: [needs:other] target player shuffles their graveyard into their library.
    // Cresting Mosasaurus: [needs:cost] emerge.
    // Gravity Well: [needs:keyword-trigger] "whenever a creature with flying attacks" (any player's creature).
    // Forked-Branch Garami: [needs:other] soulshift.
    // Stoneshaker Shaman: [needs:other] each player's end step, that player sacrifices an untapped land of their choice.
}
