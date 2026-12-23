//! Cards push 4, engine lane phases. Scripts in src/scripts/w4_c_phases.rs, the rules in bolt-core
//! game/w4c_phases.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn tgt(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Attacks player `q` with `who` in the next combat of this turn; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The phases from here to the end of this turn, shown by their steps with a stop; nobody attacks.
fn phases(g: &mut Game) -> Vec<Step> {
    let turn = g.turn;
    let mut v = vec![g.step];
    let mut guard = 0;
    while g.turn == turn {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        let before = g.step;
        act(g, a);
        if g.turn == turn && g.step != before {
            v.push(g.step);
        }
    }
    v.retain(|s| {
        matches!(
            s,
            Step::Upkeep | Step::Draw | Step::Main1 | Step::BeginCombat | Step::Main2 | Step::End
        )
    });
    v
}

fn on_field(g: &Game, x: ObjId) -> bool {
    g.battlefield.contains(&x)
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.obj(x).tapped
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn equip(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Passes until a target is asked for.
fn to_target(g: &mut Game) {
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
}

/// Answers `Yes`, else picks `x`, else the first legal action.
fn yes_and_pick(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let want = [Action::Yes, Action::Pick(x)];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Seat 0 destroys `x`, an artifact or enchantment.
fn disenchant(g: &mut Game, x: ObjId) {
    let answer = hand(g, 0, "Disenchant");
    cast_with(g, answer, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn every_lane_w4_c_phases_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_PHASES_SCRIPTED {
        supported(name);
    }
    // The engine part of these is in bolt-core game/w4c_phases.rs, tested in its tests/w4c_phases.rs.
    // Elemental Mastery: [needs:token=1/1 red Elemental, haste] the token only.
    // Manaform Hellkite: [needs:token=X/X red Dragon Illusion, flying, haste] the token only.
}

// ---- Phasing ----

#[test]
fn vanishing_phases_its_creature_out_until_that_players_untap_step() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let gear = put(&mut g, 1, "Bonesplitter");
    let zcc = g.obj(bear).zcc;
    equip(&mut g, gear, bear);
    g.objects[bear.0 as usize].counters = 2;
    let aura = hand(&mut g, 0, "Vanishing");
    cast_with(&mut g, aura, pick(vec![Target::Object(bear)]));
    act(&mut g, Action::Activate(aura, 0));
    settle(&mut g);
    // CR 702.26g: the Aura and the Equipment phase out with it.
    for x in [bear, gear, aura] {
        assert!(!on_field(&g, x) && g.phased_out_now(x));
    }
    turn_of(&mut g, 4, 1);
    for x in [bear, gear, aura] {
        assert!(on_field(&g, x));
    }
    assert_eq!((g.obj(bear).counters, g.obj(bear).zcc), (2, zcc), "it never left");
    assert_eq!(g.obj(aura).attached_to, Some((bear, zcc)));
    assert_eq!(g.obj(gear).attached_to, Some((bear, zcc)));
}

#[test]
fn vanishing_still_means_its_creature_after_it_left() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Vanishing");
    cast_with(&mut g, aura, pick(vec![Target::Object(bear)]));
    act(&mut g, Action::Activate(aura, 0));
    disenchant(&mut g, aura);
    assert!(!on_field(&g, bear), "last known information (CR 608.2h)");
    turn_of(&mut g, 4, 1);
    assert!(on_field(&g, bear));
}

#[test]
fn oubliette_holds_a_creature_until_it_leaves() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let bear = put(&mut g, far, "Grizzly Bears");
        let gear = put(&mut g, far, "Bonesplitter");
        equip(&mut g, gear, bear);
        g.objects[bear.0 as usize].counters = 1;
        let oub = hand(&mut g, 0, "Oubliette");
        cast_with(&mut g, oub, pick(vec![Target::Object(bear)]));
        assert!(g.phased_out_now(bear) && g.phased_out_now(gear));
        // Not in its controller's untap step (CR 610.4).
        turn_of(&mut g, 3 + far as u32, far);
        assert!(!on_field(&g, bear));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!on_field(&g, bear));
        disenchant(&mut g, oub);
        assert!(
            on_field(&g, bear) && tapped(&g, bear),
            "phased in tapped, at once"
        );
        assert!(
            on_field(&g, gear) && !tapped(&g, gear),
            "only that creature is tapped"
        );
        assert_eq!((g.obj(bear).counters, g.obj(bear).controller), (1, far));
        assert_eq!(g.power(bear), 5, "still equipped, still with its counter");
    }
}

