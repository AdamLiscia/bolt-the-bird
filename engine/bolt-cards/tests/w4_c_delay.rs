//! Push 4 core, lane delay. Scripts in src/scripts/w4_c_delay.rs. Helpers copied from tests/w4_c_dmgtrig.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

/// Player `p`'s library top, a card they own.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn every_lane_w4_c_delay_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_DELAY_SCRIPTED {
        supported(name);
    }
}

// ---- "When that creature dies this turn" ----

#[test]
fn cryptek_returns_an_artifact_creature_tapped_under_your_control() {
    let mut g = multi(4);
    let cryptek = put(&mut g, 0, "Cryptek");
    let memnite = stolen(&mut g, 2, 0, "Memnite");
    put(&mut g, 1, "Memnite");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(cryptek, 0));
    assert_eq!(
        object_targets(&g),
        [memnite],
        "another artifact creature of yours"
    );
    run(&mut g, pick(vec![obj(memnite)]));
    bolt(&mut g, 0, obj(memnite));
    let o = g.obj(memnite);
    assert_eq!((o.zone, o.controller, o.owner), (Zone::Battlefield, 0, 2));
    assert!(o.tapped);
    // It's a new object: "when that creature dies" is over (CR 400.7).
    bolt(&mut g, 0, obj(memnite));
    assert_eq!(g.obj(memnite).zone, Zone::Graveyard);
}

#[test]
fn adarkar_valkyrie_returns_anyones_creature_under_your_control() {
    let mut g = multi(4);
    let valkyrie = put(&mut g, 0, "Adarkar Valkyrie");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(valkyrie, 0));
    assert_eq!(object_targets(&g), [theirs], "not itself");
    run(&mut g, pick(vec![obj(theirs)]));
    // The Valkyrie is gone by then: the ability is still yours (CR 603.7d).
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(valkyrie)]));
    bolt(&mut g, 0, obj(theirs));
    let o = g.obj(theirs);
    assert_eq!((o.zone, o.controller, o.owner), (Zone::Battlefield, 0, 2));
    assert!(!o.tapped);
}

#[test]
fn adarkar_valkyrie_loses_track_of_a_blinked_creature() {
    let mut g = game2();
    let valkyrie = put(&mut g, 0, "Adarkar Valkyrie");
    let bears = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, valkyrie, bears);
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(bears)]));
    assert!(alive(&g, bears));
    bolt(&mut g, 0, obj(bears));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn a_copy_of_adarkar_valkyrie_that_left_still_returns_the_creature() {
    let mut g = game2();
    let valkyrie = put(&mut g, 1, "Adarkar Valkyrie");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let image = hand(&mut g, 0, "Phantasmal Image");
    cast_with(&mut g, image, |g| {
        if g.legal_actions().contains(&Action::Pick(valkyrie)) {
            Action::Pick(valkyrie)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(image).name, "Adarkar Valkyrie");
    g.objects[image.0 as usize].since_turn = 0;
    activate(&mut g, image, bears);
    bolt(&mut g, 0, obj(image));
    assert_eq!(g.obj(image).zone, Zone::Graveyard);
    bolt(&mut g, 0, obj(bears));
    assert_eq!(
        (g.obj(bears).zone, g.obj(bears).controller),
        (Zone::Battlefield, 0)
    );
}

#[test]
fn a_copy_of_adarkar_valkyrie_that_leaves_in_response_does_too() {
    let mut g = game2();
    let valkyrie = put(&mut g, 1, "Adarkar Valkyrie");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let image = hand(&mut g, 0, "Phantasmal Image");
    cast_with(&mut g, image, |g| {
        if g.legal_actions().contains(&Action::Pick(valkyrie)) {
            Action::Pick(valkyrie)
        } else {
            yes_or_first(g)
        }
    });
    g.objects[image.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(image, 0));
    act(&mut g, Action::Target(obj(bears)));
    let zap = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(zap));
    run(&mut g, pick(vec![obj(image)]));
    assert_eq!(g.obj(image).zone, Zone::Graveyard);
    bolt(&mut g, 0, obj(bears));
    assert_eq!(
        (g.obj(bears).zone, g.obj(bears).controller),
        (Zone::Battlefield, 0)
    );
}

// ---- Combat damage for a while ----

#[test]
fn human_torch_burns_each_other_opponent_if_you_pay() {
    // Without a noncreature spell: 3 damage, once.
    let mut g = multi(4);
    let torch = put(&mut g, 0, "Human Torch");
    assert_eq!(
        change(&mut g, |g| fight(g, 2, &[torch], &[], yes_or_first)),
        [0, -3, -3, -3]
    );
    let mut g = multi(4);
    let torch = put(&mut g, 0, "Human Torch");
    assert_eq!(
        change(&mut g, |g| fight(g, 2, &[torch], &[], no_or_first)),
        [0, 0, -3, 0]
    );
}

#[test]
fn human_torch_strikes_twice_after_a_noncreature_spell() {
    let mut g = multi(4);
    let torch = put(&mut g, 0, "Human Torch");
    bolt(&mut g, 0, Target::Player(3));
    declare(&mut g, 2, &[torch]);
    let k = g.keywords(torch);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::HASTE));
    let c = change(&mut g, |g| {
        run(g, yes_or_first);
        advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
    });
    assert_eq!(c, [0, -6, -6, -6]);
    // Next turn it's over.
    turn_of(&mut g, 7, 0);
    assert_eq!(
        change(&mut g, |g| fight(g, 1, &[torch], &[], no_or_first)),
        [0, -3, 0, 0]
    );
}

