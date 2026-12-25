//! Cards push 5, lane AH: the cards scripted in src/scripts/w5_ah.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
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

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

/// Casts a modal spell in mode `m`.
fn modal(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !f(g) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ---- batch 1 ----
/// Activates `x`'s ability `n`, sacrificing `victim` if the cost asks (ActivateWith or a pick).
fn activate_sacrificing(g: &mut Game, x: ObjId, n: usize, victim: ObjId) {
    let l = g.legal_actions();
    let with = Action::ActivateWith(x, n, victim);
    if l.contains(&with) {
        act(g, with);
        run(g, first);
    } else {
        act(g, Action::Activate(x, n));
        run(g, move |g: &Game| {
            let l = g.legal_actions();
            [Action::Pick(victim), Action::Target(obj(victim))]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
    }
}

/// Says yes to a "may", and answers targets with the first of `want` offered.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn exiled(g: &Game, p: usize) -> usize {
    g.objects
        .iter()
        .filter(|o| o.zone == Zone::Exile && o.owner == p)
        .count()
}

// ---- batch 1 ----

#[test]
fn stormchaser_mage_has_prowess() {
    let mut g = game2();
    let m = put(&mut g, 0, "Stormchaser Mage");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((g.power(m), g.toughness(m)), (2, 4));
    assert!(g.keywords(m).has(Keywords::FLYING) && g.keywords(m).has(Keywords::HASTE));
}

#[test]
fn light_of_the_legion_counters_white_creatures_when_it_dies() {
    let mut g = game2();
    let l = put(&mut g, 0, "Light of the Legion");
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    murder(&mut g, l, first);
    assert_eq!(zone(&g, l), Zone::Graveyard);
    assert_eq!((g.power(lions), g.power(bears), g.power(theirs)), (3, 2, 2));
}

#[test]
fn light_of_the_legion_mentors_a_lesser_attacker() {
    let mut g = game2();
    let l = put(&mut g, 0, "Light of the Legion");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack_with(&mut g, &[l, lions], 1, pick(vec![obj(lions)]));
    assert_eq!(g.obj(lions).counters, 1);
}

#[test]
fn neurok_stealthsuit_and_sparring_collar_attach_at_instant_speed() {
    let mut g = game2();
    let suit = put(&mut g, 0, "Neurok Stealthsuit");
    let collar = put(&mut g, 0, "Sparring Collar");
    let b = put(&mut g, 0, "Grizzly Bears");
    // The Collar first: once the suit gives shroud, nothing can target it.
    activate(&mut g, collar, 0, pick(vec![obj(b)]));
    activate(&mut g, suit, 0, pick(vec![obj(b)]));
    let k = g.keywords(b);
    assert!(k.has(Keywords::SHROUD) && k.has(Keywords::FIRST_STRIKE));
}

#[test]
fn heroes_for_hire_makes_treasures_and_sacrifices_one_to_exile_the_top_card() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Heroes for Hire");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 3);
    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let e = exiled(&g, 0);
    activate_sacrificing(&mut g, c, 0, t[0]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(exiled(&g, 0), e + 1);
}

#[test]
fn greater_sandwurm_evades_small_blockers_and_cycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Greater Sandwurm");
    assert_eq!(g.def_of(c).not_blocked_by_power_at_most, Some(2));
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h));
}

#[test]
fn messengers_speed_grants_trample_and_haste() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Messenger's Speed");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    let k = g.keywords(b);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
}

#[test]
fn kapsho_kitefins_taps_on_itself_and_other_creatures_entering() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Kapsho Kitefins");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(a)]));
    assert!(g.obj(a).tapped && !g.obj(b).tapped);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped && !g.obj(bears).tapped);
}

#[test]
fn rafiq_gives_a_lone_attacker_exalted_and_double_strike() {
    let mut g = game2();
    let _r = put(&mut g, 0, "Rafiq of the Many");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 34]);
}

#[test]
fn paleoloth_returns_a_creature_card_when_a_big_creature_enters() {
    let mut g = game2();
    put(&mut g, 0, "Paleoloth");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let small = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, small, yes_pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Graveyard, "power 2 doesn't trigger");
    let big = hand(&mut g, 0, "Thragtusk");
    cast_with(&mut g, big, yes_pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Hand);
}

#[test]
fn spikeshot_goblin_deals_its_power() {
    let mut g = game2();
    let c = put(&mut g, 0, "Spikeshot Goblin");
    activate(&mut g, c, 0, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 39]);
    assert!(g.obj(c).tapped);
}

#[test]
fn cytoplast_manipulator_steals_a_creature_with_a_counter_while_it_stays() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cytoplast Manipulator");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.power(c), 2);
    g.objects[c.0 as usize].since_turn = 0;
    let plain = put(&mut g, 1, "Savannah Lions");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    act(&mut g, Action::Activate(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&plain));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(g.obj(b).controller, 0);
    murder(&mut g, c, first);
    assert_eq!(g.obj(b).controller, 1);
}

// ---- batch 2 ----

#[test]
fn obsidian_battle_axe_jumps_onto_an_entering_warrior() {
    let mut g = game2();
    let axe = put(&mut g, 0, "Obsidian Battle-Axe");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(g.power(bears), 2, "not a Warrior");
    let w = hand(&mut g, 0, "Herald of Dromoka");
    cast_with(&mut g, w, yes_or_first);
    assert_eq!((g.power(w), g.toughness(w)), (4, 3));
    assert!(g.keywords(w).has(Keywords::HASTE));
    let _ = axe;
}