#[test]
fn oubliette_gone_before_its_trigger_resolves_does_nothing() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let oub = hand(&mut g, 0, "Oubliette");
    act(&mut g, Action::Cast(oub));
    to_target(&mut g);
    act(&mut g, tgt(bear));
    disenchant(&mut g, oub);
    assert!(on_field(&g, bear) && !tapped(&g, bear), "CR 610.4a");
}

#[test]
fn oubliette_phasing_out_isnt_leaving() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let oub = hand(&mut g, 0, "Oubliette");
    cast_with(&mut g, oub, pick(vec![Target::Object(bear)]));
    let teferi = hand(&mut g, 0, "Teferi's Protection");
    cast_with(&mut g, teferi, first);
    assert!(g.phased_out_now(oub) && g.phased_out_now(bear));
    turn_of(&mut g, 4, 1);
    assert!(g.phased_out_now(oub) && g.phased_out_now(bear));
    turn_of(&mut g, 5, 0);
    assert!(on_field(&g, oub) && g.phased_out_now(bear));
    disenchant(&mut g, oub);
    assert!(on_field(&g, bear) && tapped(&g, bear));
}

#[test]
fn out_of_time_holds_every_creature_and_counts_them() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Memnite")).collect();
        tap(&mut g, theirs[0]);
        let oot = hand(&mut g, 0, "Out of Time");
        cast_with(&mut g, oot, first);
        assert_eq!(g.obj(oot).time_counters as usize, n);
        assert!(g.phased_out_now(mine) && theirs.iter().all(|&x| g.phased_out_now(x)));
        // A creature that comes later is left alone.
        let late = put(&mut g, 1, "Grizzly Bears");
        // One counter off in each of its controller's upkeeps; with the last it's sacrificed.
        for k in 1..n {
            turn_of(&mut g, 3 + (k * n) as u32, 0);
            assert_eq!(g.obj(oot).time_counters as usize, n - k);
            assert!(!on_field(&g, mine) && on_field(&g, late));
        }
        turn_of(&mut g, 3 + (n * n) as u32, 0);
        assert_eq!(g.obj(oot).zone, Zone::Graveyard);
        for &x in theirs.iter().chain([&mine]) {
            assert!(on_field(&g, x) && !tapped(&g, x), "untapped before phasing out");
        }
    }
}

#[test]
fn out_of_time_gone_before_its_trigger_resolves_only_untaps() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, bear);
    let oot = hand(&mut g, 0, "Out of Time");
    act(&mut g, Action::Cast(oot));
    advance(&mut g, |g| on_field(g, oot) && !g.items.is_empty());
    disenchant(&mut g, oot);
    assert!(on_field(&g, bear) && !tapped(&g, bear), "CR 610.4a");
}

#[test]
fn out_of_time_phasing_out_keeps_its_counters() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let oot = hand(&mut g, 0, "Out of Time");
    cast_with(&mut g, oot, first);
    let teferi = hand(&mut g, 0, "Teferi's Protection");
    cast_with(&mut g, teferi, first);
    assert!(g.phased_out_now(oot));
    turn_of(&mut g, 4, 1);
    assert!(bears.iter().all(|&x| g.phased_out_now(x)));
    turn_of(&mut g, 5, 0);
    // It phased in before the upkeep, whose trigger took one of the three.
    assert!(on_field(&g, oot));
    assert_eq!(g.obj(oot).time_counters, 2);
    assert!(bears.iter().all(|&x| g.phased_out_now(x)));
}