#[test]
fn human_torch_with_two_players() {
    let mut g = game2();
    let torch = put(&mut g, 0, "Human Torch");
    assert_eq!(
        change(&mut g, |g| fight(g, 1, &[torch], &[], yes_or_first)),
        [0, -3]
    );
}

/// The active player's `attackers`, each at its own player, then on to the second main phase.
fn attack_each(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn right_of_vengeance_destroys_each_creature_that_hits_you() {
    let mut g = multi(4);
    let right = hand(&mut g, 0, "Right of Vengeance");
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Grizzly Bears")).collect();
    turn_of(&mut g, 5, 2);
    pass_to(&mut g, 0);
    cast_with(&mut g, right, first);
    attack_each(&mut g, &[(bears[0], 0), (bears[1], 0), (bears[2], 1)]);
    assert_eq!(life(&g), [36, 38, 40, 40]);
    let left: Vec<bool> = bears.iter().map(|&b| alive(&g, b)).collect();
    assert_eq!(left, [false, false, true], "the third hit seat 1");
    let made = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(made.len(), 2);
    let d = g.def_of(made[0]);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 1));
    assert_eq!(d.colors, [false, false, false, true, false]);
    assert!(g.keywords(made[0]).has(Keywords::HASTE));
    assert!(g.has_subtype(made[0], "Klingon") && g.has_subtype(made[0], "Warrior"));
}

#[test]
fn right_of_vengeance_makes_the_token_even_if_the_creature_is_gone() {
    let mut g = game2();
    let right = hand(&mut g, 0, "Right of Vengeance");
    let bears = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    pass_to(&mut g, 0);
    cast_with(&mut g, right, first);
    declare(&mut g, 0, &[bears]);
    advance(&mut g, |g| g.step == Step::CombatDamage && g.items.len() == 1);
    pass_to(&mut g, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 1);
}

#[test]
fn predators_hour_exiles_the_top_card_of_the_player_hit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (under, first_card) = (top(&mut g, q, "Serra Angel"), top(&mut g, q, "Counterspell"));
        let hour = hand(&mut g, 0, "Predators' Hour");
        cast_with(&mut g, hour, first);
        let late = put(&mut g, 0, "Grizzly Bears");
        assert!(g.keywords(bears).has(Keywords::MENACE) && !g.keywords(late).has(Keywords::MENACE));
        fight(&mut g, q, &[bears, late], &[], first);
        assert_eq!(g.obj(first_card).zone, Zone::Exile);
        assert_eq!(g.obj(under).zone, Zone::Library, "the late one has no trigger");
        assert!(g.exiled_face_down(first_card));
        assert_eq!(g.obj(first_card).playable, Some((0, u32::MAX)));
        // No blue mana left: any color pays for it, on a later turn too.
        for x in named(&g, 0, "Island") {
            g.objects[x.0 as usize].tapped = true;
        }
        let zap = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(zap));
        act(&mut g, Action::Target(Target::Player(q)));
        assert!(g.legal_actions().contains(&Action::Cast(first_card)));
        settle(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.obj(first_card).playable, Some((0, u32::MAX)));
        fight(&mut g, q, &[bears], &[], first);
        assert_eq!(
            g.obj(under).zone,
            Zone::Hand,
            "drawn, not exiled: that was one turn"
        );
    }
}

// ---- Attacks and casts ----