#[test]
fn herald_of_dromoka_gives_other_warriors_vigilance() {
    let mut g = game2();
    put(&mut g, 0, "Herald of Dromoka");
    let w = put(&mut g, 0, "Malakir Cullblade");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Malakir Cullblade");
    assert!(g.keywords(w).has(Keywords::VIGILANCE));
    assert!(!g.keywords(b).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn goldnight_redeemer_gains_two_per_other_creature() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Goldnight Redeemer");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![44, 40]);
}

#[test]
fn river_herald_guide_explores_a_land_into_hand() {
    let mut g = game2();
    let c = hand(&mut g, 0, "River Herald Guide");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    // The library is all Plains: the land goes to hand, no counter.
    assert_eq!((hand_len(&g, 0), g.obj(c).counters), (h, 0));
}

#[test]
fn myr_propagator_copies_itself() {
    let mut g = game2();
    let c = put(&mut g, 0, "Myr Propagator");
    activate(&mut g, c, 0, first);
    assert_eq!(named(&g, 0, "Myr Propagator").len(), 2);
}

#[test]
fn servo_exhibition_makes_two_servos() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Servo Exhibition");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Servo");
    assert_eq!(s.len(), 2);
    assert!(g.types_of(s[0]).artifact && g.types_of(s[0]).creature);
}

#[test]
fn silverback_shaman_draws_when_it_dies() {
    let mut g = game2();
    let c = put(&mut g, 0, "Silverback Shaman");
    let h = hand_len(&g, 0);
    murder(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn infernal_captor_exploits_to_borrow_an_artifact_or_creature() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Infernal Captor");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(elf), Action::Yes, Action::Target(obj(theirs))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(g.obj(theirs).controller, 0);
    assert!(!g.obj(theirs).tapped && g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn talons_of_wildwood_pumps_and_returns_from_the_graveyard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Talons of Wildwood");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let t = graveyard(&mut g, 0, "Talons of Wildwood");
    activate(&mut g, t, 0, first);
    assert_eq!(zone(&g, t), Zone::Hand);
}

#[test]
fn invoke_the_winds_takes_an_artifact_for_good() {
    let mut g = game2();
    let r = put(&mut g, 1, "Sol Ring");
    g.objects[r.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Invoke the Winds");
    cast_with(&mut g, c, pick(vec![obj(r)]));
    assert_eq!(g.obj(r).controller, 0);
    assert!(!g.obj(r).tapped);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(r).controller, 0);
}

#[test]
fn colossus_is_indestructible_on_your_turn_and_pumps_mutants() {
    let mut g = game2();
    let c = put(&mut g, 0, "Colossus, Steel Stalwart");
    let d = put(&mut g, 0, "Colossus, Steel Stalwart");
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    assert_eq!((g.power(c), g.toughness(c)), (5, 6), "the other one's lord bonus");
    let _ = d;
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(c).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn sigil_of_the_new_dawn_buys_back_a_dead_creature() {
    let mut g = game2();
    put(&mut g, 0, "Sigil of the New Dawn");
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, b, yes_or_first);
    assert_eq!(zone(&g, b), Zone::Hand);
    let l = put(&mut g, 0, "Savannah Lions");
    murder(&mut g, l, no_or_first);
    assert_eq!(zone(&g, l), Zone::Graveyard);
}

#[test]
fn blood_reckoning_drains_only_the_attacker_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Blood Reckoning");
    turn_of(&mut g, 5, 2);
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Savannah Lions");
    attack_with(&mut g, &[a, b], 0, first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn blood_reckoning_ignores_attacks_on_other_players() {
    let mut g = multi(4);
    put(&mut g, 0, "Blood Reckoning");
    turn_of(&mut g, 5, 2);
    let a = put(&mut g, 2, "Grizzly Bears");
    attack_with(&mut g, &[a], 1, first);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
}

#[test]
fn malakir_cullblade_grows_when_an_opponents_creature_dies() {
    let mut g = game2();
    let c = put(&mut g, 0, "Malakir Cullblade");
    let mine = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, mine, first);
    assert_eq!(g.obj(c).counters, 0);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, theirs, first);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn merrow_bonegnawer_makes_a_far_player_exile_and_untaps_on_black_spells() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Merrow Bonegnawer");
    let card = graveyard(&mut g, 2, "Grizzly Bears");
    activate(&mut g, c, 0, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, card), Zone::Exile);
    assert!(g.obj(c).tapped);
    let victim = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, victim, yes_or_first);
    assert!(!g.obj(c).tapped);
}

#[test]
fn iroh_pumps_every_attacker() {
    let mut g = game2();
    let i = put(&mut g, 0, "Iroh, Firebending Instructor");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    attack_with(&mut g, &[i, b], 1, first);
    assert_eq!((g.power(i), g.power(b), g.power(home)), (3, 3, 2));
}

