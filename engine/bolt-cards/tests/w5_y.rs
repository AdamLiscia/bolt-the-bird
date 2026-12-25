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
