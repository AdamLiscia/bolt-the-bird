//! Cards push 5, lane SC: post-rotation Standard cards (src/scripts/w5_sc.rs). Helpers from handoff/push4/test_helpers.rs.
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
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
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
        if g.legal_actions().contains(&Action::ChoosePlayer(q)) {
            act(g, Action::ChoosePlayer(q));
        }
    }
    act(g, Action::FinishAttacks);
    while g.legal_actions().contains(&Action::ChoosePlayer(q)) {
        act(g, Action::ChoosePlayer(q));
    }
    run(g, &mut f);
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Casts `name` from player 0's hand and resolves everything, answering with `f`.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Three mana: Divination (draw two).
fn small(g: &mut Game) {
    cast(g, "Divination", first);
}

/// Five mana: Overrun (creatures you control get +3/+3 and gain trample).
fn big(g: &mut Game) {
    cast(g, "Overrun", first);
}

// ---- Batch 1 ----

#[test]
fn black_widow_arms_a_lone_attacker_only() {
    let mut g = game2();
    put(&mut g, 0, "Black Widow, Double Agent");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g
        .keywords(named(&g, 0, "Black Widow, Double Agent")[0])
        .has(Keywords::DEATHTOUCH));
    attack_with(&mut g, &[bears], 1, first);
    let k = g.keywords(bears);
    assert!(k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::MENACE));
    let mut g = game2();
    put(&mut g, 0, "Black Widow, Double Agent");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], 1, first);
    assert!(!g.keywords(a).has(Keywords::FIRST_STRIKE));
}

#[test]
fn luke_cage_grows_only_when_he_attacks_alone() {
    let mut g = game2();
    let luke = put(&mut g, 0, "Luke Cage, Power Man");
    attack_with(&mut g, &[luke], 1, first);
    assert_eq!(g.power(luke), 4);
    assert!(g.keywords(luke).has(Keywords::INDESTRUCTIBLE));
    let mut g = game2();
    let luke = put(&mut g, 0, "Luke Cage, Power Man");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[luke, bears], 1, first);
    assert_eq!(g.power(luke), 2);
    // Another creature attacking alone doesn't count.
    let mut g = game2();
    let luke = put(&mut g, 0, "Luke Cage, Power Man");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 1, first);
    assert_eq!(g.power(luke), 2);
}

#[test]
fn hero_in_training_draws_and_gains_with_another_hero() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hero in Training");
    let (h, lib) = (hand_len(&g, 0), g.players[0].library.len());
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), lib - 1, "one draw");
    assert_eq!(
        (hand_len(&g, 0), life(&g)[0]),
        (h, 40),
        "itself isn't another Hero"
    );
    put(&mut g, 0, "Luke Cage, Power Man");
    let c = hand(&mut g, 0, "Hero in Training");
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 42));
}

#[test]
fn thunderdrum_soloist_pings_each_opponent_one_or_three() {
    let mut g = game_with(4, 8);
    put(&mut g, 0, "Thunderdrum Soloist");
    small(&mut g);
    assert_eq!(life(&g), [40, 39, 39, 39]);
    big(&mut g);
    assert_eq!(life(&g), [40, 36, 36, 36]);
}

#[test]
fn tackle_artist_takes_one_counter_or_two() {
    let mut g = game_with(2, 8);
    let t = put(&mut g, 0, "Tackle Artist");
    small(&mut g);
    assert_eq!(g.obj(t).counters, 1);
    big(&mut g);
    assert_eq!(g.obj(t).counters, 3);
}

#[test]
fn spectacular_skywhale_pumps_or_takes_three_counters() {
    let mut g = game_with(2, 8);
    let w = put(&mut g, 0, "Spectacular Skywhale");
    small(&mut g);
    assert_eq!((g.power(w), g.obj(w).counters), (4, 0));
    let mut g = game_with(2, 8);
    let w = put(&mut g, 0, "Spectacular Skywhale");
    big(&mut g);
    assert_eq!(
        (g.power(w), g.obj(w).counters),
        (7, 3),
        "three counters and Overrun, no +3/+0"
    );
}