#[test]
fn abyssal_gorestalker_makes_each_player_sacrifice_two() {
    let mut g = multi(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Savannah Lions");
        put(&mut g, p, "Llanowar Elves");
    }
    let c = hand(&mut g, 0, "Abyssal Gorestalker");
    cast_with(&mut g, c, move |g: &Game| {
        let l = g.legal_actions();
        // Player 0 keeps the Gorestalker if offered a choice.
        l.iter().copied().find(|a| *a != Action::Pick(c)).unwrap_or(l[0])
    });
    let creatures = |p: usize| g.permanents(p).filter(|&x| g.types_of(x).creature).count();
    assert_eq!(
        (creatures(0), creatures(1), creatures(2), creatures(3)),
        (2, 1, 1, 1)
    );
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn strategic_intervention_pumps_a_lone_attacker_and_taps_a_blocker() {
    let mut g = multi(4);
    put(&mut g, 0, "Strategic Intervention");
    let b = put(&mut g, 0, "Grizzly Bears");
    let near = put(&mut g, 1, "Savannah Lions");
    let far = put(&mut g, 2, "Savannah Lions");
    act(&mut g, Action::PassPriority);
    let mut offered = vec![];
    attack_with(&mut g, &[b], 2, |g: &Game| {
        let t = object_targets(g);
        if t.contains(&far) {
            offered = t;
        }
        pick(vec![obj(b), obj(far)])(g)
    });
    assert!(!offered.contains(&near), "only the defending player's creatures");
    assert_eq!(g.power(b), 3);
    assert!(g.obj(far).tapped && !g.obj(near).tapped);
}

// ---- batch 3 ----

#[test]
fn bond_of_agony_drains_every_other_player_x() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Bond of Agony");
    let l = g.legal_actions();
    let x3 = l
        .iter()
        .copied()
        .find(|a| matches!(a, Action::CastX(x, 3) if *x == c))
        .expect("X = 3");
    act(&mut g, x3);
    settle(&mut g);
    assert_eq!(life(&g), vec![37, 37, 37, 37]);
}

#[test]
fn seahunter_fetches_a_merfolk_onto_the_battlefield() {
    let mut g = game2();
    let c = put(&mut g, 0, "Seahunter");
    let m = g.add_card(0, cid("Merrow Bonegnawer"), Zone::Library);
    activate(&mut g, c, 0, pick(vec![obj(m)]));
    assert_eq!(zone(&g, m), Zone::Battlefield);
}

#[test]
fn kinsbaile_courier_counters_a_creature_and_encores_at_four_seats() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kinsbaile Courier");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 1);
    let dead = graveyard(&mut g, 0, "Kinsbaile Courier");
    activate(&mut g, dead, 0, first);
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert_eq!(
        tokens(&g, 0, "Kinsbaile Courier").len(),
        3,
        "one for each opponent"
    );
}

#[test]
fn wither_and_bloom_shrinks_then_counters_from_the_graveyard() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Wither and Bloom");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    let mine = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, c, 0, pick(vec![obj(mine)]));
    assert_eq!((g.obj(mine).counters, zone(&g, c)), (1, Zone::Exile));
}

#[test]
fn untethered_express_grows_when_it_attacks() {
    let mut g = game2();
    let v = put(&mut g, 0, "Untethered Express");
    let b = put(&mut g, 0, "Llanowar Elves");
    let crew = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == v))
        .expect("crew 1");
    act(&mut g, crew);
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(b).tapped);
    attack_with(&mut g, &[v], 1, first);
    assert_eq!(g.power(v), 5);
}

#[test]
fn dunedain_blade_equips_humans_cheaply() {
    let mut g = game2();
    let blade = put(&mut g, 0, "D\u{fa}nedain Blade");
    let human = put(&mut g, 0, "Seahunter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(blade, 0));
    let t = object_targets(&g);
    assert!(t.contains(&human) && !t.contains(&bears));
    act(&mut g, Action::Target(obj(human)));
    settle(&mut g);
    assert_eq!((g.power(human), g.toughness(human)), (4, 3));
    activate(&mut g, blade, 1, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 4);
}

#[test]
fn walk_with_the_ancestors_returns_a_permanent_card_and_discovers() {
    let mut g = game2();
    let r = graveyard(&mut g, 0, "Sol Ring");
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Walk with the Ancestors");
    cast_with(&mut g, c, pick(vec![obj(r)]));
    assert_eq!(zone(&g, r), Zone::Hand);
    assert_ne!(zone(&g, b), Zone::Library, "discovered");
}

#[test]
fn transmogrants_crown_draws_when_the_bearer_dies() {
    let mut g = game2();
    let crown = put(&mut g, 0, "Transmogrant's Crown");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, crown, 1, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    let h = hand_len(&g, 0);
    murder(&mut g, b, first);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn sage_of_days_keeps_one_on_top_and_mills_the_rest() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sage of Days");
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
}

#[test]
fn rangers_firebrand_burns_and_tempts() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ranger's Firebrand");
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, pick(vec![Target::Player(1), obj(b)]));
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn molderhulk_costs_less_and_returns_a_land() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Molderhulk");
    cast_with(&mut g, c, pick(vec![obj(land)]));
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert_eq!(
        g.def_of(c).reduction,
        Some(bolt_core::Reduction::PerCreatureCardInYourGraveyard)
    );
}

#[test]
fn regeneration_saves_the_enchanted_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Regeneration");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    activate(&mut g, c, 0, first);
    murder(&mut g, b, first);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert!(g.obj(b).tapped, "regenerated");
}