// ---- Additional phases ----

#[test]
fn full_throttle_adds_two_combats_and_untaps_attackers_at_each() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let idle = put(&mut g, 0, "Memnite");
        tap(&mut g, idle);
        let ft = hand(&mut g, 0, "Full Throttle");
        cast_with(&mut g, ft, first);
        let before = life(&g)[far];
        for k in 1..=3 {
            attack(&mut g, &[bear], far);
            assert!(tapped(&g, bear));
            assert_eq!(g.combats_this_turn as i32, k);
            advance(&mut g, |g| g.step == Step::EndCombat);
            assert_eq!(life(&g)[far], before - 2 * k);
        }
        // The third is the turn's own combat; then the postcombat main phase.
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.combats_this_turn, 3);
        assert!(
            tapped(&g, bear) && tapped(&g, idle),
            "only those that attacked untap"
        );
    }
}

#[test]
fn full_throttle_doesnt_untap_a_new_object() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite"); // so that the second combat has an attacker to declare
    let ft = hand(&mut g, 0, "Full Throttle");
    cast_with(&mut g, ft, first);
    attack(&mut g, &[bear], 1);
    let blink = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, blink, pick(vec![Target::Object(bear)]));
    tap(&mut g, bear);
    advance(&mut g, |g| {
        g.combats_this_turn == 2 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert!(tapped(&g, bear), "it hasn't attacked (CR 400.7)");
}

#[test]
fn full_throttle_after_combat_goes_to_the_end_step() {
    let mut g = game2();
    advance(&mut g, |g| g.step == Step::Main2);
    let ft = hand(&mut g, 0, "Full Throttle");
    cast_with(&mut g, ft, first);
    let c = Step::BeginCombat;
    assert_eq!(phases(&mut g), [Step::Main2, c, c, Step::End]);
    let next = phases(&mut g);
    assert_eq!(next.iter().filter(|&&s| s == c).count(), 1, "only this turn");
}

#[test]
fn full_throttle_and_relentless_assault_newest_first() {
    // CR 500.8: what resolved last comes first. Relentless Assault is a combat, then a main phase.
    let (c, m) = (Step::BeginCombat, Step::Main2);
    for n in [2, 4] {
        for relentless_last in [true, false] {
            let mut g = multi(n);
            for _ in 0..6 {
                put(&mut g, 0, "Mountain");
            }
            let ft = hand(&mut g, 0, "Full Throttle");
            let ra = hand(&mut g, 0, "Relentless Assault");
            let order = if relentless_last { [ft, ra] } else { [ra, ft] };
            for x in order {
                cast_with(&mut g, x, first);
            }
            let want = if relentless_last {
                [Step::Main1, c, m, c, c, c, m, Step::End]
            } else {
                [Step::Main1, c, c, c, m, c, m, Step::End]
            };
            assert_eq!(
                phases(&mut g),
                want,
                "{n} seats, Relentless last: {relentless_last}"
            );
        }
    }
}

#[test]
fn full_throttle_and_aurelia() {
    // Aurelia's additional combat comes right after the combat she attacked in.
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let angel = put(&mut g, 0, "Aurelia, the Warleader");
        let ft = hand(&mut g, 0, "Full Throttle");
        cast_with(&mut g, ft, first);
        attack(&mut g, &[angel], far);
        settle(&mut g);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.combats_this_turn, 4, "hers, two more, the turn's own");
        assert_eq!(phases(&mut g), [Step::Main2, Step::End]);
    }
}

