//! Cards push 3, desktop lane D1. Scripts in src/scripts/w3_d1.rs. Helpers copied from
//! tests/w2_l8.rs and tests/w2_l6.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// The active player attacks with `attackers`; stops once they're declared.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the second main phase with no blocks, answering anything asked with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Attacks with `attackers`, unblocked, through combat damage, saying yes to any "may".
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    to_main2(g, yes_or_first);
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_lane_w3_d1_card_is_supported() {
    // Already supported at 941c7868: Skyhunter Skirmisher (keywords only).
    supported("Skyhunter Skirmisher");
    // Parked, what each one needs:
    // Lossarnach Captain: a "Human Soldier" token, white, 1/1 (t.human_soldier is colourless).
    // Midnight Angel Armor: a "Soldier" token, white, 1/1 (t.soldier is colourless).
    // Ulasht, the Hate Seed: a "Saproling" token, green, 1/1 (t.saproling is colourless).
    // Pillar of Origins: chosen-type mana that pays only creature spells of that type (the engine's also
    // pays that type's abilities, and generic costs of other creature spells).
    // @PARKS@
    for name in bolt_cards::scripts::W3_D1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn monk_idealist_returns_only_your_enchantment_card() {
    let mut g = game2();
    let e = graveyard(&mut g, 0, "Glorious Anthem");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Glorious Anthem");
    let m = hand(&mut g, 0, "Monk Idealist");
    cast_with(&mut g, m, |g| {
        assert_eq!(object_targets(g), vec![e]);
        Action::Target(obj(e))
    });
    assert_eq!(g.obj(e).zone, Zone::Hand);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn ray_fillet_evolves_and_draws_for_creatures_with_counters() {
    let mut g = game2();
    let ray = put(&mut g, 0, "Ray Fillet, Wave Warrior");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let small = hand(&mut g, 0, "Llanowar Elves"); // 1/1: greater power than 0
    cast_with(&mut g, small, first);
    assert_eq!(g.obj(ray).counters, 1);
    let ape = hand(&mut g, 0, "Llanowar Elves"); // 1/1 beside 1/3: neither is greater
    cast_with(&mut g, ape, first);
    assert_eq!(g.obj(ray).counters, 1);
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[ray, plain]);
    assert_eq!(life(&g)[1], 37);
    assert_eq!(hand_len(&g, 0), before + 1, "only Ray has a counter");
}

#[test]
fn niblis_of_frost_freezes_on_instants_and_sorceries_only() {
    let mut g = game2();
    let n = put(&mut g, 0, "Niblis of Frost");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.power(n), 4, "prowess");
    assert!(!g.obj(bear).tapped, "an artifact is no instant or sorcery");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&mine), "an opponent's creature");
        Action::Target(obj(bear))
    });
    assert_eq!(g.power(n), 5);
    assert!(g.obj(bear).tapped);
    turn_of(&mut g, 4, 1);
    assert!(
        g.obj(bear).tapped,
        "it doesn't untap in its controller's next untap step"
    );
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(bear).tapped);
}

#[test]
fn traumatic_visions_counters_or_landcycles() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Traumatic Visions");
    act(&mut g, Action::Cast(bear));
    cast_with(&mut g, v, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let w = hand(&mut g, 0, "Traumatic Visions");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(g.obj(w).zone, Zone::Graveyard, "discarded");
    assert_eq!(hand_len(&g, 0), before, "a basic land replaced it");
    assert!(g.players[0].hand.iter().any(|&c| g.def_of(c).name == "Plains"));
}

#[test]
fn aethersnipe_bounces_and_evoke_sacrifices_it() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Aethersnipe");
    act(&mut g, Action::CastAlternative(a));
    run(&mut g, |g| {
        let l = object_targets(g);
        if l.is_empty() {
            return first(g);
        }
        assert!(l.iter().all(|&x| !g.types_of(x).land), "nonland only");
        Action::Target(obj(bear))
    });
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "evoked");
    let b = hand(&mut g, 0, "Aethersnipe");
    let ring = put(&mut g, 1, "Sol Ring");
    cast_with(&mut g, b, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "cast for its mana cost");
}

#[test]
fn dragonlord_ojutai_is_hexproof_untapped_and_looks_at_three() {
    let mut g = game2();
    let o = put(&mut g, 0, "Dragonlord Ojutai");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&o), "untapped: hexproof");
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g);
    let want = on_top(&mut g, 0, "Grizzly Bears");
    let (cards, held) = (lib(&g, 0), hand_len(&g, 0));
    declare(&mut g, &[o]);
    assert!(g.obj(o).tapped);
    let zap = hand(&mut g, 1, "Lightning Bolt");
    while g.pending != Pending::Priority(1) {
        step(&mut g);
    }
    act(&mut g, Action::Cast(zap));
    assert!(object_targets(&g).contains(&o), "tapped: no hexproof");
    act(&mut g, Action::Target(Target::Player(0)));
    settle(&mut g);
    to_main2(&mut g, |g| {
        if can(g, Action::Pick(want)) {
            Action::Pick(want)
        } else {
            first(g)
        }
    });
    assert_eq!(life(&g)[1], 35);
    assert_eq!(g.obj(want).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), held + 1);
    assert_eq!(lib(&g, 0), cards - 1, "the other two stay in the library");
}