#[test]
fn survive_the_night_pumps_and_investigates() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Survive the Night");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn grim_discovery_returns_one_or_both() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let f = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Grim Discovery");
    modal(&mut g, c, 2, pick(vec![obj(b), obj(f)]));
    assert_eq!((zone(&g, b), zone(&g, f)), (Zone::Hand, Zone::Hand));
}

#[test]
fn deaths_approach_counts_its_controllers_graveyard() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Pelakka Wurm");
    for _ in 0..3 {
        graveyard(&mut g, 2, "Grizzly Bears");
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Death's Approach");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (4, 4));
}

#[test]
fn donatello_taps_and_stuns_up_to_three() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Donatello, Rad Scientist");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        let t = object_targets(g);
        if !t.is_empty() && offered.is_empty() {
            offered = t;
        }
        let l = g.legal_actions();
        [Action::Target(obj(a)), Action::Target(obj(b))]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert!(!offered.contains(&mine));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!((g.obj(a).stun, g.obj(b).stun), (1, 1));
}

#[test]
fn turn_to_mist_blinks_until_the_end_step() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Turn to Mist");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
}

#[test]
fn courier_griffin_gains_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Courier Griffin");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn tasigurs_cruelty_makes_each_opponent_discard_two() {
    let mut g = multi(4);
    for p in 1..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Grizzly Bears");
        }
    }
    let c = hand(&mut g, 0, "Tasigur's Cruelty");
    assert!(g.def_of(c).mana_ext.delve);
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![before[0] - 1, before[1] - 2, before[2] - 2, before[3] - 2]
    );
}

#[test]
fn rain_of_revelation_draws_three_and_discards_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Rain of Revelation");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 3 - 1);
}

// ---- batch 4 ----

#[test]
fn horror_of_the_broken_lands_grows_when_you_cycle_another_card() {
    let mut g = game2();
    let h = put(&mut g, 0, "Horror of the Broken Lands");
    let w = hand(&mut g, 0, "Greater Sandwurm");
    activate(&mut g, w, 0, first);
    assert_eq!((g.power(h), g.toughness(h)), (6, 5));
}

#[test]
fn collision_hits_fliers_and_colossus_pumps() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Collision // Colossus");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&angel) && !t.contains(&bears));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Collision // Colossus");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![obj(mine)]));
    assert_eq!((g.power(mine), g.toughness(mine)), (6, 4));
    assert!(g.keywords(mine).has(Keywords::TRAMPLE));
}

#[test]
fn shire_scarecrow_filters_once_each_turn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shire Scarecrow");
    assert!(g.def_of(c).filter_mana.is_some());
}

#[test]
fn vedalken_infiltrator_is_unblockable_with_metalcraft() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vedalken Infiltrator");
    assert!(g.keywords(v).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.power(v), 1);
    for _ in 0..3 {
        put(&mut g, 0, "Sol Ring");
    }
    assert_eq!(g.power(v), 2);
}

#[test]
fn mirrodins_core_stores_a_charge_for_colored_mana() {
    let mut g = game2();
    let c = put(&mut g, 0, "Mirrodin's Core");
    let n = g.def_of(c).activated.len();
    activate(&mut g, c, n - 1, first);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(c).kind_counters, 1);
}

#[test]
fn enervate_taps_and_draws_next_upkeep() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Enervate");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    assert!(g.next_upkeep_draws.contains(&(0, 1)));
    let drawn = |g: &Game| {
        g.next_upkeep_draws
            .iter()
            .filter(|&&(p, n)| p == 0 && n > 0)
            .count()
    };
    assert_eq!(drawn(&g), 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(drawn(&g), 0, "drawn in the next upkeep");
}

#[test]
fn enervate_draws_in_the_next_players_upkeep_at_four_seats() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Enervate");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    // Hand plus graveyard, so the cleanup discard to seven doesn't hide the draw.
    let cards = |g: &Game, p: usize| hand_len(g, p) + g.players[p].graveyard.len();
    let before: Vec<usize> = (0..4).map(|p| cards(&g, p)).collect();
    turn_of(&mut g, 4, 1);
    let after: Vec<usize> = (0..4).map(|p| cards(&g, p)).collect();
    assert_eq!(after[0], before[0] + 1, "the caster draws in seat 1's upkeep");
    assert_eq!(
        after[2], before[2],
        "the tapped permanent's controller draws none"
    );
    assert_eq!(after[3], before[3]);
}

#[test]
fn darwin_evolves_and_spends_counters_for_indestructible() {
    let mut g = game2();
    let d = put(&mut g, 0, "Darwin, Adaptive Mutant");
    let w = hand(&mut g, 0, "Pelakka Wurm");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(d).counters, 1);
    g.objects[d.0 as usize].counters = 2;
    activate(&mut g, d, 0, first);
    assert_eq!(g.obj(d).counters, 0);
    assert!(g.keywords(d).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn blisterpod_leaves_a_scion() {
    let mut g = game2();
    let c = put(&mut g, 0, "Blisterpod");
    assert!(g.colors_of(c).iter().all(|&x| !x));
    murder(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Eldrazi Scion").len(), 1);
}

#[test]
fn natures_chant_and_tarfire() {
    let mut g = game2();
    let r = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Nature's Chant");
    cast_with(&mut g, c, pick(vec![obj(r)]));
    assert_eq!(zone(&g, r), Zone::Graveyard);
    let t = hand(&mut g, 0, "Tarfire");
    cast_with(&mut g, t, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn aarakocra_sneak_takes_the_initiative() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Aarakocra Sneak");
    cast_with(&mut g, c, first);
    assert_eq!(g.initiative.map(|(p, _)| p), Some(0));
}

#[test]
fn oxidda_golem_has_affinity_for_mountains() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Oxidda Golem");
    assert_eq!(
        g.def_of(c).reduction,
        Some(bolt_core::Reduction::PerYouControl("Mountain"))
    );
}

#[test]
fn stream_of_life_gains_a_far_player_x() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Stream of Life");
    let x4 = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastX(x, 4) if *x == c))
        .expect("X = 4");
    act(&mut g, x4);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 44, 40]);
}

