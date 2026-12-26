//! Cards push 5, lane cnt2: the cards core lane cnt2's pieces and the existing counts unlock
//! (src/scripts/w5_cnt2.rs). Helpers copied from tests/w5_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn your_tokens(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.is_token(x)).collect()
}

/// Passes until a target is asked for, then names `t` and resolves everything.
fn when_asked_target(g: &mut Game, t: Target) {
    advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(g, Action::Target(t));
    settle(g);
}

#[test]
fn every_lane_w5_cnt2_card_is_supported() {
    for name in bolt_cards::scripts::W5_CNT2_SCRIPTED {
        supported(name);
    }
    // Still parked: see the lane report (each needs more than these pieces). The Lion-Turtle is
    // core lane post1's.
}

#[test]
fn only_lane_w5_cnt2_cards_use_the_cnt2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_CNT2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_cnt2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.mana_ext.w3c_d,
                    f.enters_counters
                );
                s.contains("LaneW5cCnt2")
                    || s.contains("W5cCnt2(")
                    || s.contains("W5cCnt2Your")
                    || s.contains("W5cCnt2Land")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane cnt2's pieces",
                d.name
            );
        }
    }
}

#[test]
fn kithkeeper_makes_a_kithkin_per_color_and_taps_three_to_pump() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Kithkeeper");
    cast_with(&mut g, k, first);
    // White (itself) and green (the Bears, the Kithkin): two colors as it resolved.
    let kith = tokens(&g, 0, "Kithkin");
    assert_eq!(kith.len(), 2);
    assert_eq!(g.colors_of(kith[0]), [true, false, false, false, true]);
    assert_eq!((g.power(kith[0]), g.toughness(kith[0])), (1, 1));
    act(&mut g, Action::ActivateWith(k, 0, k));
    run(&mut g, first);
    assert_eq!(g.power(k), 6);
    assert!(g.keywords(k).has(Keywords::FLYING));
    // Itself and two of the other three (the player chose; `first` took what came first).
    let others = kith
        .iter()
        .chain(named(&g, 0, "Grizzly Bears").iter())
        .filter(|&&x| tapped(&g, x))
        .count();
    assert!(tapped(&g, k));
    assert_eq!(others, 2);
}

#[test]
fn earthen_ally_counts_ally_colors_and_earthbends_five() {
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Earthen Ally");
    assert_eq!(g.power(a), 1, "green, itself");
    let forest = named(&g, 0, "Forest")[0];
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(vec![obj(forest)]));
    assert_eq!(counters(&g, forest), 5);
    assert!(g.types_of(forest).creature);
    assert!(g.keywords(forest).has(Keywords::HASTE));
}

#[test]
fn hancock_pumps_other_zombies_and_mutants_by_its_counters() {
    let mut g = game_with(2, 1);
    let h = put(&mut g, 0, "Hancock, Ghoulish Mayor");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let mutant = put(&mut g, 0, "Mirelurk Queen");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    g.objects[h.0 as usize].counters = 2;
    assert_eq!(g.power(ghoul), 4);
    assert_eq!(g.power(mutant), g.def_of(mutant).power + 2);
    assert_eq!(g.power(bear), 2);
    assert_eq!(g.power(theirs), 2);
    assert_eq!(g.power(h), 4, "its own counters only");
}

#[test]
fn focus_fire_deals_two_plus_your_creatures_to_an_attacker() {
    let mut g = game_with(2, 2);
    let dm = put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Focus Fire");
    // Not castable on a creature out of combat.
    assert!(!legal(&g, Action::Cast(f)));
    to_attacks(&mut g);
    act(&mut g, Action::Attack(dm));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.step != Step::Main1
    });
    cast_with(&mut g, f, pick(vec![obj(dm)]));
    assert_eq!(g.objects[dm.0 as usize].damage, 4);
}

#[test]
fn esper_ramuh_counts_noncreature_nonland_cards() {
    let mut g = game_with(2, 2);
    for c in [
        "Lightning Bolt",
        "Divination",
        "Sol Ring",
        "Grizzly Bears",
        "Forest",
    ] {
        graveyard(&mut g, 0, c);
    }
    let dm = put(&mut g, 1, "Colossal Dreadmaw");
    let s = hand(&mut g, 0, "Summon: Esper Ramuh");
    cast_with(&mut g, s, pick(vec![obj(dm)]));
    assert_eq!(g.objects[dm.0 as usize].damage, 3);
}

#[test]
fn halana_and_alena_put_their_power_on_another_creature() {
    let mut g = game_with(2, 1);
    let h = put(&mut g, 0, "Halana and Alena, Partners");
    g.objects[h.0 as usize].counters = 1;
    let bear = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    assert_eq!(counters(&g, bear), 3);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    assert_eq!(counters(&g, h), 1);
}

