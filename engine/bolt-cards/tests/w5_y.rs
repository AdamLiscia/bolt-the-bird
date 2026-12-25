//! Cards push 5, lane Y: the cards scripted in src/scripts/w5_y.rs. Helpers from handoff/push4/test_helpers.rs.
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

#[test]
fn alms_of_the_vein_drains_a_non_adjacent_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Alms of the Vein");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
    assert!(g.def_of(c).mana_ext.madness.is_some());
}

#[test]
fn barrier_breach_exiles_up_to_three_enchantments() {
    let mut g = game2();
    let e: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Rhystic Study")).collect();
    let c = hand(&mut g, 0, "Barrier Breach");
    cast_with(&mut g, c, pick(e.iter().map(|&x| obj(x)).collect()));
    for x in e {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    // Cycling from the hand.
    let c = hand(&mut g, 0, "Barrier Breach");
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h));
}

#[test]
fn bone_to_ash_counters_a_creature_spell_and_draws() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Bone to Ash");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    let h = hand_len(&g, 0);
    settle(&mut g);
    assert_eq!((zone(&g, bears), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
}

#[test]
fn mobile_garrison_untaps_its_crew_when_it_attacks() {
    let mut g = game2();
    let v = put(&mut g, 0, "Mobile Garrison");
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    let crew = l
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == v))
        .expect("crew 2");
    act(&mut g, crew);
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(b).tapped);
    attack_with(&mut g, &[v], 1, pick(vec![obj(b)]));
    assert!(!g.obj(b).tapped);
}

#[test]
fn spinneret_sliver_gives_every_sliver_reach() {
    let mut g = game2();
    let c = put(&mut g, 0, "Spinneret Sliver");
    let theirs = put(&mut g, 1, "Predatory Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(c).has(Keywords::REACH) && g.keywords(theirs).has(Keywords::REACH));
    assert!(!g.keywords(bears).has(Keywords::REACH));
}

#[test]
fn smash_to_smithereens_hits_the_artifacts_controller() {
    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let c = hand(&mut g, 0, "Smash to Smithereens");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn raise_dead_returns_a_creature_card() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Raise Dead");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
}

#[test]
fn terror_skips_black_and_artifact_creatures() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let black = put(&mut g, 1, "Gurmag Swiftwing");
    let art = put(&mut g, 1, "Swooping Lookout");
    let c = hand(&mut g, 0, "Terror");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&black) && !t.contains(&art));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

// ---- batch 2 ----

#[test]
fn boon_bringer_valkyrie_backs_up_another_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boon-Bringer Valkyrie");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    let k = g.keywords(b);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::LIFELINK));
}

#[test]
fn eyes_in_the_skies_makes_a_bird_then_populates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eyes in the Skies");
    cast_with(&mut g, c, first);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 2);
    assert!(g.keywords(birds[1]).has(Keywords::FLYING));
}

#[test]
fn wrangle_and_threaten_borrow_a_creature() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossus of Akros");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Wrangle");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&big), "power 4 or less");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped && g.keywords(b).has(Keywords::HASTE));
    let c = hand(&mut g, 0, "Threaten");
    cast_with(&mut g, c, pick(vec![obj(big)]));
    assert_eq!(g.obj(big).controller, 0);
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(b).controller, g.obj(big).controller), (1, 1));
}

#[test]
fn impede_momentum_taps_and_stuns_three_times() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Impede Momentum");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).stun, 3);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(b).tapped);
}

#[test]
fn unlikely_aid_pumps_and_makes_indestructible() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Unlikely Aid");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn slavering_branchsnapper_forestcycles() {
    let mut g = game2();
    let f = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Slavering Branchsnapper");
    activate(&mut g, c, 0, first);
    assert_eq!((zone(&g, c), zone(&g, f)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn boomerang_pings_each_opponent_when_he_attacks() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Boomerang, Blade Flinger");
    attack_with(&mut g, &[c], 2, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn githzerai_monk_taps_only_creatures_you_dont_control() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Githzerai Monk");
    cast_with(&mut g, c, first);
    assert!(!g.obj(mine).tapped && !g.obj(c).tapped);
    assert!(theirs.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn scroll_thief_draws_on_combat_damage_to_a_far_opponent() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Scroll Thief");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[c], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn vampires_kiss_drains_a_far_player_and_makes_blood() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Vampire's Kiss");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2);
}

#[test]
fn raking_claws_grants_double_strike() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Raking Claws");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn pyroclasm_deals_two_to_each_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Pyroclasm");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, b), zone(&g, mine)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(zone(&g, angel), Zone::Battlefield);
}