#[test]
fn sphinx_of_the_second_sun_adds_a_beginning_phase() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sphinx of the Second Sun");
        let land = hand(&mut g, 0, "Plains");
        act(&mut g, Action::PlayLand(land));
        let bear = put(&mut g, 0, "Grizzly Bears");
        tap(&mut g, bear);
        advance(&mut g, |g| g.step == Step::Main2);
        let cards = g.players[0].hand.len();
        advance(&mut g, |g| g.step == Step::Upkeep);
        assert_eq!((g.turn, g.active), (3, 0));
        assert!(!tapped(&g, bear), "its untap step");
        assert_eq!(g.players[0].lands_played, 1, "still this turn (CR 305.2)");
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!((g.turn, g.active), (3, 0));
        assert_eq!(g.players[0].hand.len(), cards + 1);
        advance(&mut g, |g| g.turn == 4);
        // An opponent's postcombat main phase: nothing.
        assert!(phases(&mut g).ends_with(&[Step::Main2, Step::End]));
    }
}

#[test]
fn sphinx_of_the_second_sun_and_world_at_war() {
    // The Sphinx's phase was created later, so it comes first (CR 500.8); World at War's main phase
    // is a postcombat one too.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sphinx of the Second Sun");
        let war = hand(&mut g, 0, "World at War");
        cast_with(&mut g, war, first);
        let (u, d, c, m) = (Step::Upkeep, Step::Draw, Step::BeginCombat, Step::Main2);
        let want = [Step::Main1, c, m, u, d, c, m, u, d, Step::End];
        assert_eq!(phases(&mut g), want);
    }
}

#[test]
fn godo_finds_an_equipment_and_untaps_samurai() {
    let mut g = game2();
    let sword = g.add_card(0, cid("Bonesplitter"), Zone::Library);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let sam = put(&mut g, 0, "Selfless Samurai");
    let godo = hand(&mut g, 0, "Godo, Bandit Warlord");
    cast_with(&mut g, godo, yes_and_pick(sword));
    assert!(on_field(&g, sword) && !tapped(&g, sword));
    g.objects[godo.0 as usize].since_turn = 0;
    attack(&mut g, &[godo, bear, sam], 1);
    assert!([godo, bear, sam].iter().all(|&x| tapped(&g, x)));
    settle(&mut g);
    assert!(!tapped(&g, godo) && !tapped(&g, sam) && tapped(&g, bear));
    // The additional combat; attacking again this turn adds no more.
    attack(&mut g, &[godo], 1);
    settle(&mut g);
    assert!(tapped(&g, godo));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.combats_this_turn, 2);
}

// ---- Statics ----

#[test]
fn murkfiend_liege_untaps_in_each_other_players_untap_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let liege = put(&mut g, 0, "Murkfiend Liege");
        let green = put(&mut g, 0, "Grizzly Bears");
        let blue = put(&mut g, 0, "Kraken Hatchling");
        let both = put(&mut g, 0, "Coiling Oracle");
        let white = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, n / 2, "Runeclaw Bear");
        let size = |g: &Game, x| (g.power(x), g.toughness(x));
        assert_eq!(size(&g, liege), (4, 4), "other creatures");
        assert_eq!(size(&g, green), (3, 3));
        assert_eq!(size(&g, blue), (1, 5));
        assert_eq!(size(&g, both), (3, 3), "both bonuses");
        assert_eq!(size(&g, white), (2, 1));
        assert_eq!(size(&g, theirs), (2, 2));
        for k in 1..n {
            for x in [liege, green, blue, both, white] {
                tap(&mut g, x);
            }
            turn_of(&mut g, 3 + k as u32, k);
            for x in [liege, green, blue, both] {
                assert!(!tapped(&g, x), "seat {k}'s untap step");
            }
            assert!(tapped(&g, white));
        }
    }
}

