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
fn ghost_spider_hits_the_far_player_she_attacks() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Ghost-Spider, Gwen Stacy");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[c, b], 2, first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn abyssal_gorestalker_makes_each_player_sacrifice_two() {
    let mut g = multi(3);
    for p in 0..3 {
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
    assert_eq!((creatures(0), creatures(1), creatures(2)), (2, 1, 1));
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

#[test]
fn every_lane_w5_ah_card_is_supported() {
    // Parked, one line per card:
    // PARKS-BEGIN
    // PARKS-END
    for name in bolt_cards::scripts::W5_AH_SCRIPTED {
        supported(name);
    }
}