#[test]
fn deluge_virtuoso_stuns_and_pumps_by_the_mana() {
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = cast(&mut g, "Deluge Virtuoso", pick(vec![obj(bears)]));
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(bears).stun, 1);
    small(&mut g);
    assert_eq!((g.power(v), g.toughness(v)), (3, 3));
    big(&mut g);
    assert_eq!((g.power(v), g.toughness(v)), (3 + 2 + 3, 3 + 2 + 3));
}

#[test]
fn expressive_firedancer_gains_double_strike_on_five() {
    let mut g = game_with(2, 8);
    let f = put(&mut g, 0, "Expressive Firedancer");
    small(&mut g);
    assert_eq!(g.power(f), 3);
    assert!(!g.keywords(f).has(Keywords::DOUBLE_STRIKE));
    big(&mut g);
    assert_eq!(g.power(f), 3 + 1 + 3);
    assert!(g.keywords(f).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn molten_core_maestro_adds_red_by_its_power_on_five() {
    let mut g = game_with(2, 8);
    let m = put(&mut g, 0, "Molten-Core Maestro");
    assert!(g.keywords(m).has(Keywords::MENACE));
    small(&mut g);
    assert_eq!((g.obj(m).counters, g.players[0].pool.len()), (1, 0));
    big(&mut g);
    assert_eq!(g.obj(m).counters, 2);
    assert_eq!(
        g.players[0].pool.len(),
        4,
        "its power as the trigger resolved: 2 + two counters"
    );
}

#[test]
fn muse_seeker_loots_or_just_draws() {
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Muse Seeker");
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    small(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2, "Divination's two and a loot");
    assert_eq!(g.players[0].graveyard.len(), gy + 2, "Divination and the discard");
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    big(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1, "Overrun came and went, a card came");
    assert_eq!(g.players[0].graveyard.len(), gy + 1, "only Overrun");
}

#[test]
fn exhibition_tidecaller_mills_its_target_three_or_ten() {
    let mut g = game_with(4, 8);
    put(&mut g, 0, "Exhibition Tidecaller");
    let libs = |g: &Game| (0..4).map(|p| g.players[p].library.len()).collect::<Vec<_>>();
    let before = libs(&g);
    cast(&mut g, "Divination", pick(vec![Target::Player(2)]));
    let after = libs(&g);
    assert_eq!(after, [before[0] - 2, before[1], before[2] - 3, before[3]]);
    cast(&mut g, "Overrun", pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), [after[0], after[1], after[2] - 10, after[3]]);
}

#[test]
fn informed_inkwright_makes_an_inkling_for_a_spell_at_a_creature() {
    let mut g = game2();
    let i = put(&mut g, 0, "Informed Inkwright");
    assert!(g.keywords(i).has(Keywords::VIGILANCE));
    small(&mut g);
    assert!(tokens(&g, 0, "Inkling").is_empty());
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Giant Growth", pick(vec![obj(bears)]));
    let ink = tokens(&g, 0, "Inkling");
    assert_eq!(ink.len(), 1);
    assert!(g.keywords(ink[0]).has(Keywords::FLYING));
}

#[test]
fn landscape_painter_enters_prepared_and_draws_two() {
    let mut g = game2();
    let p = cast(&mut g, "Landscape Painter // Vibrant Idea", first);
    assert!(g.is_prepared(p));
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastOmen(p));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert!(!g.is_prepared(p));
}

#[test]
fn campus_composer_has_ward_and_sings_an_elemental() {
    let mut g = game2();
    let c = cast(&mut g, "Campus Composer // Aqueous Aria", first);
    assert!(g.def_of(c).ward.is_some());
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (3, 3));
    assert!(g.keywords(e[0]).has(Keywords::FLYING));
}

// ---- Batch 2 ----