#[test]
fn wilt_destroys_an_artifact_and_cycles() {
    let mut g = game2();
    let r = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Wilt");
    cast_with(&mut g, c, pick(vec![obj(r)]));
    assert_eq!(zone(&g, r), Zone::Graveyard);
    let c = hand(&mut g, 0, "Wilt");
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!(hand_len(&g, 0), h);
}

// ---- batch 3 ----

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

#[test]
fn rosnakht_battle_cries_and_makes_kobolds_when_targeted() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rosnakht, Heir of Rohgahh");
    let b = put(&mut g, 0, "Grizzly Bears");
    let aid = hand(&mut g, 0, "Unlikely Aid");
    cast_with(&mut g, aid, pick(vec![obj(r)]));
    let k = tokens(&g, 0, "Kobolds of Kher Keep");
    assert_eq!(k.len(), 1);
    assert_eq!(
        (g.power(k[0]), g.toughness(k[0]), g.def_of(k[0]).colors[3]),
        (0, 1, true)
    );
    attack_with(&mut g, &[r, b], 1, first);
    assert_eq!((g.power(b), g.power(r)), (3, 2));
}

#[test]
fn dross_hopper_sacrifices_for_flying() {
    let mut g = game2();
    let h = put(&mut g, 0, "Dross Hopper");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate_sacrificing(&mut g, h, 0, b);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert!(g.keywords(h).has(Keywords::FLYING));
}

#[test]
fn leeching_sliver_drains_the_defending_player_only() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Leeching Sliver");
    let other = put(&mut g, 0, "Spinneret Sliver");
    attack_with(&mut g, &[l, other], 2, first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn feed_the_cauldron_makes_food_only_on_your_turn() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Feed the Cauldron");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&big), "mana value 3 or less");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!((zone(&g, b), tokens(&g, 0, "Food").len()), (Zone::Graveyard, 1));
    let b = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    let c = hand(&mut g, 0, "Feed the Cauldron");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((zone(&g, b), tokens(&g, 0, "Food").len()), (Zone::Graveyard, 1));
}

#[test]
fn fight_as_one_buffs_a_human_and_a_non_human() {
    let mut g = game2();
    let h = put(&mut g, 0, "Beloved Princess");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fight as One");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![h], "Human only");
    let mut g = game2();
    let h = put(&mut g, 0, "Beloved Princess");
    let b2 = put(&mut g, 0, "Grizzly Bears");
    let _ = b;
    let c = hand(&mut g, 0, "Fight as One");
    modal(&mut g, c, 2, first);
    for x in [h, b2] {
        assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE));
    }
    assert_eq!((g.power(h), g.power(b2)), (2, 3));
}

#[test]
fn clear_shot_pumps_then_bites() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Clear Shot");
    cast_with(&mut g, c, pick(vec![obj(mine), obj(angel)]));
    assert_eq!(g.power(mine), 3);
    assert_eq!(g.obj(angel).damage, 3);
}

#[test]
fn arni_slays_the_troll_fights_grows_and_gains() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Arni Slays the Troll");
    cast_with(&mut g, c, pick(vec![obj(angel), obj(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(angel), 6);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.players[0].life, 46);
}

#[test]
fn head_of_the_homestead_makes_two_rabbits() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Head of the Homestead");
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Rabbit");
    assert_eq!(r.len(), 2);
    assert!(g.def_of(r[0]).colors[0]);
}

#[test]
fn soulreaper_of_mogis_sacrifices_to_draw() {
    let mut g = game2();
    let s = put(&mut g, 0, "Soulreaper of Mogis");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    activate_sacrificing(&mut g, s, 0, b);
    assert_eq!((zone(&g, b), hand_len(&g, 0)), (Zone::Graveyard, h + 1));
}

// ---- batch 4 ----

#[test]
fn barricade_breaker_improvises_and_must_attack() {
    let g = game2();
    let d = &g.defs[cid("Barricade Breaker")];
    assert!(d.mana_ext.improvise && d.must_attack);
}