#[test]
fn murkfiend_liege_and_stun_counters() {
    let mut g = game2();
    put(&mut g, 0, "Murkfiend Liege");
    let bear = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, bear);
    g.objects[bear.0 as usize].stun = 2;
    turn_of(&mut g, 4, 1);
    assert!(tapped(&g, bear));
    assert_eq!(g.obj(bear).stun, 1);
    // With Seedborn Muse it still untaps only once in one untap step (CR 502.3).
    put(&mut g, 0, "Seedborn Muse");
    g.objects[bear.0 as usize].stun = 3;
    turn_of(&mut g, 6, 1);
    assert_eq!(g.obj(bear).stun, 1, "one in seat 0's untap step, one in seat 1's");
}

#[test]
fn druids_familiar_pumps_the_pair() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Memnite");
    let fam = hand(&mut g, 0, "Druid's Familiar");
    cast_with(&mut g, fam, yes_and_pick(bear));
    assert_eq!(g.paired_partner(fam), Some(bear));
    assert_eq!((g.power(fam), g.toughness(fam)), (4, 4));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    assert_eq!(g.power(other), 1);
    // Phasing one out unpairs them for good (CR 702.95e, 702.26b).
    let oub = hand(&mut g, 0, "Oubliette");
    cast_with(&mut g, oub, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(fam), g.toughness(fam)), (2, 2));
    disenchant(&mut g, oub);
    assert!(on_field(&g, bear));
    assert_eq!((g.power(fam), g.power(bear)), (2, 2));
}

// ---- One-offs ----

#[test]
fn goblin_welder_swaps_one_players_artifacts() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let welder = put(&mut g, 0, "Goblin Welder");
        let ring = put(&mut g, far, "Sol Ring");
        put(&mut g, 0, "Sol Ring"); // its controller has no artifact card
        assert!(!g.legal_actions().contains(&Action::Activate(welder, 0)));
        let mem = graveyard(&mut g, far, "Memnite");
        graveyard(&mut g, far, "Grizzly Bears");
        act(&mut g, Action::Activate(welder, 0));
        assert_eq!(object_targets(&g), [ring]);
        act(&mut g, tgt(ring));
        assert_eq!(object_targets(&g), [mem], "artifact cards only");
        act(&mut g, tgt(mem));
        settle(&mut g);
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
        assert!(on_field(&g, mem) && tapped(&g, welder));
        assert_eq!(g.obj(mem).controller, far);
    }
}

#[test]
fn goblin_welder_needs_both_targets() {
    let mut g = game2();
    let welder = put(&mut g, 0, "Goblin Welder");
    let ring = put(&mut g, 1, "Sol Ring");
    let mem = graveyard(&mut g, 1, "Memnite");
    act(&mut g, Action::Activate(welder, 0));
    act(&mut g, tgt(ring));
    act(&mut g, tgt(mem));
    disenchant(&mut g, ring);
    assert_eq!(g.obj(mem).zone, Zone::Graveyard, "the artifact was gone");
}

#[test]
fn goblin_welder_and_grafdiggers_cage() {
    let mut g = game2();
    let welder = put(&mut g, 0, "Goblin Welder");
    let cage = put(&mut g, 1, "Grafdigger's Cage");
    let mem = graveyard(&mut g, 1, "Memnite");
    act(&mut g, Action::Activate(welder, 0));
    act(&mut g, tgt(cage));
    act(&mut g, tgt(mem));
    settle(&mut g);
    assert_eq!(g.obj(cage).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(mem).zone,
        Zone::Graveyard,
        "the Cage was there as both would happen"
    );
}

/// Seat 0 casts `name`, seat 1 answers with Counterspell; whether it was countered.
fn countered(g: &mut Game, name: &str) -> bool {
    let c = hand(g, 0, name);
    let before = g.players[0].hand.len();
    act(g, Action::Cast(c));
    act(g, Action::PassPriority);
    let no = hand(g, 1, "Counterspell");
    act(g, Action::Cast(no));
    act(g, tgt(c));
    settle(g);
    let resolved = on_field(g, c) || g.players[0].hand.len() == before + 1; // Divination
    !resolved
}