#[test]
fn aatchik_makes_insects_and_drains_when_another_insect_dies() {
    let mut g = game_with(4, 2);
    for c in ["Sol Ring", "Grizzly Bears", "Memnite", "Divination"] {
        graveyard(&mut g, 0, c);
    }
    let a = hand(&mut g, 0, "Aatchik, Emerald Radian");
    cast_with(&mut g, a, first);
    let a = named(&g, 0, "Aatchik, Emerald Radian")[0];
    let bugs = tokens(&g, 0, "Insect");
    assert_eq!(bugs.len(), 3, "artifact and/or creature cards, each once");
    assert_eq!(g.colors_of(bugs[0]), [false, false, false, false, true]);
    assert!(!g.keywords(bugs[0]).has(Keywords::FLYING));
    bolt(&mut g, obj(bugs[0]));
    assert_eq!(counters(&g, a), 1);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn join_the_collective_counts_nonartifact_creatures_destroyed() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite");
    put(&mut g, 1, "Colossal Dreadmaw");
    put(&mut g, 1, "Ornithopter");
    let j = hand(&mut g, 0, "Join the Collective");
    cast_with(&mut g, j, first);
    let borg = your_tokens(&g, 0);
    assert_eq!(borg.len(), 2);
    assert!(g.types_of(borg[0]).artifact && g.types_of(borg[0]).creature);
    assert!(g.permanents(1).all(|x| !g.types_of(x).creature));
}

#[test]
fn bumi_bash_hits_for_lands_or_destroys_a_land_creature_or_nonbasic() {
    let mut g = game_with(2, 2);
    let dm = put(&mut g, 1, "Colossal Dreadmaw");
    let b = hand(&mut g, 0, "Bumi Bash");
    act(&mut g, Action::CastModal(b, 0));
    run(&mut g, pick(vec![obj(dm)]));
    assert_eq!(zone(&g, dm), Zone::Graveyard, "10 damage");
    let mut g = game_with(2, 2);
    let tower = put(&mut g, 1, "Command Tower");
    let basic = named(&g, 1, "Forest")[0];
    let b = hand(&mut g, 0, "Bumi Bash");
    act(&mut g, Action::CastModal(b, 1));
    assert!(legal(&g, Action::Target(obj(tower))));
    assert!(!legal(&g, Action::Target(obj(basic))));
    run(&mut g, pick(vec![obj(tower)]));
    assert_eq!(zone(&g, tower), Zone::Graveyard);
}

#[test]
fn bumi_bash_destroys_an_earthbent_basic() {
    let mut g = game_with(2, 3);
    let forest = named(&g, 1, "Forest")[0];
    let ally = put(&mut g, 0, "Earthen Ally");
    let mine = named(&g, 0, "Forest")[0];
    act(&mut g, Action::Activate(ally, 0));
    run(&mut g, pick(vec![obj(mine)]));
    assert!(g.types_of(mine).creature);
    let b = hand(&mut g, 0, "Bumi Bash");
    act(&mut g, Action::CastModal(b, 1));
    assert!(legal(&g, Action::Target(obj(mine))), "a land creature");
    assert!(
        !legal(&g, Action::Target(obj(forest))),
        "a basic land that isn't a creature"
    );
}

#[test]
fn jenova_grows_a_mutant_and_draws_its_power_when_it_dies() {
    let mut g = game_with(2, 2);
    let j = put(&mut g, 0, "Jenova, Ancient Calamity");
    g.objects[j.0 as usize].counters = 2;
    let bear = put(&mut g, 0, "Grizzly Bears");
    when_asked_target(&mut g, obj(bear));
    assert_eq!(counters(&g, bear), 3);
    assert!(g.has_subtype(bear, "Mutant"));
    let lib = library(&g, 0);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.items.is_empty()
    });
    bolt(&mut g, obj(bear));
    bolt(&mut g, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 5, "its power as it last existed");
    // Jenova (3/7) isn't a Mutant: its own death draws nothing.
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
        bolt(&mut g, obj(j));
    }
    assert_eq!(zone(&g, j), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 5);
}

#[test]
fn jenova_reads_an_undying_mutant_as_it_died() {
    // Hancock (a Zombie Mutant) dies 2/1 and undying returns it 3/2 before Jenova's trigger
    // resolves: Jenova still draws 2, its power as it last existed (CR 400.7, 608.2h).
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Jenova, Ancient Calamity");
    let h = put(&mut g, 0, "Hancock, Ghoulish Mayor");
    let lib = library(&g, 0);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    let (mut back_first, mut guard) = (false, 0);
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(h)),
            Pending::Decide(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
        if library(&g, 0) == lib && zone(&g, h) == Zone::Battlefield {
            back_first = true;
        }
    }
    assert!(back_first, "undying resolved first");
    assert_eq!(zone(&g, h), Zone::Battlefield);
    assert_eq!((g.power(h), g.toughness(h)), (3, 2));
    assert_eq!(library(&g, 0), lib - 2);
}