#[test]
fn ravenous_baloth_eats_beasts_only() {
    let mut g = game2();
    let b = put(&mut g, 0, "Ravenous Baloth");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(b, 0, bear)));
    act(&mut g, Action::ActivateWith(b, 0, b));
    settle(&mut g);
    assert_eq!(life(&g)[0], 44);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "a Bear isn't a Beast");
}

#[test]
fn glademuse_draws_for_whoever_casts_off_turn() {
    let mut g = game2();
    put(&mut g, 0, "Glademuse");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    let h = [hand_len(&g, 0), hand_len(&g, 1)];
    cast_with(&mut g, mine, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), h[0] - 1, "their own turn: no card");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, theirs, pick(vec![Target::Player(0)]));
    assert_eq!(
        hand_len(&g, 1),
        h[1],
        "the opponent cast it on your turn and drew"
    );
    turn_of(&mut g, 4, 1);
    let again = hand(&mut g, 0, "Lightning Bolt");
    let before = hand_len(&g, 0);
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, again, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), before, "you, on their turn");
}

#[test]
fn deepfathom_skulker_draws_and_makes_a_creature_unblockable() {
    let mut g = game2();
    let s = put(&mut g, 0, "Deepfathom Skulker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.colors_of(s), [false; 5], "devoid");
    assert!(!can(&g, Action::Activate(s, 0)), "no source of {{C}}");
    put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(s).has(Keywords::UNBLOCKABLE));
    let before = hand_len(&g, 0);
    attack_with(&mut g, &[s, bear]);
    assert_eq!(hand_len(&g, 0), before + 2, "one for each creature");
}

#[test]
fn righteous_confluence_mixes_and_repeats_modes() {
    // Modes in order of the sets: 000 001 002 011 012 022 111 112 122 222.
    let mut g = game_with(2, 10);
    let a = put(&mut g, 1, "Glorious Anthem");
    let b = put(&mut g, 1, "Glorious Anthem");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Righteous Confluence");
    act(&mut g, Action::CastModal(c, 4)); // a Knight, an exile, 5 life
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&bear), "enchantments only");
        Action::Target(obj(a))
    });
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE) && g.power(k[0]) == 2 && g.colors_of(k[0])[0]);
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], 45);
    let d = hand(&mut g, 0, "Righteous Confluence");
    act(&mut g, Action::CastModal(d, 9));
    settle(&mut g);
    assert_eq!(life(&g)[0], 60, "5 life three times");
}

/// Timin enters under seat 0 in an `n`-seat game with a Rhoda in every library; the trigger targets
/// seat `q`, who takes the card or not. Returns the game and each seat's Rhoda.
fn timin_targets(n: usize, q: usize, take: bool) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let rhodas: Vec<ObjId> = (0..n)
        .map(|p| on_top(&mut g, p, "Rhoda, Geist Avenger"))
        .collect();
    let t = hand(&mut g, 0, "Timin, Youthful Geist");
    let size = lib(&g, q);
    act(&mut g, Action::Cast(t));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "its controller chooses the player"
    );
    for p in 0..n {
        assert!(
            can(&g, Action::Target(Target::Player(p))),
            "target player: any seat"
        );
    }
    act(&mut g, Action::Target(Target::Player(q)));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(q), "the target player decides");
    let mut offered = g.legal_actions();
    offered.retain(|a| matches!(a, Action::Pick(_)));
    assert_eq!(
        offered,
        vec![Action::Pick(rhodas[q])],
        "only Rhoda, from their own library"
    );
    assert!(can(&g, Action::No));
    act(&mut g, if take { Action::Pick(rhodas[q]) } else { Action::No });
    settle(&mut g);
    for (p, &r) in rhodas.iter().enumerate() {
        let want = if take && p == q { Zone::Hand } else { Zone::Library };
        assert_eq!((g.obj(r).zone, g.obj(r).owner), (want, p));
        assert_eq!(g.players[p].hand.contains(&r), want == Zone::Hand);
    }
    assert_eq!(lib(&g, q), size - take as usize);
    (g, rhodas)
}

#[test]
fn timin_partner_with_searches_the_target_players_library() {
    timin_targets(2, 1, true); // an opponent; your own copy stays put
    timin_targets(2, 0, true); // yourself
}

#[test]
fn timin_partner_with_may_be_declined() {
    timin_targets(2, 1, false);
    timin_targets(2, 0, false);
}

#[test]
fn timin_partner_with_at_four_seats() {
    for q in 0..4 {
        timin_targets(4, q, true);
    }
    timin_targets(4, 2, false);
}

#[test]
fn timin_taps_up_to_one_creature_each_combat() {
    let mut g = game2();
    put(&mut g, 0, "Timin, Youthful Geist");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_main2(&mut g, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped, "on your turn");
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(bear).tapped);
    to_main2(&mut g, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped, "each combat, theirs too");
    turn_of(&mut g, 6, 1);
    let mut asked = false;
    to_main2(&mut g, |g| {
        asked |= can(g, Action::Target(obj(bear))) && can(g, Action::No);
        no_or_first(g)
    });
    assert!(asked && !g.obj(bear).tapped, "up to one: none");
}