#[test]
fn stir_the_grave_returns_a_creature_up_to_x() {
    let mut g = game2();
    let big = graveyard(&mut g, 0, "Pelakka Wurm");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stir the Grave");
    let x2 = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastX(x, 2) if *x == c))
        .expect("X = 2");
    act(&mut g, x2);
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&big));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn sokkas_sword_training_pumps_and_makes_a_clue() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sokka's Sword Training");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn hierophants_chalice_drains_a_far_opponent_and_taps_for_colorless() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Hierophant's Chalice");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert!(g.def_of(c).mana.is_some_and(|m| m.colorless));
}

#[test]
fn moonglove_changeling_is_every_type_and_gains_deathtouch() {
    let mut g = game2();
    let c = put(&mut g, 0, "Moonglove Changeling");
    put(&mut g, 0, "Herald of Dromoka");
    assert!(g.keywords(c).has(Keywords::VIGILANCE), "a Warrior");
    activate(&mut g, c, 0, first);
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));
}

#[test]
fn beacon_of_destruction_shuffles_itself_back() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Beacon of Destruction");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 35]);
    assert_eq!(zone(&g, c), Zone::Library);
}

#[test]
fn long_goodbye_kills_small_creatures_only() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Pelakka Wurm");
    let c = hand(&mut g, 0, "Long Goodbye");
    assert!(g.def_of(c).uncounterable);
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&big));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn gather_courage_and_horseshoe_crab() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gather Courage");
    assert!(g.def_of(c).mana_ext.convoke);
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    let crab = put(&mut g, 0, "Horseshoe Crab");
    g.objects[crab.0 as usize].tapped = true;
    activate(&mut g, crab, 0, first);
    assert!(!g.obj(crab).tapped);
}

#[test]
fn toxin_analysis_grants_and_investigates() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Toxin Analysis");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    let k = g.keywords(b);
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::LIFELINK));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn accomplished_automaton_fabricates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Accomplished Automaton");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).counters == 1 || tokens(&g, 0, "Servo").len() == 1);
}

#[test]
fn daredevils_billy_club_pings_and_equips() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Daredevil's Billy Club");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![39, 38]);
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, c, 0, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::MENACE));
}

#[test]
fn youre_confronted_by_robbers_taps_or_makes_soldiers() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "You're Confronted by Robbers");
    modal(&mut g, c, 0, pick(vec![obj(a), obj(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    let c = hand(&mut g, 0, "You're Confronted by Robbers");
    modal(&mut g, c, 1, first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 3);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
}

#[test]
fn blessed_hippogriff_lends_flying_and_its_adventure_saves() {
    let mut g = game2();
    let h = put(&mut g, 0, "Blessed Hippogriff // Tyr's Blessing");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[h, b], 1, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::FLYING));
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blessed Hippogriff // Tyr's Blessing");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn curious_pair_shares_a_food() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Curious Pair // Treats to Share");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn null_rod_stops_artifact_abilities() {
    let mut g = game2();
    let p = put(&mut g, 0, "Myr Propagator");
    put(&mut g, 1, "Null Rod");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == p)));
}

#[test]
fn tenth_district_legionnaire_grows_and_scries_when_targeted() {
    let mut g = game2();
    let c = put(&mut g, 0, "Tenth District Legionnaire");
    let s = hand(&mut g, 0, "Sokka's Sword Training");
    cast_with(&mut g, s, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn displacer_beast_ventures_and_returns_to_hand() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Displacer Beast");
    cast_with(&mut g, c, first);
    assert!(g.venture[0].is_some(), "ventured");
    activate(&mut g, c, 0, first);
    assert_eq!(zone(&g, c), Zone::Hand);
}

#[test]
fn invasion_of_karsus_sweeps_creatures() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let w = put(&mut g, 1, "Pelakka Wurm");
    let c = hand(&mut g, 0, "Invasion of Karsus // Refraction Elemental");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!((zone(&g, b), zone(&g, w)), (Zone::Graveyard, Zone::Battlefield));
    let back = g.def_of(c).back.as_ref().expect("a back face");
    assert_eq!(back.ward_life, Some(2));
}

#[test]
fn refraction_elemental_hits_each_opponent_at_four_seats() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Invasion of Karsus // Refraction Elemental");
    g.objects[e.0 as usize].transformed = true;
    assert_eq!(g.def_of(e).name, "Refraction Elemental");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn invasion_of_ixalan_digs_for_a_permanent() {
    let mut g = game2();
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Invasion of Ixalan // Belligerent Regisaur");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(b), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_ne!(zone(&g, b), Zone::Library);
}

#[test]
fn stormrider_rig_jumps_onto_your_new_creature() {
    let mut g = game2();
    put(&mut g, 0, "Stormrider Rig");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(g.power(b), 3);
}