#[test]
fn vault_87_takes_a_non_mutant_creature() {
    let mut g = game_with(2, 2);
    let dm = put(&mut g, 1, "Colossal Dreadmaw");
    let s = hand(&mut g, 0, "Vault 87: Forced Evolution");
    cast_with(&mut g, s, pick(vec![obj(dm)]));
    assert_eq!(g.objects[dm.0 as usize].controller, 0);
}

#[test]
fn butch_makes_a_rogue_and_grows_for_other_rogues_when_attacking() {
    let mut g = game_with(2, 2);
    let b = put(&mut g, 0, "Butch DeLoria, Tunnel Snake");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::MENACE));
    assert!(g.has_subtype(bear, "Rogue"));
    attack_seat(&mut g, &[b], 1);
    assert_eq!(g.power(b), 3);
}

#[test]
fn morlun_enters_with_x_and_deals_x_to_an_opponent() {
    let mut g = game_with(4, 2);
    let m = hand(&mut g, 0, "Morlun, Devourer of Spiders");
    act(&mut g, Action::CastX(m, 3));
    run(&mut g, pick(vec![Target::Player(2)]));
    let m = named(&g, 0, "Morlun, Devourer of Spiders")[0];
    assert_eq!(counters(&g, m), 3);
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
}

#[test]
fn seismic_sense_looks_at_lands_you_control() {
    let mut g = game_with(2, 2);
    let s = hand(&mut g, 0, "Seismic Sense");
    let (h, lib) = (hand_len(&g, 0), library(&g, 0));
    cast_with(&mut g, s, pick_card);
    assert_eq!(hand_len(&g, 0), h, "Seismic Sense left, a Plains came");
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn wojek_investigates_for_each_opponent_with_more_cards() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Wojek Investigator");
    for _ in 0..3 {
        hand(&mut g, 2, "Plains");
    }
    let expect = (1..4).filter(|&q| hand_len(&g, q) > hand_len(&g, 0)).count();
    assert_eq!(expect, 1);
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn command_chair_adds_the_greatest_commander_mana_value_you_control() {
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Command Chair");
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert!(
        g.players[0].pool.is_empty(),
        "the commander is in the command zone"
    );
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Command Chair");
    let dm = put(&mut g, 0, "Colossal Dreadmaw");
    g.commanders[0] = Some(dm);
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), 6);
}

#[test]
fn tangleweave_armor_reads_your_commander_in_any_zone() {
    let mut g = game_with(4, 2);
    let mv = g.def_of(g.commanders[0].unwrap()).cost.mana_value() as i32;
    let t = hand(&mut g, 0, "Tangleweave Armor");
    cast_with(&mut g, t, first);
    let germ = your_tokens(&g, 0)[0];
    assert_eq!((g.power(germ), g.toughness(germ)), (mv, mv));
}

#[test]
fn infinite_guideline_station_counts_multicolored_permanents() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Kitchen Finks");
    put(&mut g, 0, "Kitchen Finks");
    put(&mut g, 1, "Yargle and Multani");
    let s = hand(&mut g, 0, "Infinite Guideline Station");
    cast_with(&mut g, s, first);
    let robots = your_tokens(&g, 0);
    assert_eq!(robots.len(), 3, "itself and the two Finks");
    assert!(robots.iter().all(|&r| tapped(&g, r)));
    // Flying only in its 12+ box.
    let s = named(&g, 0, "Infinite Guideline Station")[0];
    assert!(!g.keywords(s).has(Keywords::FLYING));
    g.objects[s.0 as usize].kind_counters = 12;
    assert!(g.keywords(s).has(Keywords::FLYING));
    assert!(g.types_of(s).creature);
}

#[test]
fn white_lotus_tile_counts_the_biggest_shared_type() {
    let mut g = game_with(2, 1);
    for c in [
        "Llanowar Elves",
        "Elvish Mystic",
        "Elvish Archdruid",
        "Grizzly Bears",
    ] {
        put(&mut g, 0, c);
    }
    let t = put(&mut g, 0, "White Lotus Tile");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn the_boulder_earthbends_by_big_creatures() {
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "The Boulder, Ready to Rumble");
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Grizzly Bears");
    attack_seat(&mut g, &[b], 1);
    let bent: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && counters(&g, x) > 0)
        .collect();
    assert_eq!(bent.len(), 1);
    assert_eq!(counters(&g, bent[0]), 2);
}

#[test]
fn kyoshi_island_plaza_searches_per_shrine() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Go-Shintai of Boundless Vigor");
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let before = lands(&g);
    let k = hand(&mut g, 0, "Kyoshi Island Plaza");
    cast_with(&mut g, k, pick_card);
    assert_eq!(lands(&g), before + 2);
}