/// Okoye's turn with `monarch` the monarch: her counter on the Bears, which attack seat `q`.
fn okoye(monarch: usize, q: usize) -> (Vec<i32>, bool) {
    let mut g = multi(4);
    let okoye = put(&mut g, 0, "Okoye, Mighty and Adored");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.monarch = Some((monarch, okoye));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    let mut trample = false;
    let c = change(&mut g, |g| {
        declare(g, q, &[bears]);
        settle(g);
        trample = g.keywords(bears).has(Keywords::TRAMPLE);
        advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
    });
    (c, trample)
}

#[test]
fn okoye_makes_you_the_monarch_and_strikes_at_the_monarch() {
    let mut g = multi(4);
    let card = hand(&mut g, 0, "Okoye, Mighty and Adored");
    cast_with(&mut g, card, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    assert_eq!(okoye(2, 2), (vec![0, 0, -6, 0], true), "double strike");
    assert_eq!(okoye(2, 1), (vec![0, -3, 0, 0], false), "not the monarch");
    assert_eq!(okoye(0, 2), (vec![0, 0, -3, 0], false), "you're the monarch");
}

#[test]
fn ride_the_avalanche_gives_the_next_spell_flash_and_counters() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (angel, bears) = (hand(&mut g, 0, "Serra Angel"), hand(&mut g, 0, "Grizzly Bears"));
    let ride = hand(&mut g, 0, "Ride the Avalanche");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::Cast(angel)));
    cast_with(&mut g, ride, first);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(angel)) && l.contains(&Action::Cast(bears)));
    act(&mut g, Action::Cast(angel));
    run(&mut g, pick(vec![obj(mine)]));
    assert_eq!(g.obj(mine).counters, 5, "Serra Angel's mana value");
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert!(
        !g.legal_actions().contains(&Action::Cast(bears)),
        "only the next spell"
    );
}

#[test]
fn a_second_ride_the_avalanche_is_the_firsts_next_spell() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (one, two) = (
        hand(&mut g, 0, "Ride the Avalanche"),
        hand(&mut g, 0, "Ride the Avalanche"),
    );
    cast_with(&mut g, one, first);
    cast_with(&mut g, two, pick(vec![obj(mine)]));
    assert_eq!(g.obj(mine).counters, 2);
    let zap = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, zap, pick(vec![Target::Player(1), obj(mine)]));
    assert_eq!(g.obj(mine).counters, 3, "the second one's next spell");
    turn_of(&mut g, 5, 0);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(mine).counters, 3, "both are used up");
}

// ---- The places in game/gr_pd.rs that work out flash themselves ----

/// At seat 0's beginning of combat, `make` having set up an older card and a spell of sorcery speed it
/// offers: nothing changes with the lane's hooks on, and `spell`'s offer comes with the Avalanche.
fn flash_only_with_avalanche(make: impl Fn(&mut Game) -> Action) {
    let mut g = game_with(2, 8);
    let offer = make(&mut g);
    assert!(g.legal_actions().contains(&offer), "at sorcery speed");
    let ride = hand(&mut g, 0, "Ride the Avalanche");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    let mut off = g.clone();
    off.w4c_delay.on = false;
    assert_eq!(off.legal_actions(), g.legal_actions());
    assert!(!g.legal_actions().contains(&offer));
    cast_with(&mut g, ride, first);
    assert!(g.legal_actions().contains(&offer));
}

#[test]
fn into_the_pit_is_unchanged_but_for_the_avalanche() {
    flash_only_with_avalanche(|g| {
        put(g, 0, "Into the Pit");
        let bears = put(g, 0, "Grizzly Bears");
        Action::CastWith(top(g, 0, "Serra Angel"), bears)
    });
}

#[test]
fn serra_paragon_is_unchanged_but_for_the_avalanche() {
    flash_only_with_avalanche(|g| {
        put(g, 0, "Serra Paragon");
        let bears = graveyard(g, 0, "Grizzly Bears");
        Action::CastFromGraveyardAs(bears, bolt_core::game::PARAGON_CAST)
    });
}

#[test]
fn the_tomb_of_aclazotz_is_unchanged_but_for_the_avalanche() {
    flash_only_with_avalanche(|g| {
        let journal = put(g, 0, "Tarrian's Journal // The Tomb of Aclazotz");
        act(g, Action::Activate(journal, 1));
        run(g, first);
        g.objects[journal.0 as usize].tapped = false;
        let bears = graveyard(g, 0, "Grizzly Bears");
        act(g, Action::Activate(journal, 0));
        run(g, first);
        Action::CastFromGraveyardAs(bears, bolt_core::game::TOMB_CAST)
    });
}