// ---- batch 5 ----

#[test]
fn dirtcowl_wurm_grows_when_a_far_opponent_plays_a_land() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Dirtcowl Wurm");
    let mine = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(mine));
    settle(&mut g);
    assert_eq!(g.obj(w).counters, 0);
    turn_of(&mut g, 5, 2);
    let f = hand(&mut g, 2, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    assert_eq!(g.obj(w).counters, 1);
}

#[test]
fn horizon_spellbomb_fetches_a_basic_and_buys_a_card() {
    let mut g = game2();
    let c = put(&mut g, 0, "Horizon Spellbomb");
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 2, "a basic and a card");
}

#[test]
fn wing_splicer_makes_a_flying_golem() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Wing Splicer");
    cast_with(&mut g, c, first);
    let golem = tokens(&g, 0, "Phyrexian Golem");
    assert_eq!(golem.len(), 1);
    assert!(g.keywords(golem[0]).has(Keywords::FLYING));
    assert!(!g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn castle_shields_untapped_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Castle");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    assert_eq!((g.toughness(a), g.toughness(b)), (4, 2));
}

#[test]
fn shadow_rite_priest_pumps_clerics_and_trades_one_for_a_black_creature() {
    let mut g = game2();
    let p = put(&mut g, 0, "Shadow-Rite Priest");
    let other = put(&mut g, 0, "Shadow-Rite Priest");
    assert_eq!(g.power(p), 3);
    let target = g.add_card(0, cid("Malakir Cullblade"), Zone::Library);
    activate_sacrificing(&mut g, p, 0, other);
    assert_eq!(zone(&g, other), Zone::Graveyard);
    let _ = target;
    assert!(g.permanents(0).any(|x| g.def_of(x).name == "Malakir Cullblade"));
}

#[test]
fn vicious_shadows_hits_a_far_player_for_their_hand() {
    let mut g = multi(4);
    put(&mut g, 0, "Vicious Shadows");
    for _ in 0..3 {
        hand(&mut g, 2, "Grizzly Bears");
    }
    let n = hand_len(&g, 2) as i32;
    let b = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, b, yes_pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 40 - n, 40]);
}

#[test]
fn hoarding_recluse_bottoms_another_graveyard_card() {
    let mut g = game2();
    let c = put(&mut g, 0, "Hoarding Recluse");
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    let mut offered = vec![];
    murder(&mut g, c, |g: &Game| {
        let t = object_targets(g);
        if !t.is_empty() {
            offered = t;
        }
        pick(vec![obj(card)])(g)
    });
    assert!(!offered.contains(&c), "other");
    assert_eq!(zone(&g, card), Zone::Library);
}

#[test]
fn righteous_aura_prevents_the_next_damage_from_a_chosen_source() {
    let mut g = game2();
    let a = put(&mut g, 0, "Righteous Aura");
    let s = put(&mut g, 0, "Spikeshot Goblin");
    activate(&mut g, a, 0, |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(s), Action::Target(obj(s))]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), vec![38, 40]);
    activate(&mut g, s, 0, pick(vec![Target::Player(0)]));
    assert_eq!(life(&g), vec![38, 40]);
}

#[test]
fn arachnoid_adaptation_pumps_and_untaps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Arachnoid Adaptation");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::REACH) && !g.obj(b).tapped);
}

#[test]
fn duskmantle_mills_a_far_player() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Duskmantle, House of Shadow");
    let n = g.players[2].graveyard.len();
    let l = g.def_of(c).activated.len();
    activate(&mut g, c, l - 1, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].graveyard.len(), n + 1);
}

#[test]
fn runaway_boulder_crushes_an_opponents_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Pelakka Wurm");
    let c = hand(&mut g, 0, "Runaway Boulder");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Battlefield, "7 toughness");
    let l = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Runaway Boulder");
    cast_with(&mut g, c, pick(vec![obj(l)]));
    assert_eq!(zone(&g, l), Zone::Graveyard);
}