/// Player 0 gains 2 life: Swords to Plowshares on their own Grizzly Bears.
fn gain_two(g: &mut Game) {
    let bears = put(g, 0, "Grizzly Bears");
    cast(g, "Swords to Plowshares", pick(vec![obj(bears)]));
}

#[test]
fn aberrant_manawurm_grows_by_the_mana_spent() {
    let mut g = game_with(2, 8);
    let w = put(&mut g, 0, "Aberrant Manawurm");
    small(&mut g);
    assert_eq!(g.power(w), 2 + 3);
    let c = hand(&mut g, 0, "Stroke of Genius");
    act(&mut g, Action::CastX(c, 4));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(g.power(w), 2 + 3 + 7, "X counts: seven mana");
}

#[test]
fn old_growth_educator_takes_counters_only_after_life_gain() {
    let mut g = game2();
    let e = cast(&mut g, "Old-Growth Educator", first);
    assert_eq!(g.obj(e).counters, 0);
    gain_two(&mut g);
    let e = cast(&mut g, "Old-Growth Educator", first);
    assert_eq!(g.obj(e).counters, 2);
    let k = g.keywords(e);
    assert!(k.has(Keywords::REACH) && k.has(Keywords::VIGILANCE));
}

#[test]
fn poisoners_apprentice_shrinks_only_after_life_gain() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    cast(&mut g, "Poisoner's Apprentice", pick(vec![obj(angel)]));
    assert_eq!(g.power(angel), 4);
    gain_two(&mut g);
    cast(&mut g, "Poisoner's Apprentice", pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn grave_researcher_prepares_with_three_creature_cards_and_reanimates() {
    let mut g = game2();
    put(&mut g, 0, "Grave Researcher // Reanimate");
    let r = named(&g, 0, "Grave Researcher // Reanimate")[0];
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert!(!g.is_prepared(r), "two creature cards");
    graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 1, "Serra Angel");
    turn_of(&mut g, 7, 0);
    assert!(g.is_prepared(r));
    act(&mut g, Action::CastOmen(r));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).controller, 0);
    assert_eq!(life(&g)[0], 40 - 5);
}