#[test]
fn web_slinging_is_unchanged_but_for_the_avalanche() {
    flash_only_with_avalanche(|g| {
        let peter = put(g, 0, "Peter Parker // Amazing Spider-Man");
        act(g, Action::Activate(peter, 0));
        settle(g);
        assert_eq!(g.def_of(peter).name, "Amazing Spider-Man");
        let tapped = put(g, 0, "Grizzly Bears");
        g.objects[tapped.0 as usize].tapped = true;
        Action::CastWith(hand(g, 0, "Captain Sisay"), tapped)
    });
}

// ---- Cards that waited for lanes p11, p1 and tokens ----

#[test]
fn together_forever_returns_the_card_to_its_owners_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (plain, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears"));
        g.objects[theirs.0 as usize].counters = 1;
        let forever = put(&mut g, 0, "Together Forever");
        act(&mut g, Action::Activate(forever, 0));
        assert_eq!(object_targets(&g), [theirs], "only a creature with a counter");
        run(&mut g, pick(vec![obj(theirs)]));
        bolt(&mut g, 0, obj(plain));
        assert_eq!(g.obj(plain).zone, Zone::Graveyard, "not that creature");
        bolt(&mut g, 0, obj(theirs));
        assert_eq!(g.obj(theirs).zone, Zone::Hand);
        assert!(g.players[q].hand.contains(&theirs), "its owner's hand");
    }
}

#[test]
fn together_forever_supports_two_creatures_and_ends_with_the_turn() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let forever = hand(&mut g, 0, "Together Forever");
    cast_with(&mut g, forever, pick(vec![obj(a), obj(b)]));
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
    activate(&mut g, forever, a);
    turn_of(&mut g, 4, 1);
    bolt(&mut g, 1, obj(a));
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "that was last turn");
}

#[test]
fn resurrection_orb_returns_the_card_to_its_owner_at_the_next_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let orb = put(&mut g, 0, "Resurrection Orb");
        let bears = stolen(&mut g, q, 0, "Grizzly Bears");
        equip_to(&mut g, orb, bears);
        assert!(g.keywords(bears).has(Keywords::LIFELINK));
        bolt(&mut g, 0, obj(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "not yet");
        advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "a trigger on the stack");
        settle(&mut g);
        let o = g.obj(bears);
        assert_eq!((g.turn, g.step), (3, Step::End));
        assert_eq!((o.zone, o.controller), (Zone::Battlefield, q));
        assert_eq!(g.obj(orb).attached_to, None);
    }
}

#[test]
fn resurrection_orb_returns_only_that_same_card() {
    let mut g = game2();
    let orb = put(&mut g, 0, "Resurrection Orb");
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    let bears = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, orb, bears);
    bolt(&mut g, 0, obj(bears));
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
}

#[test]
fn resurrection_orb_destroyed_with_its_creature_still_returns_it() {
    // Both leave at the same time, so the Orb sees its creature die (CR 603.10a).
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let orb = put(&mut g, 0, "Resurrection Orb");
        let (bears, other) = (
            stolen(&mut g, q, 0, "Grizzly Bears"),
            put(&mut g, q, "Grizzly Bears"),
        );
        equip_to(&mut g, orb, bears);
        let vengeance = hand(&mut g, 0, "Akroma's Vengeance");
        cast_with(&mut g, vengeance, first);
        for x in [orb, bears, other] {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
        settle(&mut g);
        let o = g.obj(bears);
        assert_eq!((g.turn, g.step), (3, Step::End));
        assert_eq!((o.zone, o.controller), (Zone::Battlefield, q));
        assert_eq!(g.obj(orb).zone, Zone::Graveyard);
        assert_eq!(g.obj(other).zone, Zone::Graveyard, "it wasn't equipped");
    }
}