#[test]
fn the_endstone_draws_on_spells_and_lands_and_halves_your_life() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "The Endstone");
    let lib = library(&g, 0);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(library(&g, 0), lib - 3);
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    assert_eq!(library(&g, 0), lib - 4);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.players[0].life, 20);
}

#[test]
fn elixir_shuffles_nonland_cards_in_and_gains_that_much() {
    let mut g = game_with(2, 2);
    let e = put(&mut g, 0, "Elixir");
    for c in ["Divination", "Grizzly Bears"] {
        graveyard(&mut g, 0, c);
    }
    let forest = graveyard(&mut g, 0, "Forest");
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, 42);
    assert_eq!(library(&g, 0), lib + 2);
    assert_eq!(zone(&g, forest), Zone::Graveyard);
    assert_eq!(zone(&g, e), Zone::Exile);
}

#[test]
fn cid_pumps_artifact_creatures_and_heroes_by_artificers() {
    let mut g = game_with(2, 1);
    let cid_ = put(&mut g, 0, "Cid, Timeless Artificer");
    let memnite = put(&mut g, 0, "Memnite");
    let hero = put(&mut g, 0, "Valeria Richards, Precocious");
    let bear = put(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Blade Splicer");
    assert_eq!(g.power(memnite), 3);
    assert_eq!(g.power(hero), g.def_of(hero).power + 2);
    assert_eq!(g.power(bear), 2);
    assert_eq!(g.power(cid_), 4);
}

#[test]
fn mass_polymorph_reveals_until_that_many_creature_cards() {
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite");
    let dm = g.add_card(0, cid("Colossal Dreadmaw"), Zone::Library);
    let b2 = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.add_card(0, cid("Plains"), Zone::Library);
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let m = hand(&mut g, 0, "Mass Polymorph");
    cast_with(&mut g, m, first);
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(zone(&g, elf), Zone::Battlefield);
    assert_eq!(zone(&g, b2), Zone::Battlefield);
    assert_eq!(zone(&g, dm), Zone::Library);
}

#[test]
fn mass_polymorph_creatures_enter_together() {
    // Two Hinterland Sanctifiers revealed: each sees the other enter (CR 603.6a), whichever is
    // moved first.
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite");
    g.add_card(0, cid("Plains"), Zone::Library);
    let a = g.add_card(0, cid("Hinterland Sanctifier"), Zone::Library);
    let b = g.add_card(0, cid("Hinterland Sanctifier"), Zone::Library);
    let before = g.players[0].life;
    let m = hand(&mut g, 0, "Mass Polymorph");
    cast_with(&mut g, m, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Battlefield));
    assert_eq!(g.players[0].life, before + 2);
}

#[test]
fn investigators_journal_enters_with_the_most_creatures_a_player_controls() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        put(&mut g, 2, "Grizzly Bears");
    }
    let j = hand(&mut g, 0, "Investigator's Journal");
    cast_with(&mut g, j, first);
    let j = named(&g, 0, "Investigator's Journal")[0];
    assert_eq!(g.objects[j.0 as usize].kind_counters, 3);
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(j, 0));
    settle(&mut g);
    assert_eq!(g.objects[j.0 as usize].kind_counters, 2);
    assert_eq!(library(&g, 0), lib - 1);
    act(&mut g, Action::Activate(j, 1));
    settle(&mut g);
    assert_eq!(zone(&g, j), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 2);
}

#[test]
fn diamond_weapon_costs_less_per_permanent_card_and_ignores_combat_damage() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Forest");
    let w = hand(&mut g, 0, "Diamond Weapon");
    assert!(!legal(&g, Action::Cast(w)));
    for c in ["Forest", "Grizzly Bears", "Sol Ring", "Memnite", "Divination"] {
        graveyard(&mut g, 0, c);
    }
    assert!(legal(&g, Action::Cast(w)), "{{3}}{{G}}{{G}} with six lands");
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Diamond Weapon");
    let dm = put(&mut g, 1, "Colossal Dreadmaw");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(dm));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: w,
            attacker: dm,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.objects[w.0 as usize].damage, 0);
    assert_eq!(zone(&g, dm), Zone::Graveyard, "8 damage back");
    bolt_by(&mut g, 1, obj(w));
}

/// Player `p` casts Lightning Bolt at `t` (with priority) and resolves it.
fn bolt_by(g: &mut Game, p: usize, t: Target) {
    let b = hand(g, p, "Lightning Bolt");
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
    if let Target::Object(x) = t {
        assert_eq!(
            g.objects[x.0 as usize].damage, 3,
            "noncombat damage isn't prevented"
        );
    }
}