#[test]
fn overmaster_protects_only_the_next_instant_or_sorcery() {
    let mut g = game2();
    let over = hand(&mut g, 0, "Overmaster");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, over, first);
    assert_eq!(g.players[0].hand.len(), cards, "drew a card");
    // A creature spell doesn't use it up, and can be countered.
    assert!(countered(&mut g, "Grizzly Bears"));
    assert!(!countered(&mut g, "Divination"));
    assert!(countered(&mut g, "Divination"));
}

#[test]
fn overmaster_lasts_only_this_turn() {
    let mut g = game2();
    let over = hand(&mut g, 0, "Overmaster");
    cast_with(&mut g, over, first);
    turn_of(&mut g, 5, 0);
    assert!(countered(&mut g, "Divination"));
}

#[test]
fn magma_opus_divides_only_among_its_damage_targets() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let wall = put(&mut g, far, "Kraken Hatchling");
        let ring = put(&mut g, far, "Sol Ring");
        let opus = hand(&mut g, 0, "Magma Opus");
        let (before, cards) = (life(&g), g.players[0].hand.len());
        act(&mut g, Action::Cast(opus));
        act(&mut g, tgt(ring));
        assert!(
            !object_targets(&g).contains(&ring),
            "two different permanents (CR 115.3)"
        );
        assert!(!g.legal_actions().contains(&Action::No), "both are needed");
        act(&mut g, tgt(wall));
        // The same creature may be a damage target too: another "target".
        act(&mut g, tgt(wall));
        act(&mut g, Action::Target(Target::Player(far)));
        act(&mut g, Action::No);
        // The split is chosen as it's cast (CR 601.2d).
        let amounts: Vec<Action> = (1..=3).map(Action::Amount).collect();
        assert_eq!(g.legal_actions(), amounts, "4 among two targets");
        act(&mut g, Action::Amount(1));
        assert!(
            matches!(g.pending, Pending::Priority(_)),
            "cast, with its split chosen"
        );
        settle(&mut g);
        assert!(tapped(&g, ring) && tapped(&g, wall));
        assert_eq!((g.obj(wall).damage, g.obj(ring).damage), (1, 0));
        let mut want = before;
        want[far] -= 3;
        assert_eq!(life(&g), want);
        let made = tokens(&g, 0, "Elemental");
        assert_eq!(made.len(), 1);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (4, 4));
        assert_eq!(g.players[0].hand.len(), cards - 1 + 2);
    }
}

#[test]
fn magma_opus_share_of_an_illegal_target_is_lost() {
    let mut g = game2();
    for _ in 0..5 {
        put(&mut g, 0, "Swamp");
    }
    let wall = put(&mut g, 1, "Kraken Hatchling");
    let (a, b) = (put(&mut g, 1, "Sol Ring"), put(&mut g, 1, "Mind Stone"));
    let opus = hand(&mut g, 0, "Magma Opus");
    let before = life(&g)[1];
    act(&mut g, Action::Cast(opus));
    for x in [a, b, wall] {
        act(&mut g, tgt(x));
    }
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::No);
    act(&mut g, Action::Amount(3));
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![Target::Object(wall)]));
    assert_eq!(g.obj(wall).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], before - 1, "the split stays as chosen (CR 608.2b)");
    assert!(tapped(&g, a) && tapped(&g, b));
}

#[test]
fn magma_opus_without_damage_and_its_treasure() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 1, "Sol Ring"), put(&mut g, 1, "Mind Stone"));
    let opus = hand(&mut g, 0, "Magma Opus");
    let before = life(&g);
    act(&mut g, Action::Cast(opus));
    act(&mut g, tgt(a));
    act(&mut g, tgt(b));
    act(&mut g, Action::No); // "any number of targets": none
    settle(&mut g);
    assert!(tapped(&g, a) && tapped(&g, b));
    assert_eq!(life(&g), before);
    let other = hand(&mut g, 0, "Magma Opus");
    act(&mut g, Action::Activate(other, 0));
    settle(&mut g);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}