#[test]
fn resurrection_orb_finds_a_commander_only_in_the_graveyard() {
    // Its owner may put a commander that died into the command zone (CR 903.9a); then it isn't the
    // card the Orb would return any more (CR 400.7).
    for n in [2, 4] {
        for to_command_zone in [true, false] {
            let mut g = multi(n);
            let bello = g.commanders[0].expect("a commander");
            let orb = put(&mut g, 0, "Resurrection Orb");
            cast_with(&mut g, bello, first);
            assert!(alive(&g, bello));
            equip_to(&mut g, orb, bello);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            let mut asked = 0;
            cast_with(&mut g, bolt, |g| match g.decision {
                Some(Decision::CommanderToCommandZone { card }) => {
                    assert_eq!(card, bello);
                    asked += 1;
                    if to_command_zone {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => Action::Target(obj(bello)),
            });
            assert_eq!(asked, 1);
            let (now, then) = if to_command_zone {
                (Zone::Command, Zone::Command)
            } else {
                (Zone::Graveyard, Zone::Battlefield)
            };
            assert_eq!(g.obj(bello).zone, now);
            advance(&mut g, |g| g.turn == 4);
            assert_eq!(g.obj(bello).zone, then, "{n} seats");
        }
    }
}

#[test]
fn the_sea_devils_make_salamanders_whose_hits_strike_a_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let saga = hand(&mut g, 0, "The Sea Devils");
        cast_with(&mut g, saga, first);
        let made = tokens(&g, 0, "Alien Salamander");
        assert_eq!(made.len(), 1);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
        assert_eq!(g.def_of(made[0]).colors, [false, false, false, false, true]);
        assert!(g.keywords(made[0]).has(Keywords::ISLANDWALK));
        let theirs = put(&mut g, q, "Grizzly Bears");
        // Yours, and at four seats another opponent's: never offered.
        let mut others = vec![put(&mut g, 0, "Grizzly Bears")];
        if n > 2 {
            others.push(put(&mut g, 1, "Grizzly Bears"));
        }
        turn_of(&mut g, 3 + n as u32, 0);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Alien Salamander").len(), 2);
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        settle(&mut g);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard, "sacrificed after III");
        declare(&mut g, q, &[made[0]]);
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(object_targets(&g), [theirs], "{n} seats");
        run(&mut g, pick(vec![obj(theirs)]));
        assert!(!alive(&g, theirs));
        assert!(others.iter().all(|&x| alive(&g, x)));
    }
}

/// Attacks with `a` at planeswalker `w` and with `at_player` at seat 0, on to the second main phase.
fn attack_walker(g: &mut Game, a: ObjId, w: ObjId, at_player: Option<ObjId>) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlaneswalker(a, w));
    if let Some(b) = at_player {
        let at = if g.multi_combat {
            Action::AttackPlayer(b, 0)
        } else {
            Action::Attack(b)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn vraska_destroys_what_hits_her_until_your_next_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let vraska = put(&mut g, 0, "Vraska the Unseen");
        g.objects[vraska.0 as usize].loyalty = 5;
        let (one, two) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears"));
        act(&mut g, Action::Loyalty(vraska, 0));
        settle(&mut g);
        assert_eq!(g.obj(vraska).loyalty, 6);
        turn_of(&mut g, 3 + q as u32, q);
        attack_walker(&mut g, one, vraska, Some(two));
        assert_eq!(g.obj(vraska).loyalty, 4);
        assert!(!alive(&g, one) && alive(&g, two), "only what hit Vraska");
        turn_of(&mut g, (3 + q + n) as u32, q); // your next turn has begun since: it's over
        attack_walker(&mut g, two, vraska, None);
        assert_eq!(g.obj(vraska).loyalty, 2);
        assert!(alive(&g, two), "{n} seats");
    }
}

#[test]
fn vraska_destroys_a_nonland_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vraska = put(&mut g, 0, "Vraska the Unseen");
        g.objects[vraska.0 as usize].loyalty = 5;
        let bears: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let hit = bears[n / 2 - 1];
        act(&mut g, Action::Loyalty(vraska, 1));
        assert_eq!(
            object_targets(&g).len(),
            n,
            "she and each opponent's Bears, no lands"
        );
        run(&mut g, pick(vec![obj(hit)]));
        for x in bears {
            assert_eq!(alive(&g, x), x != hit, "{n} seats");
        }
        assert_eq!(g.obj(vraska).loyalty, 2);
    }
}

#[test]
fn vraskas_assassin_makes_only_the_player_it_hits_lose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let vraska = put(&mut g, 0, "Vraska the Unseen");
        g.objects[vraska.0 as usize].loyalty = 7;
        act(&mut g, Action::Loyalty(vraska, 2));
        settle(&mut g);
        let made = tokens(&g, 0, "Assassin");
        assert_eq!(made.len(), 3);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));
        assert_eq!(g.def_of(made[0]).colors, [false, false, true, false, false]);
        turn_of(&mut g, 3 + n as u32, 0);
        declare(&mut g, q, &[made[0]]);
        advance(&mut g, |g| {
            g.is_over() || (g.step == Step::Main2 && g.items.is_empty())
        });
        if n == 2 {
            assert_eq!(g.result, Some(bolt_core::Outcome::Winner(0)));
        } else {
            assert!(
                g.has_left(q) && !g.is_over(),
                "that seat lost and the game goes on"
            );
            assert!((0..n).all(|p| p == q || !g.has_left(p)));
        }
    }
}