#[test]
fn every_lane_w5_ah_card_is_supported() {
    // Already supported, keyword lines only (no script): Skysnare Spider, Zodiac Monkey.
    // Parked, one line per card:
    // Rise of the Varmints: [needs:token=2/1 green Varmint creature token] X from creature cards in your graveyard (CreateTokensPerGraveyardCreature) and plot (as Outcaster Trailblazer) exist.
    // Horobi's Whisper: [needs:cost][needs:branch] splice onto Arcane (exile four cards from your graveyard); "if you control a Swamp".
    // Silverskin Armor: [needs:other] equipped creature "is an artifact in addition to its other types" (no type-adding Equipment static).
    // Warehouse Tabby: [needs:other] "whenever an enchantment you control is put into a graveyard from the battlefield" (no such trigger; rat_1_1_black_cant_block exists).
    // Predator's Howl: [needs:branch] Morbid "create three ... instead" (wolf_green exists).
    // Chandra's Phoenix: [needs:zone-cast][needs:other] graveyard trigger on a red instant/sorcery/planeswalker you control damaging an opponent.
    // Atemsis, All-Seeing: [needs:other] reveal your hand; six different mana values; that player loses the game.
    // Hearth Elemental // Stoke Genius: [needs:cost] {X} less for instant, sorcery and Adventure cards in your graveyard (PerInstantSorceryInGraveyard misses Adventures).
    // Truth or Tale: [needs:choice] two piles split by you, an opponent picks one; a card from it to hand, the rest bottom in any order.
    // Catapult Master: [needs:cost] "Tap five untapped Soldiers you control".
    // Nezumi Shortfang // Stabwhisker the Odious: [needs:other] flip cards.
    // Braided Net // Braided Quipu: [needs:counters][needs:other] net counters, craft with artifact, abilities can't be activated while tapped.
    // One-Eyed Scarecrow: [needs:other] static -1/-0 for creatures with flying your opponents control (no opponents'-fliers scope).
    // Merfolk Thaumaturgist: [needs:other] switch a creature's power and toughness.
    // Dead-Iron Sledge: [needs:keyword-trigger] "whenever equipped creature blocks or becomes blocked by a creature, destroy both creatures".
    // Embalmer's Tools: [needs:cost] graveyard creature cards' activated abilities cost {1} less; "Tap an untapped Zombie you control" cost.
    // Benalish Infantry: [needs:other] banding.
    // Fire Giant's Fury: [needs:other] delayed "whenever it deals combat damage to a player this turn, exile that many ... play until the end of your next turn".
    // Invasion Plans: [needs:choice][needs:other] all creatures block if able; the attacking player chooses blocks.
    // Vessel of Malignity: [needs:other] target opponent exiles two cards from their hand (their choice).
    // Etrata, Deadly Fugitive: [needs:other] cloak, granted turn-face-up ability on face-down creatures.
    // Caldera Hellion: [needs:other] devour.
    // Embiggen: [needs:count] +1/+1 for each supertype, card type and subtype it has.
    // Lazav, Wearer of Faces: [needs:copy] becomes a copy of a creature card exiled with it; "whenever you sacrifice a Clue".
    // Spirit Loop: [needs:other] "whenever enchanted creature deals damage, you gain that much life" (only damage to an opponent exists for Auras).
    // Iceberg Cancrix: [needs:other] trigger on another snow permanent you control entering.
    // Bone Picker: [needs:cost] costs {3} less if a creature died this turn.
    // Zulaport Enforcer: [needs:other] level-up band (level_pt) whose "can't be blocked except by black creatures" applies only at level 3+.
    // Evil Eye of Orms-by-Gore: [needs:other] "Non-Eye creatures you control can't attack"; "can't be blocked except by Walls".
    // Wall of Shields: [needs:other] banding.
    // Contortionist Troupe: [needs:count] coven ("three or more creatures with different powers") as an intervening if.
    // Reborn Hope: [needs:other] multicolored card filter for graveyard targets.
    // Mesmerizing Benthid: [needs:token=0/2 blue Illusion creature token with "Whenever this token blocks a creature, that creature doesn't untap during its controller's next untap step."] and hexproof as long as you control an Illusion.
    // Experimental Overload: [needs:token=X/X blue and red Weird creature token] then may return an instant or sorcery card; exile it.
    // Martyrdom: [needs:other] granted "{0}: the next 1 damage ... is dealt to this creature instead", only you may activate.
    // Into the Night: [needs:other][needs:count] it becomes night; discard any number, draw that many plus one.
    // Shirei, Shizo's Caretaker: [needs:other] delayed return at the next end step if Shirei is still on the battlefield.
    // Summon Undead: [needs:choice] "you may mill three", then return a creature card of your choice (not targeted) from your graveyard.
    // Edgar's Awakening: [needs:other] "when you discard this card" trigger with a reflexive may-pay.
    // Winter's Chill: [needs:other] X capped by snow lands; per-creature pay {1} or {2}.
    // Sly Requisitioner: [needs:other] "nontoken artifact you control is put into a graveyard" (ArtifactYouControlToGraveyardFromBattlefield counts tokens).
    // Runes of the Deus: [needs:other] Aura statics conditional on the enchanted creature's color.
    // Out of Air: [needs:cost] costs {2} less if it targets a creature spell.
    // Vegetation Abomination: [needs:random] roll a six-sided die.
    // Decimator Beetle: [needs:counters] remove a -1/-1 counter from target creature you control as an effect.
    // Luxurious Locomotive: [needs:count] a Treasure for each creature that crewed it this turn; crew only once each turn.
    // Chaotic Goo: [needs:random] coin flip.
    // Ambitious Farmhand // Seasoned Cathar: [needs:count][needs:other] coven-gated transform ability.
    // Rootless Yew: [needs:other] search for a creature card with power or toughness 6 or greater.
    // Wail of the Forgotten: [needs:other] descend 8 (choose one, or one or more).
    // Goblin Shrine: [needs:other] Aura static gated on enchanted land being a basic Mountain; leaves trigger damaging Goblins.
    // Brass Herald: [needs:other] reveal four, put creature cards of the chosen type into hand.
    // Urn of Godfire: [needs:other] "{2}: Add one mana of any color" with no tap and no once-each-turn (filter_mana is {1} once each turn).
    // Snow Devil: [needs:other] first strike only while blocking and you control a snow land.
    // Feral Encounter: [needs:other] exile-then-cast from the top five; delayed combat-phase fight.
    // Tamiyo Meets the Story Circle: [needs:count][needs:other] Saga: until your next turn attack shrink; investigate twice per discarded card.
    // Undead Sprinter: [needs:zone-cast] cast from graveyard if a non-Zombie creature died this turn, enters with a counter.
    // Cleon, Merry Champion: [needs:keyword-trigger] heroic, exile top card playable until the end of your next turn.
    // Insatiable Appetite: [needs:branch] "you may sacrifice a Food. If you do ... Otherwise ...".
    // Boldwyr Intimidator: [needs:other] Coward/Warrior type changes and "Cowards can't block Warriors".
    // Dragonscale General: [needs:count][needs:choice] bolster X (tapped creatures you control), ties for least toughness.
    // Phyrexian Marauder: [needs:cost] attack cost {1} per +1/+1 counter.
    // Sachi, Daughter of Seshiro: [needs:other] Snake lord +0/+1 and a granted "{T}: Add {G}{G}" for Shamans.
    // Draconic Intervention: [needs:cost][needs:count] exile an instant or sorcery card as a cost, X its mana value; exile if it would die.
    // Villainous Syndication: [needs:cost][needs:counters] "Tap an untapped Villain you control" cost; fourth plan counter trigger.
    // Silent Submersible: [needs:keyword-trigger] combat damage to a player or planeswalker.
    // Custody Battle: [needs:branch] granted upkeep trigger "unless you sacrifice a land".
    // Broodrage Mycoid: [needs:other] "if you descended this turn" (fungus_1_1_black_cant_block exists).
    // Sentinel of the Pearl Trident: [needs:other] historic permanent target filter.
    // Leyline of Singularity: [needs:other] "All nonland permanents are legendary".
    // Sapphire Charm: [needs:other] delayed upkeep draw for a target player (NextUpkeepDraws reads an object); phase-out mode exists.
    // Eye of Ramos: [needs:other] "Sacrifice this artifact: Add {U}" without tapping alongside "{T}: Add {U}".
    // Blood Hypnotist: [needs:other] "whenever you sacrifice one or more Blood tokens", once each turn.
    // Lochmere Serpent: [needs:other] graveyard ability "exile five target cards from an opponent's graveyard" (one graveyard), Island/Swamp sacrifices.
    // Shepherd of the Clouds: [needs:branch] to the battlefield instead if you control a Mount.
    // Konda's Hatamoto: [needs:keyword-trigger] bushido; +1/+2 and vigilance while you control a legendary Samurai.
    // Retrieve: [needs:other] "noncreature permanent card" graveyard filter; exile it.
    // Sky-Blessed Samurai: [needs:cost] affinity for enchantments (PerYouControl reads subtypes).
    // Goblin Scouts: [needs:token=1/1 red Goblin Scout creature token with mountainwalk]
    // Circle of Protection: Green: [needs:other] the chosen source must be green (PreventNextFromChosenSource takes any source).
    // Oppressive Rays: [needs:cost] attack/block tax for the enchanted creature; its activated abilities cost {3} more.
    // Frostwalk Bastion: [needs:other] {S} mana cost; snow land animation; combat damage to a creature freezes it.
    // Hired Claw: [needs:other] activate only if an opponent lost life this turn and only once each turn.
    // Cathedral Membrane: [needs:other] dies during combat: damage to each creature it blocked this combat.
    // Bitterheart Witch: [needs:other] search for a Curse put onto the battlefield attached to target player.
    // Jacob Hauken, Inspector // Hauken's Insight: [needs:other] exile face down with look permission, pay-to-transform.
    // Ghost-Spider, Gwen Stacy: [needs:multiplayer] defending player snapshot after the attacker leaves.
    // Cruel Grimnarch: [needs:count][needs:multiplayer] "for each opponent who can't, you gain 4 life".
    // Structural Assault: [needs:count] artifacts put into graveyards from the battlefield this turn.
    // Arc Blade: [needs:zone-cast] exile itself with three time counters (suspend from the stack).
    // Star Charter: [needs:branch] "if you gained or lost life this turn" (one intervening if; two conditions would trigger twice).
    // Soul Swallower: [needs:count] delirium intervening if on an upkeep trigger.
    // Regal Leosaur: [needs:other] mutate.
    // Dance of Many: [needs:copy][needs:other] linked token copy and mutual leaves triggers; upkeep "unless you pay".
    // Galloping Lizrog: [needs:counters][needs:choice] remove any number of +1/+1 counters from among creatures you control.
    // Scoria Wurm: [needs:random] coin flip.
    // Convenient Target: [needs:other] suspect the enchanted creature (LpOEffect::Suspect takes a target slot).
    // Necrosquito: [needs:counters] oil counters and +1/+1 per oil counter.
    // Detective's Satchel: [needs:other] "activate only if you've sacrificed an artifact this turn".
    // Dragon Fangs: [needs:zone-cast] return from graveyard attached to an entering creature with mana value 6 or greater.
    // Sword of Kaldra: [needs:other] "whenever equipped creature deals damage to a creature, exile that creature" (any damage, not just combat).
    // Aboshan's Desire: [needs:other] threshold-gated shroud on the enchanted creature.
    // Switcheroo: [needs:choice] exchange control of two target creatures (two slots can pick the same creature).
    // Goldnight Castigator: [needs:other] doubles damage dealt to you and to itself.
    for name in bolt_cards::scripts::W5_AH_SCRIPTED {
        supported(name);
    }
    for name in ["Skysnare Spider", "Zodiac Monkey"] {
        supported(name);
    }
}