#[test]
fn svyelunite_temple_enters_tapped_and_sacrifices_for_two() {
    let mut g = game2();
    g.players[0].lands_played = 0;
    let c = hand(&mut g, 0, "Svyelunite Temple");
    act(&mut g, Action::PlayLand(c));
    assert!(g.obj(c).tapped);
    g.objects[c.0 as usize].tapped = false;
    activate(&mut g, c, 0, first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn gift_of_orzhova_grants_flying_and_lifelink() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gift of Orzhova");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::FLYING) && g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn warren_elder_pumps_your_team() {
    let mut g = game2();
    let e = put(&mut g, 0, "Warren Elder");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, e, 0, first);
    assert_eq!((g.power(e), g.power(b), g.power(theirs)), (3, 3, 2));
}

#[test]
fn arcbound_stinger_enters_with_a_counter_and_moves_it() {
    let mut g = game2();
    let l = put(&mut g, 0, "Swooping Lookout");
    let c = hand(&mut g, 0, "Arcbound Stinger");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(c), 1);
    murder(&mut g, c, |g: &Game| {
        let l2 = g.legal_actions();
        if l2.contains(&Action::Yes) {
            Action::Yes
        } else if l2.contains(&Action::Target(obj(l))) {
            Action::Target(obj(l))
        } else {
            l2[0]
        }
    });
    assert_eq!(g.power(l), 2);
}

#[test]
fn cloakwood_swarmkeeper_grows_once_per_batch_of_tokens() {
    let mut g = game2();
    let s = put(&mut g, 0, "Cloakwood Swarmkeeper");
    let c = hand(&mut g, 0, "Head of the Homestead");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(s), 2);
}

#[test]
fn tyrants_scorn_destroys_small_or_bounces() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Tyrant's Scorn");
    act(&mut g, Action::CastModal(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&angel));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let c = hand(&mut g, 0, "Tyrant's Scorn");
    modal(&mut g, c, 1, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Hand);
}

#[test]
fn puppeteer_may_tap_or_untap() {
    for answer in [Action::Yes, Action::No] {
        let mut g = game2();
        let p = put(&mut g, 0, "Puppeteer");
        let b = put(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Activate(p, 0));
        act(&mut g, Action::Target(obj(b)));
        run(&mut g, |g: &Game| {
            if g.legal_actions().contains(&answer) {
                answer
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(b).tapped, answer == Action::Yes);
    }
}

#[test]
fn dueling_rapier_attaches_as_it_enters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dueling Rapier");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
}

#[test]
fn downpour_taps_up_to_three() {
    let mut g = game2();
    let t: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Downpour");
    cast_with(&mut g, c, pick(t.iter().map(|&x| obj(x)).collect()));
    assert!(t.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn dies_drains_hit_each_opponent() {
    for (name, expect) in [
        ("Serrated Scorpion", vec![42, 38, 38, 38]),
        ("Symbiote Spawn", vec![42, 38, 38, 38]),
        ("Tattered Mummy", vec![40, 38, 38, 38]),
    ] {
        let mut g = multi(4);
        let c = put(&mut g, 0, name);
        murder(&mut g, c, first);
        assert_eq!(life(&g), expect, "{name}");
    }
}

#[test]
fn geist_of_the_archives_scries_in_your_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Geist of the Archives");
    for _ in 0..3 {
        g.add_card(0, cid("Island"), Zone::Library);
    }
    turn_of(&mut g, 4, 1);
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)) || g.turn == 6);
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
}

#[test]
fn madness_creatures_carry_their_madness_cost() {
    let g = game2();
    for name in ["Incorrigible Youths", "Weirded Vampire"] {
        assert!(g.defs[cid(name)].mana_ext.madness.is_some(), "{name}");
    }
}

#[test]
fn not_on_my_watch_exiles_an_attacker() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    let c = hand(&mut g, 0, "Not on My Watch");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&idle));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Exile);
}

#[test]
fn kor_celebrant_gains_for_itself_and_others() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Kor Celebrant");
    cast_with(&mut g, c, first);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].life, 42);
}

#[test]
fn battle_at_the_bridge_shrinks_and_gains_x() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Battle at the Bridge");
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.players[0].life, 42);
}

// ---- batch 5 ----