#[test]
fn blech_counts_up_its_kinds_when_you_gain_life() {
    let mut g = game2();
    put(&mut g, 0, "Blech, Loafing Pest");
    let insect = g.add_card(0, grown("insect_1_1_green"), Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = g.add_card(1, grown("insect_1_1_green"), Zone::Battlefield);
    gain_two(&mut g);
    let blech = named(&g, 0, "Blech, Loafing Pest")[0];
    assert_eq!(
        (
            g.obj(blech).counters,
            g.obj(insect).counters,
            g.obj(bears).counters,
            g.obj(theirs).counters
        ),
        (1, 1, 0, 0)
    );
}

#[test]
fn ant_mans_army_makes_food_or_treasure() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ant-Man's Army");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(tokens(&g, 0, "Food").is_empty());
    let mut g = game2();
    let c = hand(&mut g, 0, "Ant-Man's Army");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else {
            l[0]
        }
    });
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn matterbending_mage_bounces_and_slips_by_after_an_x_spell() {
    let mut g = game_with(2, 8);
    let angel = put(&mut g, 1, "Serra Angel");
    let m = cast(&mut g, "Matterbending Mage", pick(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    small(&mut g);
    assert!(!g.keywords(m).has(Keywords::UNBLOCKABLE));
    let c = hand(&mut g, 0, "Stroke of Genius");
    act(&mut g, Action::CastX(c, 1));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert!(g.keywords(m).has(Keywords::UNBLOCKABLE));
}

#[test]
fn whiplash_drains_each_opponent_by_its_equipment() {
    let mut g = multi(4);
    let w = cast(&mut g, "Whiplash, Vengeful Engineer", first);
    assert!(g.obj(w).tapped);
    let mut g = multi(4);
    let w = put(&mut g, 0, "Whiplash, Vengeful Engineer");
    attack_with(&mut g, &[w], 2, first);
    assert_eq!(life(&g), [40, 40, 40, 40], "not equipped");
    let mut g = multi(4);
    let w = put(&mut g, 0, "Whiplash, Vengeful Engineer");
    let greaves = put(&mut g, 0, "Lightning Greaves");
    act(&mut g, Action::Activate(greaves, 0));
    run(&mut g, pick(vec![obj(w)]));
    attack_with(&mut g, &[w], 2, first);
    assert_eq!(life(&g), [41, 39, 39, 39]);
}

#[test]
fn growth_curve_adds_one_then_doubles() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 2;
    cast(&mut g, "Growth Curve", pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 6);
}

fn charm(g: &mut Game, mode: u8, f: impl FnMut(&Game) -> Action) {
    let c = hand(g, 0, "Lorehold Charm");
    act(g, Action::CastModal(c, mode));
    run(g, f);
}

#[test]
fn lorehold_charm_makes_each_opponent_sacrifice_a_nontoken_artifact() {
    let mut g = game_n(4);
    let mut rings = vec![];
    let mut treasures = vec![];
    for p in 1..4 {
        rings.push((put(&mut g, p, "Sol Ring"), put(&mut g, p, "Sol Ring")));
        // An artifact token (stands in for a Treasure): never offered.
        let t = put(&mut g, p, "Sol Ring");
        g.objects[t.0 as usize].copy_token = true;
        assert!(g.is_token(t));
        treasures.push(t);
    }
    let mine = put(&mut g, 0, "Sol Ring");
    let mut asked = vec![];
    charm(&mut g, 0, |g: &Game| {
        let l = g.legal_actions();
        if let Pending::Decide(q) = g.pending {
            asked.push(q);
            for &t in &treasures {
                assert!(!l.contains(&Action::Pick(t)), "a token isn't offered");
            }
        }
        l[0]
    });
    asked.sort();
    assert_eq!(asked, vec![1, 2, 3], "each opponent chooses");
    assert!(treasures.iter().all(|&t| g.obj(t).zone == Zone::Battlefield));
    for (p, &(a, b)) in rings.iter().enumerate() {
        let gone = [a, b]
            .iter()
            .filter(|&&x| g.obj(x).zone == Zone::Graveyard)
            .count();
        assert_eq!(gone, 1, "seat {}", p + 1);
    }
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn lorehold_charm_returns_a_small_artifact_or_creature_or_pumps() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    charm(&mut g, 1, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Lorehold Charm");
    assert!(g.obj(angel).zone == Zone::Graveyard);
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "mana value 5: no target"
    );
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    charm(&mut g, 2, first);
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn every_lane_w5_sc_card_is_supported() {
    for name in bolt_cards::scripts::W5_SC_SCRIPTED {
        supported(name);
    }
    // Parked, one line per card:
    // Attuma, Atlantean Warlord: [needs:multiplayer] "one or more Merfolk attack a player" triggers once per player attacked (YouAttackWithSubtype also fires on planeswalker attacks).
    // Baxter Building: [needs:other] no "activate only if you control a creature with toughness 4 or greater" (only power).
    // Beast, Erudite Aerialist: [needs:counters] no "as long as you've put a +1/+1 counter on it this turn" static.
    // Bullseye, Death Dealer: [needs:cost] "sacrifice an artifact or discard a nonland card" as an optional reflexive cost and as an activation cost.
    // Captain Mar-Vell, Space-Born: [needs:other] no "flash as long as an opponent has cast a spell this turn".
    // Colleen Wing, Street Samurai: [needs:keyword-trigger] no "whenever you cast a spell that targets a creature you control" trigger.
    // Doc Samson, Super Psychiatrist: [needs:counters] the "plus one of each kind" replacement exists only for creatures/planeswalkers/you, not any permanent.
    // Echo, Perceptive Prodigy: [needs:copy] copy target activated or triggered ability from a creature source.
    // Evil's Thrall: [needs:branch] Villain-with-greater-mana-value check for "until the end of your next turn" control.
    // Grim Reaper, Lethal Legionnaire: [needs:counters] reanimate tapped and attacking with a finality counter after a paid reflexive trigger.
    // Hawkeye, Young Avenger: [needs:other] noncombat damage replacement "+X, X its power" to opponents and their permanents.
    // Hellcat, Undying Vigilante: [needs:other] return with a counter, losing all abilities but gaining haste.
    // Hercules, Prince of Power: [needs:cost] power-up (activate once; costs less by its mana cost if it entered this turn).
    // Hulk, Gamma Goliath: [needs:cost] power-up, and power-up cost reduction for other creatures.
    // Human Torch, Johnny Storm: [needs:cost] power-up.
    // Invisible Woman, Sue Storm: [needs:counters] no "whenever you put +1/+1 counters on other Heroes you control" trigger.
    // Iron Fist, Living Weapon: [needs:keyword-trigger] no "whenever you cast a spell that targets a creature you control" trigger.
    // Iron Lad, Diverging Destiny: [needs:other] "look at the top card of your library any time" and reveal-if-artifact draw.
    // Iron Man, Master of Machines: [needs:branch] no trigger condition "if an artifact entered the battlefield under your control this turn".
    // Jessica Jones, Private Eye: [needs:cost][needs:counters] stun counter as a cost; exile top X (its power), play this turn.
    // Justice, Vance Astrovik: [needs:keyword-trigger] no "whenever another nonland permanent you control is returned to its owner's hand" trigger.
    // Kid Loki: [needs:counters] hexproof for creatures you've put +1/+1 counters on this turn.
    // Killmonger, Scourge of Wakanda: [needs:other] no static condition "two or more creature cards in your graveyard"; reflexive sacrifice of another creature.
    // Klaw, Sonic Subjugator: [needs:choice][needs:count] target player reveals 1 + creature cards in your graveyard from hand, you choose one.
    // Loki Laufeyson: [needs:copy][needs:cost] delayed copy of the next small instant/sorcery; power-up.
    // Mockingbird, Ace Agent: [needs:keyword-trigger] no "whenever you cast a spell that targets a creature you control" trigger.
    // Punishing Punch: [needs:cost] costs {2} less with two creature cards in your graveyard; damage twice its power.
    // Red Guardian, Super-Soldier: [needs:other] no target filter "creature that dealt damage this turn".
    // Red Hulk: [needs:counters] enrage counter, then damage equal to its +1/+1 counters to any other target (reflexive).
    // Reptil, Dinomorpher: [needs:other] becomes a Dinosaur Hero (creature types replaced) with base P/T until end of turn.
    // Rewrite History: [needs:keyword-trigger][needs:counters] "whenever one or more creatures you control become tapped"; plan counters.
    // Rick Jones, Destined Sidekick: [needs:choice] mill four, may put a Hero or enchantment card from among them into your hand.
    // Robot Domination: [needs:counters] plan counters and "when the third plan counter is put on this" (only +1/+1 counter thresholds exist).
    // Ronin, Shadow Stalker: [needs:other] Equipment-only mana; sacrifice an attached Equipment as a cost.
    // She-Hulk, Jade Defender: [needs:cost] power-up.
    // Speed, Young Avenger: [needs:other] "can't be blocked except by creatures with haste".
    // Speedball, New Warrior: [needs:other] whenever a player casts a spell that targets it, change that spell's targets.
    // Spider-Man, To the Rescue: [needs:other] reflexive "you may tap him. When you do" picking the target after the tap.
    // Spider-Woman, Secret Agent: [needs:other] "can't become untapped for as long as you control" (only "doesn't untap during untap step").
    // Stature, Size Shifter: [needs:cost] power-up {X}; can't be blocked if power 1 or less.
    // Super Intelligence: [needs:keyword-trigger] "at the beginning of the upkeep of enchanted creature's controller".
    // Team Tactics: [needs:cost] teamwork (tap creatures with total power N as an optional cost) and its cast-with-teamwork condition.
    // Titania, Rugged Rumbler: [needs:cost] additional cost "discard a card or pay {2}"; ward with discard-or-pay.
    // Too Evil to Stay Dead: [needs:cost] teamwork.
    // U.S.Agent, John Walker: [needs:token=Sturdy Shield, colorless Equipment artifact token, "Equipped creature gets +1/+2", equip {2}] then attach it.
    // Viv Vision, Teen Synthezoid: [needs:cost] power-up.
    // White Tiger, Ava Ayala: [needs:cost][needs:token=The Tiger God, legendary 4/4 green Cat God creature token, "can't be blocked by more than one creature"] power-up.
    // White Widow, Free Agent: [needs:other] no graveyard target filter for "artifact or enchantment card" (artifact_cards + enchantment_cards is AND).
    // Wonder Man, Hollywood Hero: [needs:cost] power-up and "power-up abilities can be activated an additional time".
    // Aerial Doombot: [needs:cost] power-up.
    // Atlantis Attacks: [needs:cost][needs:token=6/5 blue Leviathan creature token with hexproof] teamwork choose-both.
    // Bold Biochemist: [needs:cost] power-up.
    // Brave Brawler: [needs:cost] power-up.
    // Crowd of True Believers: [needs:other] no target filter "creature you control that's attacking alone".
    // Cruel Alliance: [needs:cost] teamwork.
    // Depower: [needs:cost] costs {2} less if it targets an attacking creature.
    // Go Nuts!: [needs:cost] teamwork choose-both.
    // HULK SMASH!: [needs:cost] teamwork choose-both.
    // HYDRA Assault Robot: [needs:keyword-trigger] one trigger for "another Villain and/or artifact you control enters".
    // Helicarrier Strike: [needs:cost] teamwork.
    // I Am Iron Man: [needs:other] target artifact becomes an artifact creature with base P/T 4/4 (type change).
    // K'un-Lun Warrior: [needs:cost] "you may sacrifice an artifact or discard a card. If you do".
    // Knight of Wundagore: [needs:counters] "put a +1/+1 counter on another creature" (anyone's) once-each-turn trigger.
    // Murdock's Crusade: [needs:cost] teamwork choose-both.
    // Ninja of the Hand: [needs:cost] power-up.
    // Panther Pounce: [needs:other] "target player investigates" (investigate is yours only).
    // Pet Avengers: [needs:cost] power-up.
    // Powerful Broker: [needs:counters] one more of each kind of counter on a target permanent or player.
    // Raft Security Officer: [needs:cost] activation costs {1} less if it targets a creature with power 3 or less.
    // Repulsor Blast: [needs:cost] teamwork.
    // S.H.I.E.L.D. Spy Kit: [needs:keyword-trigger] no "whenever equipped creature attacks alone" trigger.
    // Serpent Specialist: [needs:cost] power-up.
    // Ultron Drone: [needs:cost] power-up.
    // Undercover Skrull: [needs:other] no static condition "two or more creature cards in your graveyard"; "is all creature types".
    // Unliving Legionnaire: [needs:cost] power-up.
    // Vision of Love: [needs:cost] "you may sacrifice an artifact or discard a card. If you do".
    // Volcanic Villain: [needs:cost] power-up.
    // Wakandan Royal Guard: [needs:branch] "if that creature is another Hero" (no slot-is-not-the-source condition).
    // We Say Thee Nay!: [needs:cost] teamwork.
    // Widow's Bite: [needs:cost] teamwork choose-both.
    // Emeritus of Conflict // Lightning Bolt: [needs:keyword-trigger] "whenever you cast your third spell each turn".
    // Emeritus of Truce // Swords to Plowshares: [needs:branch] "if an opponent controls more creatures than you".
    // Emeritus of Woe // Demonic Tutor: [needs:count] "if two or more creatures died this turn".
    // Mathemagics: [needs:count] draws 2^X cards.
    // Ral Zarek, Guest Lecturer: [needs:random] -7 flips coins, skip turns; -1 any number of target players.
    // Ambitious Augmenter: [needs:counters] dies: Fractal token gets its counters.
    // Antiquities on the Loose: [needs:branch] "if this spell was cast from anywhere other than your hand".
    // Ark of Hunger: [needs:zone-cast] mill a card, you may play that card this turn.
    // Aziza, Mage Tower Captain: [needs:choice] "tap three untapped creatures you control" as an optional payment.
    // Berta, Wise Extrapolator: [needs:other] put X +1/+1 counters on the Fractal token just created.
    // Geometer's Arthropod: [needs:count] look at the top X (the cast spell's X).
    // Great Hall of the Biblioplex: [needs:other] instant/sorcery-only mana; land becomes a creature with a granted trigger.
    // Jadzi, Steward of Fate // Oracle's Gift: [needs:count] X Fractals, then X counters on each Fractal you control ({X}{X} prepare spell).
    // Joined Researchers // Secret Rendezvous: [needs:branch] "if an opponent has more cards in hand than you".
    // Magmablood Archaic: [needs:count] converge (colors of mana spent).
    // Nita, Forum Conciliator: [needs:zone-cast] cast spells you don't own; cast an opponent's exiled instant/sorcery.
    // Petrified Hamlet: [needs:choice] choose a land card name.
    // Postmortem Professor: [needs:cost] exile an instant or sorcery card from your graveyard as a graveyard activation cost.
    // Pox Plague: [needs:count] half life, half hand, half permanents.
    // Practiced Offense: [needs:choice] "your choice of double strike or lifelink" as it resolves.
    // Resonating Lute: [needs:other] lands gain instant/sorcery-only mana abilities; draw only with seven cards in hand.
    // Steal the Show: [needs:count] discard any number, then draw that many; choose one or both.
    // Suspend Aggression: [needs:zone-cast] each card's owner may play it until the end of their next turn.
    // Together as One: [needs:count] converge.
    // Vastlands Scavenger // Bind to Life: [needs:choice] mill seven, then put a creature card from among them onto the battlefield.
    // Wildgrowth Archaic: [needs:count] converge.
    // Zaffai and the Tempests: [needs:zone-cast] once each turn cast an instant or sorcery from hand free.
    // Abstract Paintmage: [needs:other] instant/sorcery-only mana.
    // Arcane Omens: [needs:count] converge.
    // Archaic's Agony: [needs:count] converge; excess damage exiles cards.
    // Arnyn, Deathbloom Botanist: [needs:keyword-trigger] "whenever a creature you control with power or toughness 1 or less dies".
    // Brush Off: [needs:cost] costs {1}{U} less if it targets an instant or sorcery spell.
    // Diary of Dreams: [needs:counters][needs:cost] page counters; {1} less per page counter.
    // Emil, Vastlands Roamer: [needs:other] put X +1/+1 counters on the Fractal token just created.
    // End of the Hunt: [needs:other] target opponent exiles their greatest-mana-value creature or planeswalker (only sacrifice exists).
    // Ennis, Debate Moderator: [needs:branch] "if one or more cards were put into exile this turn".
    // Flow State: [needs:branch] "if there is an instant card and a sorcery card in your graveyard" two instead of one.
    // Fractal Anomaly: [needs:other] put X +1/+1 counters on the Fractal token just created.
    // Fractal Tender: [needs:other] put three +1/+1 counters on the Fractal token just created.
    // Fractalize: [needs:other] becomes a green and blue Fractal with base P/T X+1 (colors and types replaced).
    // Group Project: [needs:cost] flashback by tapping three untapped creatures.
    // Harsh Annotation: [needs:other] "its controller" after the destroy needs the last-known controller.
    // Impractical Joke: [needs:other] "damage can't be prevented this turn".
    // Infirmary Healer // Stream of Life: [needs:cost] {X} prepare spell (no X on a prepared copy).
    // Killian's Confidence: [needs:zone-cast] graveyard trigger with a payment returning it to hand.
    // Living History: [needs:branch] "if a card left your graveyard this turn" on an attack trigger.
    // Mica, Reader of Ruins: [needs:copy][needs:cost] may sacrifice an artifact to copy the spell; ward—pay 3 life.
    // Mind Roots: [needs:choice] put up to one land card discarded this way onto the battlefield.
    // Molten Note: [needs:count] damage equal to the mana spent to cast this spell.
    // Orysa, Tide Choreographer: [needs:cost] costs {3} less with total toughness 10 or greater.
    // Paradox Surveyor: [needs:choice] reveal a land or {X} card from the top five.
    // Practiced Scrollsmith: [needs:zone-cast] cast the exiled card until the end of your next turn.
    // Primary Research: [needs:branch] "if a card left your graveyard this turn" end-step draw.
    // Rabid Attack: [needs:other] any number of targets gain "when this creature dies, draw a card".
    // Scolding Administrator: [needs:counters] dies: put its counters on up to one target creature.
    // Skycoach Waypoint: [needs:other] "target creature becomes prepared" (only the source can).
    // Snarl Song: [needs:count] converge.
    // Soaring Stoneglider: [needs:cost] exile two cards from your graveyard or pay {1}{W}.
    // Stirring Honormancer: [needs:count] look at the top X (creatures you control), one to hand, rest to graveyard.
    // Sundering Archaic: [needs:count] converge.
    // Tablet of Discovery: [needs:zone-cast][needs:other] mill and play this turn; instant/sorcery-only mana.
    // Tester of the Tangential: [needs:counters] move X +1/+1 counters after paying {X}.
    // Thornfist Striker: [needs:other] no static condition "as long as you gained life this turn" (infusion static).
    // Transcendent Archaic: [needs:count] converge.
    // Zimone's Experiment: [needs:choice] reveal up to two creature/land cards, lands to battlefield.
    // Biblioplex Tomekeeper: [needs:other] target creature becomes prepared/unprepared.
    // Burrog Barrage: [needs:branch] +1/+0 "if you've cast another instant or sorcery this turn", then bite.
    // Elemental Mascot: [needs:zone-cast] exile the top card, play it until the end of your next turn (only for an Aura/Equipment cast).
    // Follow the Lumarets: [needs:choice] infusion: two creature/land cards instead of one.
    // Heated Argument: [needs:cost] "you may exile a card from your graveyard. If you do".
    // Hydro-Channeler: [needs:other] instant/sorcery-only mana.
    // Page, Loose Leaf: [needs:other] grandeur.
    // Procrastinate: [needs:counters] twice X stun counters.
    // Rancorous Archaic: [needs:count] converge.
    // Rubble Rouser: [needs:cost] exile a card from your graveyard in a mana ability's cost, with a reflexive ping.
    // Run Behind: [needs:cost] costs {1} less if it targets an attacking creature.
    // Tenured Concocter: [needs:other] infusion static (+2/+0 as long as you gained life this turn).
    // Ulna Alley Shopkeep: [needs:other] infusion static (+2/+0 as long as you gained life this turn).
    // Wild Hypothesis: [needs:other] put X +1/+1 counters on the Fractal token just created.
    // Wilt in the Heat: [needs:cost] costs {2} less if a card left your graveyard this turn.
    // Dark Leo & Shredder: [needs:other] sneak on a permanent.
    // Donatello, Mutant Mechanic: [needs:counters] artifact becomes a 0/0 Robot creature; move counters when it dies.
    // Leonardo, Sewer Samurai: [needs:other][needs:zone-cast] sneak; cast small creatures from graveyard with finality.
    // Michelangelo, Improviser: [needs:other] sneak; put a creature and/or land from hand on combat damage.
    // Mondo Gecko: [needs:count] hexproof from a chosen color; draw per color among your permanents.
}