#[test]
fn frantic_strength_and_a_tale_for_the_ages_pump_enchanted_creatures() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Frantic Strength");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    put(&mut g, 0, "A Tale for the Ages");
    assert_eq!((g.power(b), g.toughness(b), g.power(plain)), (6, 6, 2));
}

#[test]
fn light_the_way_grows_and_untaps_or_bounces_yours() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Light the Way");
    modal(&mut g, c, 0, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.obj(b).tapped), (3, false));
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Light the Way");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn junktroller_tucks_a_graveyard_card() {
    let mut g = game2();
    let j = put(&mut g, 0, "Junktroller");
    let b = graveyard(&mut g, 1, "Grizzly Bears");
    activate(&mut g, j, 0, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Library);
    assert_eq!(g.players[1].library.first().copied(), Some(b));
}

#[test]
fn aven_squire_exalts_a_lone_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Aven Squire");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 3);
}

#[test]
fn myr_moonvessel_adds_colorless_when_it_dies() {
    let mut g = game2();
    let m = put(&mut g, 0, "Myr Moonvessel");
    let before = g.players[0].pool.len();
    murder(&mut g, m, first);
    assert_eq!(g.players[0].pool.len(), before + 1);
}

#[test]
fn swarm_of_bloodflies_enters_with_two_and_grows_on_deaths() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Swarm of Bloodflies");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(c), 2);
    let b = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, b, first);
    assert_eq!(g.power(c), 3);
}

#[test]
fn captain_america_grows_another_attacker() {
    let mut g = game2();
    let c = put(&mut g, 0, "Captain America, Steve Rogers");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[c], 1, pick(vec![obj(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(c), 4);
}

#[test]
fn vipers_kiss_shrinks_and_stops_activations() {
    let mut g = game2();
    let p = put(&mut g, 0, "Puppeteer");
    put(&mut g, 1, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Activate(p, 0)));
    let c = hand(&mut g, 0, "Viper's Kiss");
    cast_with(&mut g, c, pick(vec![obj(p)]));
    assert_eq!((g.power(p), g.toughness(p)), (0, 1));
    assert!(!g.legal_actions().contains(&Action::Activate(p, 0)));
}

#[test]
fn runed_stalactite_pumps_the_equipped_creature() {
    let mut g = game2();
    let e = put(&mut g, 0, "Runed Stalactite");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, e, 0, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.defs[cid("Runed Stalactite")].attached_all_creature_types);
}

#[test]
fn tooth_of_chiss_goria_pumps_power() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tooth of Chiss-Goria");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, t, 0, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.def_of(t).reduction.is_some());
}

#[test]
fn aang_and_katara_count_tapped_artifacts_and_creatures() {
    let mut g = game2();
    for name in ["Grizzly Bears", "Grizzly Bears", "Sol Ring"] {
        let x = put(&mut g, 0, name);
        g.objects[x.0 as usize].tapped = true;
    }
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Aang and Katara");
    cast_with(&mut g, c, first);
    let allies = tokens(&g, 0, "Ally");
    assert_eq!(allies.len(), 3);
    assert!(g.def_of(allies[0]).colors[0]);
}

#[test]
fn spitemare_returns_the_damage() {
    let mut g = game2();
    let m = put(&mut g, 0, "Spitemare");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(m)));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn robe_of_mirrors_grants_shroud() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Robe of Mirrors");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::SHROUD));
}

#[test]
fn kamahl_animates_a_land_and_overruns() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kamahl, Fist of Krosa");
    let b = put(&mut g, 0, "Grizzly Bears");
    let land = g.permanents(1).find(|&x| g.types_of(x).land).unwrap();
    activate(&mut g, k, 0, pick(vec![obj(land)]));
    assert!(g.types_of(land).creature && g.types_of(land).land);
    assert_eq!((g.power(land), g.toughness(land)), (1, 1));
    activate(&mut g, k, 1, first);
    assert_eq!((g.power(b), g.toughness(b), g.power(land)), (5, 5, 1));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn striped_riverwinder_cycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Striped Riverwinder");
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h));
}

#[test]
fn ultimo_makes_each_opponent_sacrifice() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Ultimo, Civilization's End");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    // From the hand.
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Ultimo, Civilization's End");
    activate(&mut g, c, 0, first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
}

#[test]
fn runed_servitor_makes_each_player_draw() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Runed Servitor");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    murder(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    // Murder came and went from seat 0's hand, so every seat is up exactly one.
    let plus_one: Vec<usize> = before.iter().map(|n| n + 1).collect();
    assert_eq!(after, plus_one);
}

#[test]
fn vendetta_costs_the_creatures_toughness() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let black = put(&mut g, 1, "Gurmag Swiftwing");
    let c = hand(&mut g, 0, "Vendetta");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&black));
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!((zone(&g, a), g.players[0].life), (Zone::Graveyard, 36));
}

#[test]
fn inkrise_infiltrator_pumps_itself() {
    let mut g = game2();
    let c = put(&mut g, 0, "Inkrise Infiltrator");
    activate(&mut g, c, 0, first);
    assert_eq!((g.power(c), g.toughness(c)), (3, 4));
}

#[test]
fn every_lane_w5_y_card_is_supported() {
    // Already supported, keyword lines or vanilla (no script): Crookshank Kobolds, Gurmag Swiftwing,
    // Sporecap Spider, Angelic Wall, Crimson Kobolds, Swooping Lookout.
    // Parked, one line per card:
    // Fearless Liberator: [needs:other][needs:token=2/1 red Dwarf Berserker creature token] boast (activate only if it attacked this turn and only once each turn).
    // Volcanic Spite: [needs:branch] "you may put a card from your hand on the bottom of your library. If you do, draw a card."
    // Lotus Blossom: [needs:counters] petal counters; X mana of one color per counter.
    // Rilsa Rael, Kingpin: [needs:branch] the attack trigger's extra +5/+0, first strike and menace only if you've completed a dungeon (effect-level condition on a trigger).
    // Profane Memento: [needs:other] trigger on a creature card put into an opponent's graveyard from anywhere.
    // Snarespinner: [needs:keyword-trigger] "blocks a creature with flying".
    // Farmstead Gleaner: [needs:cost] {Q} (untap symbol).
    // Mire Blight: [needs:other] "when enchanted creature is dealt damage" alone (AttachedTapped{or_damaged} also fires on tap).
    // Polliwallop: [needs:other] damage equal to twice its power (Bite is once).
    // Jadelight Spelunker: [needs:count] explores X times.
    // Unravel the Aether: [needs:other] target permanent's owner shuffles it into their library.
    // Alchemist's Vial: [needs:other] "target creature can't attack or block this turn" (no can't-attack grant).
    // Storrev, Devkarin Lich: [needs:keyword-trigger] combat damage to a player or planeswalker; "wasn't put there this combat".
    // Voldaren Bloodcaster // Bloodbat Summoner: [needs:other] transform when you create a Blood token while controlling five or more.
    // Aphetto Dredging: [needs:choice] up to three creature cards of a creature type chosen on cast.
    // Ascendant Spirit: [needs:counters][needs:other] snow-mana level-up abilities ({S}), flying counter, conditional on its current types.
    // Gremlin Tamer: [needs:token=1/1 red Gremlin creature token] Eerie (otherwise as pg_b's Eerie: enchantment enters).
    // Taborax, Hope's Demise: [needs:branch] lifelink with five or more +1/+1 counters; "if that creature was a Cleric, you may draw. If you do, lose 1 life".
    // Colossus of Akros: [needs:other] Monstrosity 10 with a fixed N, and trample/attack-despite-defender only while monstrous.
    // Archfiend's Vessel: [needs:zone-cast][needs:branch] "if it entered from your graveyard or you cast it from your graveyard", exile it, 5/5 black Demon.
    // Emissary Green: [needs:other][needs:multiplayer] voting (profit or security).
    // Polukranos, Unchained: [needs:counters] escapes with twelve counters instead of six; damage prevented by removing +1/+1 counters.
    // Ent's Fury: [needs:branch] counter only if its power is 4 or greater, then pump and fight.
    // Netcaster Spider: [needs:keyword-trigger] "blocks a creature with flying".
    // Druid of the Spade: [needs:other] +2/+0 and trample as long as you control a token.
    // Charging Tuskodon: [needs:other] double combat damage to a player from this creature only.
    // Stab Wound: [needs:other] trigger at the upkeep of the enchanted creature's controller (that player loses 2).
    // Entangler: [needs:other] enchanted creature can block any number of creatures.
    // Jackdaw: [needs:branch][needs:count] may discard your hand; if you do, draw per artifact you control.
    // Take for a Ride: [needs:other] has flash as long as you've committed a crime this turn.
    // Raucous Carnival: [needs:other] enters tapped unless a player has 13 or less life.
    // Robber of the Rich: [needs:zone-cast][needs:branch] defending player has more cards in hand; cast it during any turn you attacked with a Rogue.
    // Teysa, Opulent Oligarch: [needs:count][needs:keyword-trigger] investigate per opponent who lost life this turn; Clue-to-graveyard trigger once each turn.
    // Garruk's Harbinger: [needs:keyword-trigger] combat damage to a player or planeswalker; look at that many.
    // Bonfire of the Damned: [needs:cost] miracle {X}{R}; damage to a player or planeswalker and each creature its controller controls.
    // Talus Paladin: [needs:choice] two separate "you may" choices (Allies gain lifelink; counter on this).
    // Opaline Sliver: [needs:other] granted "becomes the target of a spell an opponent controls" draw to all Slivers.
    // Renowned Weaponsmith: [needs:other] {C}{C} spendable only on artifact spells/abilities; search for two named cards.
    // Precognitive Perception: [needs:branch] addendum replaces the effect (scry 3 then draw) instead of adding to it.
    // Spell Rupture: [needs:count] counter unless pays X, X the greatest power among your creatures.
    // Tetzimoc, Primal Death: [needs:counters] prey counters; reveal-from-hand activation.
    // Unstable Glyphbridge // Sandswirl Wanderglyph: [needs:choice][needs:other] choose a creature per player then destroy the rest; craft.
    // Arcades, the Strategist: [needs:keyword-trigger][needs:other] creature with defender enters; defenders assign damage by toughness and attack.
    // The Animus: [needs:counters][needs:copy] memory counters; becomes a copy of an exiled card until your next turn.
    // Blinding Fog: [needs:other] prevent all damage to creatures this turn.
    // Take the Fall: [needs:branch] -4/-0 instead if you control an outlaw.
    // Nahiri, Heir of the Ancients: [needs:choice][needs:count] attach an Equipment to the Kor Warrior token; twice the Equipment you control.
    // Stonybrook Schoolmaster: [needs:token=1/1 blue Merfolk Wizard creature token] may create one whenever it becomes tapped.
    // Bounding Felidar: [needs:other] saddle; attacks while saddled.
    // Dragonspark Reactor: [needs:counters] charge counters; damage by its counters to a player and up to one creature.
    // Guile: [needs:other] can't be blocked except by three or more; counter replacement; shuffle when put into a graveyard.
    // Soldevi Excavations: [needs:cost] sacrifice an untapped Island as it would enter.
    // Mary Read and Anne Bonny: [needs:other] trigger on discarding an Island, Pirate or Vehicle card.
    // Grim Lavamancer: [needs:cost] exile two cards from your graveyard as a cost.
    // Etched Cornfield: [needs:other] enters tapped unless a player has 13 or less life.
    // Experimental Frenzy: [needs:zone-cast] play from the top of your library; can't play from hand.
    // Case of the Trampled Garden: [needs:other] Case solve condition (total power 8 or more); divide two counters.
    // Web of Inertia: [needs:multiplayer][needs:other] each opponent may exile a card from their graveyard or can't attack you.
    // Ashnod's Transmogrant: [needs:other] the creature becomes an artifact in addition to its other types.
    // Suki, Kyoshi Captain: [needs:other] "attacking Warriors you control gain double strike" (no attacking-subtype grant).
    // Marit Lage's Slumber: [needs:count][needs:token=Marit Lage, legendary 20/20 black Avatar creature token with flying and indestructible] ten or more snow permanents.
    // Taunting Elf: [needs:other] all creatures able to block it do so.
    // Vraska, Relic Seeker: [needs:other] −10: target player's life total becomes 1.
    // Wax-Wane Witness: [needs:keyword-trigger] whenever you gain or lose life during your turn.
    // Pollywog Symbiote: [needs:other] mutate.
    // Angelic Purge: [needs:cost] sacrifice a permanent as an additional cost.
    // Long River Lurker: [needs:other] ward to other Frogs; granted combat-damage blink this turn.
    // Public Thoroughfare: [needs:choice] sacrifice it unless you tap an untapped artifact or land you control.
    // Rise to Glory: [needs:other] return target Aura card to the battlefield (attach choice).
    // Prickly Pair: [needs:token=1/1 red Mercenary creature token with "{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery."]
    // Shimmerdrift Vale: [needs:choice] choose a color as it enters.
    // Delif's Cone: [needs:other] delayed unblocked-attack life gain that removes its combat damage.
    // Salvation Swan: [needs:other] exile up to one creature and return it with a flying counter at the next end step.
    // Timebender: [needs:counters] morph; time counters on permanents or suspended cards.
    // Beloved Princess: [needs:other] can't be blocked by creatures with power 3 or greater (only "power N or less" exists).
    // Blooming Blast: [needs:multiplayer] gift a Treasure: which opponent gets the gift is untested at 4 seats.
    // Konda's Banner: [needs:other] attach only to a legendary creature; share a color / share a creature type lords.
    // Time of Ice: [needs:other] doesn't untap for as long as you control this Saga; return all tapped creatures.
    // Bearer of the Heavens: [needs:other] delayed "destroy all permanents at the beginning of the next end step".
    // Discerning Financier: [needs:other][needs:choice] intervening upkeep if an opponent controls more lands (Treasure); give a Treasure to another player.
    // Crystal Dragon // Rob the Hoard: [needs:other] Rob the Hoard adventure half (not in the oracle data the engine reads).
    // Gorm the Great: [needs:other] partner with; must be blocked by two or more if able.
    // Even the Score: [needs:cost] costs {U}{U}{U} less if an opponent drew four or more cards this turn.
    // Orvar, the All-Form: [needs:copy][needs:other] copy a permanent targeted by your instant or sorcery; discard-by-opponent trigger.
    // Rustler Rampage: [needs:other] spree mode "untap all creatures target player controls".
    // Immolation Shaman: [needs:multiplayer][needs:other] trigger on an opponent activating a non-mana ability of an artifact, creature or land.
    // Epiphany at the Drownyard: [needs:choice] an opponent chooses one of two piles of X+1 cards.
    // Pests of Honor: [needs:keyword-trigger] celebration (two or more nonland permanents entered this turn).
    // Quicksilver Fountain: [needs:counters][needs:multiplayer] flood counters make lands Islands, each player's upkeep.
    // Precognition Field: [needs:zone-cast] cast instants and sorceries from the top of your library.
    // Havi, the All-Father: [needs:count] indestructible with four or more historic cards in your graveyard; lesser-mana-value reanimation.
    // Besmirch: [needs:other] gain control, untap and goad until your next turn (goad on a stolen creature).
    // Bane's Contingency: [needs:branch] if the spell targets a commander you control, also scry 2 and draw.
    // The Kami War // O-Kagachi Made Manifest: [needs:other] exile and return transformed; five-color back face.
    // Raven Clan War-Axe: [needs:other] search library and/or graveyard for a named card.
    // Broodspinner: [needs:token=1/1 black and green Insect creature token with flying] one per card type among cards in your graveyard.
    // Goliath, Mass Manipulator: [needs:keyword-trigger] power-up.
    // Warden of the Chained: [needs:other] can't attack unless you control another creature with power 4 or greater.
    // Archfiend of the Dross: [needs:counters] oil counters; lose the game at none; each opponent's creature death drains its controller.
    // Ajani Fells the Godsire: [needs:choice][needs:counters] vigilance counter on a creature you control (not targeted); Cat Warrior 2/1 white token.
    // Wizard's Spellbook: [needs:random][needs:copy] d20 copies of exiled instants and sorceries.
    // Soul Conduit: [needs:other] two target players exchange life totals.
    // Thundering Mightmare: [needs:other] soulbond grants "whenever an opponent casts a spell, +1/+1 counter".
    // Merfolk Trickster: [needs:other] target loses all abilities until end of turn (LoseAllAbilities is permanent).
    // Feast on the Fallen: [needs:other] each upkeep, if an opponent lost life last turn.
    // Rosethorn Acolyte // Seasonal Ritual: [needs:other] Seasonal Ritual half (not in the oracle data the engine reads).
    // Illithid Harvester // Plant Tadpoles: [needs:other] turn any number of target tapped creatures face down as 2/2 Horrors.
    // Hidetsugu and Kairi: [needs:zone-cast] put two cards from hand on top in any order; dies: exile top, lose life by mana value, free cast.
    // Frogmyr Enforcer: [needs:cost] prototype {3}{R} 2/2.
    // Aven Wind Guide: [needs:other] embalm.
    // Fertile Thicket: [needs:choice] look at five, reveal up to one basic land on top, rest on the bottom in any order.
    // Orim's Prayer: [needs:count][needs:multiplayer] one life per creature attacking you.
    // The Royal Scions: [needs:other] −8 reflexive damage equal to cards in hand.
    // Builder's Talent: [needs:token=0/4 white Wall creature token with defender] Class levels (wall_0_4_defender is colourless).
    // Sol Grail: [needs:choice] choose a color as it enters.
    // Fathom Fleet Swordjack: [needs:count][needs:other] damage to the attacked player or planeswalker per artifact; encore.
    // Defabricate: [needs:other] target "artifact or enchantment spell" filter.
    // Mythos of Nethroi: [needs:other] destroy a noncreature only if {G}{W} was spent.
    // Windrider Wizard: [needs:keyword-trigger] cast an instant, sorcery, or Wizard spell.
    // Dog Umbra: [needs:other] can't attack or block while another player controls it; umbra armor otherwise.
    // Fae Flight: [needs:other] enters: enchanted creature gains hexproof until end of turn.
    // In Search of Greatness: [needs:zone-cast][needs:count] free cast from hand with mana value one more than your greatest.
    // Critical Hit: [needs:random] natural 20 returns it to your hand.
    // Ruthless Ripper: [needs:cost] morph by revealing a black card.
    // Draco: [needs:count][needs:cost] domain cost reduction and domain upkeep payment.
    // Archmage Ascension: [needs:counters][needs:other] quest counters; draw replacement into a tutor.
    // Arcbound Javelineer: [needs:counters][needs:cost] remove X +1/+1 counters as a cost.
    // Knight-Errant of Eos: [needs:cost][needs:count] X = creatures that convoked it.
    // Mirri the Cursed: [needs:keyword-trigger] deals combat damage to a creature.
    // Gonti's Machinations: [needs:keyword-trigger] first life loss each turn gives energy; pay {E}{E}.
    // Thorncaster Sliver: [needs:other] grant an attack trigger to Sliver creatures you control.
    // Spiked Pit Trap: [needs:random] d20.
    // Bosco, Just a Bear: [needs:cost] sacrifice a Food as a cost.
    // Tapestry of the Ages: [needs:other] activate only if you've cast a noncreature spell this turn.
    // Reservoir Kraken: [needs:multiplayer][needs:choice] any opponent may tap a creature; Fish token with can't be blocked.
    // Fearsome Awakening: [needs:branch] two counters if it's a Dragon.
    // Rune of Flight: [needs:other] enchant permanent; flying grant to an Equipment's equipped creature.
    // Akul the Unrepentant: [needs:cost] sacrifice three other creatures; once each turn.
    // Thunderwave: [needs:random] d20.
    // Selvala, Eager Trailblazer: [needs:count][needs:token=1/1 red Mercenary creature token with "{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery."] mana per different power.
    // Fairgrounds Trumpeter: [needs:other] end step if a +1/+1 counter was put on a permanent you control this turn.
    // Moldering Gym // Weight Room: [needs:other] Rooms.
    // Reckless Blaze: [needs:other] add {R} when a creature you control dealt damage this way dies this turn.
    // Spirit of the Aldergard: [needs:count] +1/+0 per other snow permanent; search a snow land.
    // Bring the Ending: [needs:branch] corrupted: hard counter with three or more poison counters.
    // Murky Sewer: [needs:other] enters tapped unless a player has 13 or less life.
    // Rescuer Chwinga: [needs:choice] you may return another permanent you control (not targeted; ReturnPermanentYouControl isn't optional and can pick itself).
    // Death Denied: [needs:count] X target creature cards.
    // Sphinx Ambassador: [needs:choice] search that player's library, that player names a card.
    for name in bolt_cards::scripts::W5_Y_SCRIPTED {
        supported(name);
    }
    for name in [
        "Crookshank Kobolds",
        "Gurmag Swiftwing",
        "Sporecap Spider",
        "Angelic Wall",
        "Crimson Kobolds",
        "Swooping Lookout",
    ] {
        supported(name);
    }
}
