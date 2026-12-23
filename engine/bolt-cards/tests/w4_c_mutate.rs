//! Push 4 core, lane mutate: mutate and merged permanents (engine: bolt-core game/w4c_mutate.rs). Scripts in
//! src/scripts/w4_c_mutate.rs. Helpers copied from tests/w3_d9.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// `p`'s untapped lands (what's left to pay with).
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 attacks (the player on the left) with `who`; stops with the attack triggers waiting.
fn attack_with(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Everything unblocked, to the second main phase.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Passes until blockers are declared (or combat ends without them).
fn to_blocks_or_main2(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
        act(g, Action::PassPriority);
    }
}

fn can_block(g: &Game, id: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Block { blocker, .. } if blocker == id))
}

/// Goes to the active player's declare attackers and reads whether `id` may attack.
fn can_attack(g: &mut Game, id: ObjId) -> bool {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 {
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Attack(x) | Action::AttackPlayer(x, _) if x == id))
}

/// `advance`, saying yes to every "you may".
fn advance_yes(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// Player `p`, whose turn it is, attacks with `a` alone.
fn attack_as(g: &mut Game, p: usize, a: ObjId) {
    while g.pending != Pending::DeclareAttackers(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
}

fn untap_lands(g: &mut Game, p: usize) {
    for l in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(l).land {
            g.objects[l.0 as usize].tapped = false;
        }
    }
}

// ---- Helpers for this lane ----

const GEM: &str = "Gemrazer";
const BEAR: &str = "Grizzly Bears";

fn act_find(g: &Game, f: impl Fn(&Action) -> bool) -> Action {
    let l = g.legal_actions();
    *l.iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("not offered: {l:?}"))
}

/// Answers `Mode` for on top or underneath, the given targets in order of preference, else the first
/// legal action.
fn answers(on_top: bool, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::W4cMutateTopOrBottom { .. })) {
            assert_eq!(l, vec![Action::Mode(0), Action::Mode(1)]);
            return Action::Mode(if on_top { 0 } else { 1 });
        }
        want.iter()
            .flat_map(|&x| [Action::Target(obj(x)), Action::Pick(x)])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Seat 0 casts `card` for its mutate cost onto `host` and resolves everything.
fn mutate_with(g: &mut Game, card: ObjId, host: ObjId, on_top: bool, want: Vec<ObjId>) {
    untap_lands(g, 0);
    act(g, Action::CastAlternative(card));
    act(g, Action::Target(obj(host)));
    run(g, answers(on_top, want));
    g.check_invariants().unwrap();
}

fn mutate(g: &mut Game, card: ObjId, host: ObjId, on_top: bool) {
    mutate_with(g, card, host, on_top, vec![]);
}

fn cast_at(g: &mut Game, name: &str, target: ObjId) {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    cast_with(g, c, answers(true, vec![target]));
    g.check_invariants().unwrap();
}

fn triggers(g: &Game, id: ObjId) -> usize {
    g.def_of(id).triggers.len()
}

fn merged(g: &Game, id: ObjId) -> bool {
    g.w4cmut.piles.iter().any(|p| p.host == id)
}

/// The names of `p`'s real cards in `zone`, sorted.
fn cards_in(g: &Game, p: usize, zone: Zone) -> Vec<String> {
    let mut v: Vec<String> = g
        .objects
        .iter()
        .filter(|o| o.owner == p && o.zone == zone && !g.is_token(o.id))
        .map(|o| g.defs[o.def].name.clone())
        .filter(|n| !["Plains", "Island", "Swamp", "Mountain", "Forest"].contains(&n.as_str()))
        .collect();
    v.sort();
    v
}

fn both(a: &str, b: &str) -> Vec<String> {
    let mut v = vec![a.to_string(), b.to_string()];
    v.sort();
    v
}

/// A game where seat 0's commander is `name`, with its owner asked about the command zone.
fn game_commander(n: usize, name: &str) -> (Game, ObjId) {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { name } else { "Ms. Bumbleflower" })])
        .collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 0, land);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    let c = g.commanders[0].unwrap();
    (g, c)
}

/// Plays on (nobody attacks) to seat `q`'s first main phase of turn `turn`, through every step.
fn play_to(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        g.turn == turn && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

// ---- The cards ----

#[test]
fn every_lane_w4_c_mutate_card_is_supported() {
    // Everquill Phoenix: [needs:token=Feather] a red artifact token named Feather with "{1}, Sacrifice this token: Return target Phoenix card from your graveyard to the battlefield tapped."
    for &name in bolt_cards::scripts::W4_C_MUTATE_SCRIPTED {
        supported(name);
        let d = &set("CMD").unwrap().defs[cid(name)];
        assert!(d.mana_ext.w4c_mutate.mutate && d.alt_cost.is_some(), "{name}");
        // What a merged permanent adds from a card with mutate (game/w4c_mutate.rs, `add_abilities`).
        assert!(d.activated.is_empty() && d.statics.is_empty(), "{name}");
        assert!(
            d.back.is_none() && d.mana.is_none() && d.spell.is_none(),
            "{name}"
        );
        assert!(d.types.creature && d.power > 0, "{name}");
    }
}

#[test]
fn on_top_the_new_card_shows_and_the_old_ones_abilities_stay() {
    let mut g = game2();
    let host = put(&mut g, 0, "Solemn Simulacrum");
    g.objects[host.0 as usize].counters = 1;
    let own = triggers(&g, host);
    let gem = hand(&mut g, 0, GEM);
    let zcc = g.obj(host).zcc;
    mutate(&mut g, gem, host, true);
    let o = g.obj(host);
    assert_eq!(
        (o.zcc, o.zone, o.counters, o.since_turn),
        (zcc, Zone::Battlefield, 1, 0)
    );
    assert_eq!(
        o.def,
        cid(GEM),
        "the card table index the encoder reads is the top card's"
    );
    let d = g.def_of(host);
    assert_eq!(d.name, GEM);
    assert!(!d.types.artifact && d.types.creature);
    assert!(g.has_subtype(host, "Beast") && !g.has_subtype(host, "Golem"));
    assert_eq!((g.power(host), g.toughness(host)), (5, 5));
    assert!(g.keywords(host).has(Keywords::REACH) && g.keywords(host).has(Keywords::TRAMPLE));
    assert_eq!(triggers(&g, host), own + 1);
    assert_eq!(g.obj(gem).zone, Zone::Gone);
    // It dies once, as one permanent: Solemn's "draw a card" is still there.
    let before = hand_len(&g, 0);
    let murder = hand(&mut g, 0, "Murder");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(host)));
    run(&mut g, yes_or_first);
    assert_eq!(hand_len(&g, 0), before + 1);
    let mut want = both(GEM, "Solemn Simulacrum");
    want.insert(1, "Murder".into());
    assert_eq!(cards_in(&g, 0, Zone::Graveyard), want);
    assert!(!merged(&g, host) && g.def_of(host).name == "Solemn Simulacrum");
    assert_eq!(triggers(&g, host), own);
    g.check_invariants().unwrap();
}

#[test]
fn underneath_the_old_card_shows_with_the_new_ones_abilities() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    g.objects[bear.0 as usize].damage = 1;
    g.objects[bear.0 as usize].tapped = true;
    let ring = put(&mut g, 1, "Sol Ring");
    let gem = hand(&mut g, 0, GEM);
    let lands = {
        untap_lands(&mut g, 0);
        untapped_lands(&g, 0)
    };
    act(&mut g, Action::CastAlternative(gem));
    act(&mut g, Action::Target(obj(bear)));
    assert_eq!(
        untapped_lands(&g, 0),
        lands - 3,
        "its mutate cost, {{1}}{{G}}{{G}}"
    );
    run(&mut g, answers(false, vec![ring]));
    assert_eq!(g.def_of(bear).name, BEAR);
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2));
    assert_eq!((g.obj(bear).damage, g.obj(bear).tapped), (1, true));
    assert!(g.keywords(bear).has(Keywords::REACH) && g.keywords(bear).has(Keywords::TRAMPLE));
    // Gemrazer: destroy target artifact or enchantment an opponent controls.
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    // It's the same creature: it can attack though Gemrazer came this turn.
    g.objects[bear.0 as usize].tapped = false;
    assert!(can_attack(&mut g, bear));
}

#[test]
fn only_a_non_human_creature_the_spells_owner_owns() {
    let mut g = multi(4);
    let gem = hand(&mut g, 0, GEM);
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(gem)),
        "nothing to mutate onto"
    );
    assert!(g.legal_actions().contains(&Action::Cast(gem)));
    let human = put(&mut g, 0, "Eternal Witness");
    let theirs = put(&mut g, 2, BEAR);
    let stolen = put(&mut g, 2, BEAR);
    g.objects[stolen.0 as usize].controller = 0;
    assert!(!g.legal_actions().contains(&Action::CastAlternative(gem)));
    let bear = put(&mut g, 0, BEAR);
    let lent = put(&mut g, 0, BEAR);
    g.objects[lent.0 as usize].controller = 2;
    act(&mut g, Action::CastAlternative(gem));
    let t = object_targets(&g);
    assert!(t.contains(&bear) && t.contains(&lent));
    assert!(!t.contains(&human) && !t.contains(&theirs) && !t.contains(&stolen));
    // Onto one an opponent controls: it's theirs, and so is the trigger.
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Target(obj(lent)));
    run(&mut g, answers(true, vec![ring]));
    assert_eq!((g.obj(lent).controller, g.def_of(lent).name.as_str()), (2, GEM));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    g.move_card(lent, Zone::Graveyard);
    assert!(cards_in(&g, 0, Zone::Graveyard).contains(&GEM.to_string()));
    assert!(cards_in(&g, 2, Zone::Graveyard).is_empty());
}

#[test]
fn an_illegal_target_makes_it_an_ordinary_creature_spell() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let ring = put(&mut g, 1, "Sol Ring");
    let gem = hand(&mut g, 0, GEM);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::CastAlternative(gem));
    act(&mut g, Action::Target(obj(bear)));
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(bear)));
    run(&mut g, first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(gem).zone, Zone::Battlefield);
    assert_eq!(g.obj(gem).since_turn, g.turn);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield, "it didn't mutate");
    assert!(g.w4cmut.piles.is_empty());
    g.check_invariants().unwrap();
}

#[test]
fn a_countered_mutating_spell_goes_to_the_graveyard() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    let no = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::CastAlternative(gem));
    act(&mut g, Action::Target(obj(bear)));
    act(&mut g, Action::Cast(no));
    run(&mut g, answers(true, vec![gem]));
    assert_eq!(g.obj(gem).zone, Zone::Graveyard);
    assert!(!merged(&g, bear));
    g.check_invariants().unwrap();
}

#[test]
fn every_component_that_says_so_triggers_each_time() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    let recluse = hand(&mut g, 0, "Glowstone Recluse");
    let gore = hand(&mut g, 0, "Insatiable Hemophage");
    let n = hand_len(&g, 0);
    mutate(&mut g, heron, bear, true);
    assert_eq!(hand_len(&g, 0), n, "one cast, one drawn");
    mutate(&mut g, recluse, bear, false);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.def_of(bear).name, "Dreamtail Heron");
    assert_eq!(g.obj(bear).counters, 2);
    let was = life(&g);
    mutate(&mut g, gore, bear, true);
    // Mutated three times: X is 3 for each opponent, and 3 for the controller.
    let now = life(&g);
    assert_eq!(now[0], was[0] + 3);
    for q in 1..4 {
        assert_eq!(now[q], was[q] - 3);
    }
    assert_eq!(g.obj(bear).counters, 4);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(
        (g.power(bear), g.def_of(bear).name.as_str()),
        (7, "Insatiable Hemophage")
    );
    assert!(g.keywords(bear).has(Keywords::FLYING) && g.keywords(bear).has(Keywords::DEATHTOUCH));
    cast_at(&mut g, "Unsummon", bear);
    for c in [bear, heron, recluse, gore] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
    }
}

#[test]
fn a_mutate_trigger_still_resolves_after_the_permanent_dies() {
    for token in [false, true] {
        let mut g = multi(4);
        let host = if token {
            let beast = set("CMD")
                .unwrap()
                .defs
                .iter()
                .position(|d| d.token && d.name == "Beast");
            let id = g.add_card(0, beast.unwrap(), Zone::Battlefield);
            g.objects[id.0 as usize].since_turn = 0;
            id
        } else {
            put(&mut g, 0, BEAR)
        };
        let gore = hand(&mut g, 0, "Insatiable Hemophage");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::CastAlternative(gore));
        act(&mut g, Action::Target(obj(host)));
        while g.decision.is_none() {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Mode(0));
        assert_eq!(g.items.len(), 1, "the trigger");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(host)));
        let was = life(&g);
        run(&mut g, first);
        assert_eq!(life(&g)[2], was[2] - 1);
        let gy = cards_in(&g, 0, Zone::Graveyard);
        assert!(gy.contains(&"Insatiable Hemophage".to_string()), "{gy:?}");
        assert_eq!(gy.contains(&BEAR.to_string()), !token);
        g.check_invariants().unwrap();
    }
}

#[test]
fn cavern_whisperer_and_chittering_harvester_hit_each_opponent() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    for p in 1..4 {
        hand(&mut g, p, "Sol Ring");
        put(&mut g, p, BEAR);
    }
    let w = hand(&mut g, 0, "Cavern Whisperer");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    mutate(&mut g, w, bear, false);
    assert!(g.keywords(bear).has(Keywords::MENACE));
    for p in 1..4 {
        assert_eq!(hand_len(&g, p), hands[p] - 1);
    }
    let h = hand(&mut g, 0, "Chittering Harvester");
    mutate(&mut g, h, bear, true);
    for p in 1..4 {
        assert!(named(&g, p, BEAR).is_empty());
        assert_eq!(
            hand_len(&g, p),
            hands[p] - 2,
            "the Whisperer underneath triggered again"
        );
    }
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn sawtusk_demolisher_gives_the_beast_to_the_permanents_controller() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let ring = put(&mut g, 1, "Sol Ring");
    g.objects[ring.0 as usize].controller = 2; // owned by 1, controlled by 2
    let saw = hand(&mut g, 0, "Sawtusk Demolisher");
    mutate_with(&mut g, saw, bear, true, vec![ring]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Beast").len()).collect();
    assert_eq!(made, vec![0, 0, 1, 0]);
    let t = tokens(&g, 2, "Beast")[0];
    assert_eq!((g.power(t), g.toughness(t)), (3, 3));
}

#[test]
fn trumpeting_gnarr_makes_a_beast() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let gnarr = hand(&mut g, 0, "Trumpeting Gnarr");
    mutate(&mut g, gnarr, bear, true);
    assert_eq!(tokens(&g, 0, "Beast").len(), 1);
}

#[test]
fn boneyard_lurker_and_migratory_greathorn_fetch() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let spell = graveyard(&mut g, 0, "Murder");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let lurker = hand(&mut g, 0, "Boneyard Lurker");
    act(&mut g, Action::CastAlternative(lurker));
    act(&mut g, Action::Target(obj(bear)));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(1));
    assert_eq!(object_targets(&g), vec![ring], "a permanent card");
    act(&mut g, Action::Target(obj(ring)));
    run(&mut g, first);
    assert_eq!(
        (g.obj(ring).zone, g.obj(spell).zone),
        (Zone::Hand, Zone::Graveyard)
    );
    let horn = hand(&mut g, 0, "Migratory Greathorn");
    let lands = named(&g, 0, "Plains").len();
    mutate(&mut g, horn, bear, true);
    let now = named(&g, 0, "Plains");
    assert_eq!(now.len(), lands + 1);
    assert!(g.obj(*now.last().unwrap()).tapped);
}

#[test]
fn souvenir_snatcher_keeps_the_artifact() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let ring = put(&mut g, 2, "Sol Ring");
    let golem = put(&mut g, 2, "Solemn Simulacrum");
    let bird = hand(&mut g, 0, "Souvenir Snatcher");
    mutate_with(&mut g, bird, bear, true, vec![golem, ring]);
    assert_eq!((g.obj(ring).controller, g.obj(golem).controller), (0, 2));
    cast_at(&mut g, "Murder", bear);
    play_to(&mut g, 5, 2);
    assert_eq!(g.obj(ring).controller, 0, "for as long as it stays");
}

#[test]
fn pouncing_shoreshark_has_flash_and_may_bounce() {
    for bounce in [true, false] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, BEAR);
        let theirs = put(&mut g, 2, BEAR);
        let shark = hand(&mut g, 0, "Pouncing Shoreshark");
        turn_of(&mut g, 5, 2);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::CastAlternative(shark));
        act(&mut g, Action::Target(obj(bear)));
        run(&mut g, |g| match g.decision {
            Some(Decision::W4cMutateTopOrBottom { .. }) => Action::Mode(0),
            _ if bounce => yes_or_first(g),
            _ => no_or_first(g),
        });
        let want = if bounce { Zone::Hand } else { Zone::Battlefield };
        assert_eq!(g.obj(theirs).zone, want);
        assert_eq!(g.def_of(bear).name, "Pouncing Shoreshark");
    }
}

#[test]
fn archipelagore_taps_up_to_x_for_a_turn() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, BEAR)).collect();
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, bear, true);
    let whale = hand(&mut g, 0, "Archipelagore");
    // The second time it mutates: up to two targets.
    mutate_with(&mut g, whale, bear, true, theirs.clone());
    let tapped = |g: &Game| theirs.iter().filter(|&&x| g.obj(x).tapped).count();
    assert_eq!(tapped(&g), 2);
    play_to(&mut g, 5, 2);
    assert_eq!(
        tapped(&g),
        2,
        "they don't untap during their controller's next untap step"
    );
    play_to(&mut g, 9, 2);
    assert_eq!(tapped(&g), 0);
}

#[test]
fn auspicious_starrix_puts_x_permanents_in() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, bear, true);
    let under = on_top(&mut g, 0, "Serra Angel");
    let ring = on_top(&mut g, 0, "Sol Ring");
    let spell = on_top(&mut g, 0, "Murder");
    let elk = hand(&mut g, 0, "Auspicious Starrix");
    // The Heron's card would change the library: Starrix's trigger goes on the stack last, so first.
    mutate(&mut g, elk, bear, true);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    let gone = [under, spell].map(|c| g.obj(c).zone);
    assert!(
        gone.contains(&Zone::Battlefield) || gone.contains(&Zone::Hand),
        "{gone:?}"
    );
    assert_eq!(
        cards_in(&g, 0, Zone::Exile).len() + usize::from(gone[1] == Zone::Hand),
        1
    );
}

#[test]
fn illuna_puts_a_nonland_permanent_in_play_or_in_hand() {
    for play in [true, false] {
        let mut g = game2();
        let bear = put(&mut g, 0, BEAR);
        let angel = on_top(&mut g, 0, "Serra Angel");
        let land = on_top(&mut g, 0, "Island");
        let spell = on_top(&mut g, 0, "Murder");
        let illuna = hand(&mut g, 0, "Illuna, Apex of Wishes");
        act(&mut g, Action::CastAlternative(illuna));
        act(&mut g, Action::Target(obj(bear)));
        run(&mut g, |g| match g.decision {
            Some(Decision::W4cMutateFieldOrHand { card }) => {
                assert_eq!(card, angel);
                assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
                Action::Mode(if play { 0 } else { 1 })
            }
            _ => first(g),
        });
        let want = if play { Zone::Battlefield } else { Zone::Hand };
        assert_eq!(g.obj(angel).zone, want);
        assert_eq!((g.obj(land).zone, g.obj(spell).zone), (Zone::Exile, Zone::Exile));
        assert!(g.keywords(bear).has(Keywords::FLYING) && g.keywords(bear).has(Keywords::TRAMPLE));
    }
}

#[test]
fn mindleecher_plays_the_top_card_of_every_opponent() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let a = on_top(&mut g, 1, "Island");
    let b = on_top(&mut g, 2, "Sol Ring");
    let c = on_top(&mut g, 3, BEAR);
    let leech = hand(&mut g, 0, "Mindleecher");
    mutate(&mut g, leech, bear, true);
    for x in [a, b, c] {
        assert_eq!(g.obj(x).zone, Zone::Exile);
        assert!(g.exiled_face_down(x));
    }
    untap_lands(&mut g, 0);
    act(&mut g, Action::PlayLand(a));
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!((g.obj(a).controller, g.obj(b).controller), (0, 0));
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    // As long as they remain exiled: a later turn, with the creature gone.
    cast_at(&mut g, "Murder", bear);
    play_to(&mut g, 7, 0);
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn nethroi_returns_targets_with_total_power_ten() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let six = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let four = graveyard(&mut g, 0, "Serra Angel");
    let two = graveyard(&mut g, 0, BEAR);
    let nethroi = hand(&mut g, 0, "Nethroi, Apex of Death");
    act(&mut g, Action::CastAlternative(nethroi));
    act(&mut g, Action::Target(obj(bear)));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(0));
    assert_eq!(object_targets(&g).len(), 3);
    act(&mut g, Action::Target(obj(six)));
    act(&mut g, Action::Target(obj(four)));
    assert!(!object_targets(&g).contains(&two), "6 + 4 + 2 is over 10");
    run(&mut g, first);
    let zones = [six, four, two].map(|c| g.obj(c).zone);
    assert_eq!(zones, [Zone::Battlefield, Zone::Battlefield, Zone::Graveyard]);
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn otrimi_returns_a_creature_card_with_mutate() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let plain = graveyard(&mut g, 0, "Serra Angel");
    let gem = graveyard(&mut g, 0, GEM);
    let otrimi = hand(&mut g, 0, "Otrimi, the Ever-Playful");
    mutate(&mut g, otrimi, bear, false); // the Bears with Otrimi's abilities
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(
        (g.obj(gem).zone, g.obj(plain).zone),
        (Zone::Hand, Zone::Graveyard)
    );
}

#[test]
fn brokkos_is_cast_from_the_graveyard_only_by_mutating() {
    let mut g = game2();
    let brokkos = graveyard(&mut g, 0, "Brokkos, Apex of Forever");
    let of = |g: &Game| -> Vec<Action> {
        let all = g.legal_actions().into_iter();
        all.filter(|a| format!("{a:?}").contains(&format!("{brokkos:?}")))
            .collect()
    };
    assert!(of(&g).is_empty(), "nothing to mutate onto");
    let bear = put(&mut g, 0, BEAR);
    assert_eq!(of(&g), vec![Action::CastAlternative(brokkos)]);
    mutate(&mut g, brokkos, bear, true);
    assert_eq!(
        (g.def_of(bear).name.as_str(), g.power(bear)),
        ("Brokkos, Apex of Forever", 6)
    );
    cast_at(&mut g, "Murder", bear);
    assert_eq!(g.obj(brokkos).zone, Zone::Graveyard);
    let other = put(&mut g, 0, "Serra Angel");
    untap_lands(&mut g, 0);
    assert_eq!(of(&g), vec![Action::CastAlternative(brokkos)]);
    mutate(&mut g, brokkos, other, false);
    assert!(g.keywords(other).has(Keywords::TRAMPLE));
}

// ---- Commanders ----

#[test]
fn a_merged_permanent_with_a_commander_in_it_is_a_commander() {
    for name in [
        "Otrimi, the Ever-Playful",
        "Illuna, Apex of Wishes",
        "Nethroi, Apex of Death",
        "Brokkos, Apex of Forever",
    ] {
        for on_top in [true, false] {
            let (mut g, cmd) = game_commander(4, name);
            g.commander_choice = true;
            let bear = put(&mut g, 0, BEAR);
            mutate(&mut g, cmd, bear, on_top);
            assert!(g.is_commander(bear), "{name} {on_top}");
            assert_eq!(g.commanders[0], Some(bear));
            let shown = if on_top { name } else { BEAR };
            assert_eq!(g.def_of(bear).name, shown);
            // Combat damage from it is commander damage.
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                act(&mut g, Action::PassPriority);
            }
            let power = g.power(bear);
            act(&mut g, Action::AttackPlayer(bear, 2));
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
            assert!(g.commander_damage_from.contains(&(bear, 2, power)));
            // It dies: only the commander card may go to the command zone.
            cast_at_yes(&mut g, "Murder", bear);
            assert_eq!(cards_in(&g, 0, Zone::Command), vec![name.to_string()]);
            assert!(cards_in(&g, 0, Zone::Graveyard).contains(&BEAR.to_string()));
            // Cast again, for {2} more (CR 903.8), its mutate cost included.
            let again = g.commanders[0].unwrap();
            let host = put(&mut g, 0, BEAR);
            untap_lands(&mut g, 0);
            let lands = untapped_lands(&g, 0);
            let cost = g.defs[cid(name)].alt_cost.unwrap().0.mana_value() as usize;
            act(&mut g, Action::CastAlternative(again));
            act(&mut g, Action::Target(obj(host)));
            assert_eq!(untapped_lands(&g, 0), lands - cost - 2, "{name}");
            run(&mut g, answers(true, vec![]));
            assert_eq!(g.commanders[0], Some(host));
            g.check_invariants().unwrap();
        }
    }
}

fn cast_at_yes(g: &mut Game, name: &str, target: ObjId) {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(target)));
    run(g, yes_or_first);
}

#[test]
fn a_commander_mutated_onto_stays_itself_and_each_card_goes_its_own_way() {
    for choice in [true, false] {
        let (mut g, cmd) = game_commander(4, "Nethroi, Apex of Death");
        g.commander_choice = choice;
        act(&mut g, Action::Cast(cmd));
        settle(&mut g);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, cmd, true);
        assert!(g.is_commander(cmd) && g.def_of(cmd).name == GEM);
        cast_at_yes(&mut g, "Swords to Plowshares", cmd);
        assert_eq!(cards_in(&g, 0, Zone::Command), vec!["Nethroi, Apex of Death"]);
        assert_eq!(cards_in(&g, 0, Zone::Exile), vec![GEM]);
        // Which of the two ids is the commander is the engine's business; it's the one in the command zone.
        let commander = g.commanders[0].unwrap();
        assert!([cmd, gem].contains(&commander));
        assert_eq!(g.obj(commander).zone, Zone::Command);
        assert_eq!(g.def_of(commander).name, "Nethroi, Apex of Death");
        g.check_invariants().unwrap();
    }
}

// ---- Tokens and copies ----

#[test]
fn a_token_component_ceases_and_the_card_is_not_lost() {
    for on_top in [true, false] {
        let mut g = game2();
        let beast = set("CMD")
            .unwrap()
            .defs
            .iter()
            .position(|d| d.token && d.name == "Beast");
        let host = g.add_card(0, beast.unwrap(), Zone::Battlefield);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, host, on_top);
        assert_eq!(
            g.is_token(host),
            !on_top,
            "a token only if its top component is one"
        );
        cast_at(&mut g, "Unsummon", host);
        assert_eq!(
            cards_in(&g, 0, Zone::Hand).iter().filter(|n| *n == GEM).count(),
            1
        );
        assert!(tokens(&g, 0, "Beast").is_empty());
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_copy_of_a_merged_permanent_has_all_of_it() {
    let mut g = game2();
    let host = put(&mut g, 0, "Solemn Simulacrum");
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, host, true);
    let n = triggers(&g, host);
    let rite = hand(&mut g, 0, "Rite of Replication");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(rite));
    run(&mut g, answers(true, vec![host]));
    let copy = tokens(&g, 0, "Dreamtail Heron")[0];
    assert_eq!(triggers(&g, copy), n);
    assert!(g.keywords(copy).has(Keywords::FLYING));
    assert_eq!(g.obj(copy).def, cid("Dreamtail Heron"));
    assert!(!merged(&g, copy));
    // The copy can mutate on its own: it has mutated once, the first permanent twice.
    let gore = hand(&mut g, 0, "Insatiable Hemophage");
    let was = life(&g);
    mutate(&mut g, gore, copy, true);
    assert_eq!(life(&g)[1], was[1] - 1);
    assert_eq!(triggers(&g, copy), n + 1);
    // A card that enters as a copy is its own card again once it leaves.
    let naga = hand(&mut g, 0, "Naga Fleshcrafter");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(naga));
    run(&mut g, answers(true, vec![host]));
    assert_eq!(
        (g.def_of(naga).name.as_str(), triggers(&g, naga)),
        ("Dreamtail Heron", n)
    );
    cast_at(&mut g, "Murder", naga);
    assert_eq!(
        (g.obj(naga).zone, g.def_of(naga).name.as_str()),
        (Zone::Graveyard, "Naga Fleshcrafter")
    );
    g.check_invariants().unwrap();
}

#[test]
fn a_merged_permanent_that_becomes_a_copy_until_end_of_turn_comes_back() {
    let mut g = game2();
    let host = put(&mut g, 0, "Solemn Simulacrum");
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, host, true);
    let n = triggers(&g, host);
    let bear = put(&mut g, 0, BEAR);
    let naga = graveyard(&mut g, 0, "Naga Fleshcrafter");
    untap_lands(&mut g, 0);
    let a = act_find(&g, |a| matches!(*a, Action::Activate(x, ..) if x == naga));
    act(&mut g, a);
    run(&mut g, answers(true, vec![bear]));
    assert_eq!((g.def_of(host).name.as_str(), triggers(&g, host)), (BEAR, 0));
    // It mutates while it's a copy: that part stays when the copying ends.
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, host, false);
    assert_eq!((g.def_of(host).name.as_str(), triggers(&g, host)), (BEAR, 1));
    play_to(&mut g, 4, 1);
    assert_eq!(
        (g.def_of(host).name.as_str(), triggers(&g, host)),
        ("Dreamtail Heron", n + 1)
    );
    assert!(g.keywords(host).has(Keywords::REACH) && g.keywords(host).has(Keywords::FLYING));
    g.move_card(host, Zone::Hand);
    let hand = cards_in(&g, 0, Zone::Hand);
    for name in ["Solemn Simulacrum", "Dreamtail Heron", GEM] {
        assert!(hand.contains(&name.to_string()), "{hand:?}");
    }
    g.check_invariants().unwrap();
}

#[test]
fn a_copy_of_the_spell_mutates_too_and_is_a_token_component() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let engine = put(&mut g, 0, "Lithoform Engine");
    let gore = hand(&mut g, 0, "Insatiable Hemophage");
    act(&mut g, Action::CastAlternative(gore));
    act(&mut g, Action::Target(obj(bear)));
    untap_lands(&mut g, 0);
    act(&mut g, Action::Activate(engine, 2));
    let was = life(&g);
    run(&mut g, answers(true, vec![gore, bear]));
    // The copy: 1. Then the card, with two components that trigger: 2 each.
    assert_eq!(life(&g)[1], was[1] - 1 - 2 - 2);
    assert_eq!(triggers(&g, bear), 2);
    cast_at(&mut g, "Unsummon", bear);
    let hand = cards_in(&g, 0, Zone::Hand);
    assert_eq!(
        hand.iter().filter(|n| *n == "Insatiable Hemophage").count(),
        1,
        "{hand:?}"
    );
    assert!(hand.contains(&BEAR.to_string()));
    g.check_invariants().unwrap();
}

// ---- Leaving and coming back ----

#[test]
fn flicker_returns_every_card_as_its_own_permanent() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    cast_at(&mut g, "Cloudshift", bear);
    assert_eq!(
        (g.obj(bear).zone, g.obj(gem).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(
        (g.def_of(bear).name.as_str(), g.def_of(gem).name.as_str()),
        (BEAR, GEM)
    );
    assert!(!merged(&g, bear));
    // With a counter: each of them gets it.
    let gem2 = hand(&mut g, 0, GEM);
    mutate(&mut g, gem2, bear, false);
    cast_at(&mut g, "Planar Incision", bear);
    assert_eq!((g.obj(bear).counters, g.obj(gem2).counters), (1, 1));
}

#[test]
fn a_delayed_return_and_exile_until_find_every_card() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    let wisp = hand(&mut g, 0, "Flickerwisp");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(wisp));
    run(&mut g, answers(true, vec![bear]));
    assert_eq!((g.obj(bear).zone, g.obj(gem).zone), (Zone::Exile, Zone::Exile));
    play_to(&mut g, 4, 1);
    assert_eq!(
        (g.obj(bear).zone, g.obj(gem).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    play_to(&mut g, 7, 0);
    let gem2 = hand(&mut g, 0, GEM);
    mutate(&mut g, gem2, bear, true);
    let ring = hand(&mut g, 0, "Oblivion Ring");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(ring));
    run(&mut g, answers(true, vec![bear]));
    assert_eq!((g.obj(bear).zone, g.obj(gem2).zone), (Zone::Exile, Zone::Exile));
    play_to(&mut g, 11, 0);
    cast_at(&mut g, "Beast Within", ring);
    assert_eq!(
        (g.obj(bear).zone, g.obj(gem2).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    g.check_invariants().unwrap();
}

#[test]
fn undying_returns_every_card_but_reanimate_only_its_target() {
    let mut g = game2();
    let vora = put(&mut g, 0, "Vorapede");
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, vora, true);
    assert!(g.keywords(vora).has(Keywords::UNDYING));
    cast_at(&mut g, "Murder", vora);
    assert_eq!(
        (g.obj(vora).zone, g.obj(gem).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!((g.obj(vora).counters, g.obj(gem).counters), (1, 1));
    let bear = put(&mut g, 0, BEAR);
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, bear, true);
    cast_at(&mut g, "Murder", bear);
    cast_at(&mut g, "Reanimate", bear);
    assert_eq!(
        (g.obj(bear).zone, g.obj(heron).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn a_replacement_exiles_every_card() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    put(&mut g, 1, "Rest in Peace");
    cast_at(&mut g, "Murder", bear);
    assert_eq!((g.obj(bear).zone, g.obj(gem).zone), (Zone::Exile, Zone::Exile));
}

#[test]
fn the_owner_orders_the_cards_in_the_library() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    let condemn = hand(&mut g, 1, "Condemn");
    attack_with(&mut g, &[bear]);
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(condemn));
    let mut asked = 0;
    run(&mut g, |g| match &g.decision {
        Some(Decision::W4cMutateLibraryOrder { cards, .. }) => {
            asked += 1;
            assert_eq!(g.pending, Pending::Decide(0));
            assert_eq!(cards.len(), 2);
            Action::Pick(gem)
        }
        _ => first(g),
    });
    assert_eq!(asked, 1);
    // The front of the list is the bottom.
    assert_eq!(&g.players[0].library[..2], &[bear, gem]);
    assert!(matches!(g.pending, Pending::Priority(_)));
    g.check_invariants().unwrap();
}

#[test]
fn chaos_warp_shuffles_every_card_in() {
    let mut g = game2();
    let (mut both_in, mut adjacent) = (0, 0);
    for round in 0..8 {
        let bear = put(&mut g, 0, BEAR);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, bear, true);
        let before = g.players[0].library.clone();
        untap_lands(&mut g, 0);
        let warp = hand(&mut g, 0, "Chaos Warp");
        cast_with(&mut g, warp, |g| {
            let ask = matches!(g.decision, Some(Decision::W4cMutateLibraryOrder { .. }));
            assert!(
                !ask,
                "round {round}: they were shuffled in, not put there in an order"
            );
            answers(true, vec![bear])(g)
        });
        assert!(g.w4cmut.piles.is_empty());
        // The library was shuffled: the cards that were there are in another order.
        let lib = &g.players[0].library;
        let now: Vec<ObjId> = lib.iter().copied().filter(|x| before.contains(x)).collect();
        let was: Vec<ObjId> = before.iter().copied().filter(|x| now.contains(x)).collect();
        assert_ne!(now, was, "round {round}");
        // With both of them in it: at most the top card has been put onto the battlefield since.
        let at = [bear, gem].map(|c| lib.iter().position(|&x| x == c));
        for (c, at) in [bear, gem].into_iter().zip(at) {
            assert!(
                at.is_some() || g.obj(c).zone == Zone::Battlefield,
                "round {round}"
            );
        }
        if let [Some(a), Some(b)] = at {
            both_in += 1;
            adjacent += usize::from(a.abs_diff(b) == 1);
        }
        g.check_invariants().unwrap();
    }
    assert!(
        both_in >= 4 && adjacent <= 2,
        "{both_in} rounds, {adjacent} side by side"
    );
}

#[test]
fn brisela_can_mutate_and_three_cards_come_apart() {
    let mut g = game2();
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    advance(&mut g, |g| {
        !named(g, 0, "Brisela, Voice of Nightmares").is_empty()
    });
    let b = named(&g, 0, "Brisela, Voice of Nightmares")[0];
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, b, false);
    assert!(g.keywords(b).has(Keywords::REACH));
    cast_at(&mut g, "Unsummon", b);
    for c in [gisela, bruna, gem] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
    }
    assert_eq!(
        g.def_of(b).name,
        if b == gisela {
            "Gisela, the Broken Blade"
        } else {
            "Bruna, the Fading Light"
        }
    );
    g.check_invariants().unwrap();
}

// ---- Characteristics ----

#[test]
fn an_ability_that_sets_power_and_toughness_still_does() {
    let mut g = game2();
    let lord = put(&mut g, 0, "Lord of Extinction");
    for _ in 0..7 {
        graveyard(&mut g, 1, "Plains");
    }
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, lord, true);
    assert_eq!(g.def_of(lord).name, GEM);
    assert_eq!((g.power(lord), g.toughness(lord)), (7, 7));
}

#[test]
fn a_face_down_creature_stays_face_down_unless_something_goes_on_top() {
    let mut g = game2();
    let hidden = put(&mut g, 0, "Serra Angel");
    g.objects[hidden.0 as usize].face_down = true;
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, hidden, false);
    assert!(g.obj(hidden).face_down);
    assert_eq!((g.power(hidden), g.toughness(hidden)), (2, 2));
    assert!(g.keywords(hidden).has(Keywords::REACH) && !g.keywords(hidden).has(Keywords::FLYING));
    let d = g.clone();
    let heron = hand(&mut g, 0, "Dreamtail Heron");
    mutate(&mut g, heron, hidden, true);
    assert!(!g.obj(hidden).face_down);
    assert_eq!(g.def_of(hidden).name, "Dreamtail Heron");
    assert!(g.keywords(hidden).has(Keywords::REACH) && g.keywords(hidden).has(Keywords::VIGILANCE));
    // An opponent's guess at the hidden cards leaves the merged permanent as it is.
    let mut d = d;
    d.determinize(1, 5);
    assert_eq!(d.obj(hidden).def, cid("Serra Angel"));
    d.check_invariants().unwrap();
}

#[test]
fn attachments_stay_on() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    cast_at(&mut g, "Rancor", bear);
    assert_eq!(g.power(bear), 4);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    assert_eq!((g.power(bear), g.toughness(bear)), (6, 4));
}

// ---- Nothing changes without it, and nothing gets lost ----

/// Random play; returns a digest of what happened. `on` turns the lane's hooks on with none of its cards.
fn play_random(g: &mut Game, seed: u64, steps: usize, on: bool) -> Vec<String> {
    let mut rng = bolt_core::rng::Rng::new(seed);
    let mut log = Vec::new();
    for _ in 0..steps {
        if g.result.is_some() {
            break;
        }
        g.w4cmut.on |= on;
        let l = g.legal_actions();
        let a = l[rng.below(l.len())];
        for e in act(g, a) {
            log.push(format!("{e:?}"));
        }
    }
    log.push(format!("{:?} {:?} {}", life(g), g.battlefield, g.turn));
    log
}

fn random_seats(n: usize, seed: u64, spells: &[&str], commanders: &[&str]) -> Game {
    let mut rng = bolt_core::rng::Rng::new(seed ^ 0x51ab);
    let decks: Vec<Vec<usize>> = (0..n)
        .map(|_| {
            let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
            let mut d: Vec<usize> = (0..45).map(|i| cid(lands[i % 5])).collect();
            d.extend((0..54).map(|_| cid(spells[rng.below(spells.len())])));
            d
        })
        .collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(commanders[p % commanders.len()])])
        .collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
    g.multi_combat = n > 2;
    g.commander_choice = seed.is_multiple_of(2);
    g
}

const PLAIN: &[&str] = &[
    BEAR,
    "Colossal Dreadmaw",
    "Serra Angel",
    "Llanowar Elves",
    "Solemn Simulacrum",
    "Vorapede",
    "Sol Ring",
    "Murder",
    "Unsummon",
    "Cloudshift",
    "Planar Incision",
    "Flickerwisp",
    "Oblivion Ring",
    "Swords to Plowshares",
    "Chaos Warp",
    "Condemn",
    "Naga Fleshcrafter",
    "Rite of Replication",
    "Reanimate",
    "Beast Within",
    "Dominate",
];

#[test]
fn games_without_mutate_play_the_same_with_the_hooks_on() {
    for seed in 0..6 {
        let cmd = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
        let mut off = random_seats(4, seed, PLAIN, &cmd);
        let mut on = off.clone();
        let a = play_random(&mut off, seed, 2500, false);
        let b = play_random(&mut on, seed, 2500, true);
        assert!(!off.w4cmut.on, "no card of this lane turned it on");
        assert_eq!(a, b, "seed {seed}");
        assert!(off.objects.iter().all(|o| o.w4c_merged.is_none()));
    }
}

/// The real cards each player owns, wherever they are.
fn owned_cards(g: &Game) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = g
        .objects
        .iter()
        .filter_map(|o| g.w4cmut_card(o.id).map(|c| (o.owner, c)))
        .collect();
    v.sort_unstable();
    v
}

#[test]
fn random_four_seat_games_lose_and_duplicate_no_card() {
    let mut spells: Vec<&str> = PLAIN.to_vec();
    spells.extend(bolt_cards::scripts::W4_C_MUTATE_SCRIPTED);
    spells.push("Lithoform Engine");
    let cmd = [
        "Otrimi, the Ever-Playful",
        "Illuna, Apex of Wishes",
        "Nethroi, Apex of Death",
        "Brokkos, Apex of Forever",
    ];
    let (mut mutated, mut split) = (0, 0);
    for seed in 0..16 {
        let mut g = random_seats(4, seed, &spells, &cmd);
        let start = owned_cards(&g);
        let mut rng = bolt_core::rng::Rng::new(seed);
        let mut piles = 0;
        for step in 0..2000 {
            if g.result.is_some() {
                break;
            }
            let l = g.legal_actions();
            assert!(!l.is_empty(), "seed {seed} step {step}: {:?}", g.pending);
            // Mutate whenever it's offered, half the time.
            let alt: Vec<Action> = l
                .iter()
                .copied()
                .filter(|a| matches!(a, Action::CastAlternative(_)))
                .collect();
            let from = if !alt.is_empty() && rng.below(2) == 0 {
                &alt
            } else {
                &l
            };
            let a = from[rng.below(from.len())];
            act(&mut g, a);
            let what = || format!("seed {seed} step {step} after {a:?}");
            g.check_invariants().unwrap_or_else(|e| panic!("{}: {e}", what()));
            assert_eq!(owned_cards(&g), start, "{}", what());
            // A card out of the game is part of a merged permanent on the battlefield.
            for &x in &g.gone {
                if g.w4cmut_card(x).is_some() {
                    let host = g
                        .w4cmut
                        .piles
                        .iter()
                        .find(|p| p.others.contains(&x))
                        .map(|p| p.host);
                    let host = host.unwrap_or_else(|| panic!("{}: {x:?} is lost", what()));
                    let z = g.obj(host).zone;
                    assert_eq!(z, Zone::Battlefield, "{}", what());
                }
            }
            // Everything a player who left owned left with them (CR 800.4a).
            for o in g.objects.iter().filter(|o| g.has_left(o.owner)) {
                if g.result.is_none() && g.w4cmut_card(o.id).is_some() {
                    assert_eq!(o.zone, Zone::Left, "{}: {:?}", what(), o.id);
                }
            }
            let now = g.w4cmut.piles.len();
            mutated += usize::from(now > piles);
            split += usize::from(now < piles);
            piles = now;
        }
    }
    assert!(mutated > 20 && split > 5, "{mutated} merged, {split} came apart");
}

/// Nethroi's ruling (2020-04-17): "If the power of the target creature cards change while in your
/// graveyard, most likely because one has a characteristic-defining ability that defines a * in its power,
/// the total power of the creatures may become greater than 10. If this happens, the entire selection of
/// targets is illegal and nothing is returned to the battlefield."
#[test]
fn nethroi_returns_nothing_if_the_total_power_rises_over_ten() {
    for rises in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 0, BEAR);
        let victim = put(&mut g, 0, BEAR);
        let six = graveyard(&mut g, 0, "Colossal Dreadmaw");
        let fright = graveyard(&mut g, 0, "Splinterfright");
        for _ in 0..2 {
            graveyard(&mut g, 0, BEAR);
        }
        assert_eq!(g.power(fright), 4, "the creature cards in the graveyard");
        let nethroi = hand(&mut g, 0, "Nethroi, Apex of Death");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::CastAlternative(nethroi));
        act(&mut g, Action::Target(obj(bear)));
        while g.decision.is_none() {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Mode(0));
        act(&mut g, Action::Target(obj(six)));
        act(&mut g, Action::Target(obj(fright)));
        while !matches!(g.pending, Pending::Priority(_)) {
            let a = first(&g);
            act(&mut g, a);
        }
        assert_eq!(g.items.len(), 1, "the trigger, with two targets");
        if rises {
            untap_lands(&mut g, 0);
            act(&mut g, Action::Cast(murder));
            act(&mut g, Action::Target(obj(victim)));
        }
        run(&mut g, first);
        let zone = if rises { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(
            [six, fright].map(|c| g.obj(c).zone),
            [zone; 2],
            "6 + 5 is over 10"
        );
    }
}

/// CR 731.2i, in the official Comprehensive Rules text file effective November 6, 2026 (MagicCompRules
/// 20261106.txt): "A merged permanent is not a double-faced permanent even if it contains one or more
/// double-faced components. If a merged permanent contains one or more double-faced components that can
/// transform (see rule 712), transforming or converting that permanent causes each of those double-faced
/// components to turn so that its other face is up."
#[test]
fn transforming_turns_the_double_faced_card_on_top_or_underneath() {
    for on_top in [true, false] {
        let mut g = game2();
        let etali = put(&mut g, 0, "Etali, Primal Conqueror // Etali, Primal Sickness");
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, etali, on_top);
        assert!(!g.keywords(etali).has(Keywords::INDESTRUCTIBLE));
        untap_lands(&mut g, 0);
        let a = act_find(&g, |a| matches!(*a, Action::Activate(x, _) if x == etali));
        act(&mut g, a);
        run(&mut g, first);
        let name = if on_top { GEM } else { "Etali, Primal Sickness" };
        assert_eq!(g.def_of(etali).name, name);
        let power = if on_top { 4 } else { 11 };
        assert_eq!(g.power(etali), power);
        // Its back's abilities, not its front's, and still Gemrazer's.
        let k = g.keywords(etali);
        assert!(k.has(Keywords::INDESTRUCTIBLE) && k.has(Keywords::REACH));
        assert!(g.def_of(etali).activated.is_empty());
        g.check_invariants().unwrap();
        g.move_card(etali, Zone::Graveyard);
        assert!(!g.obj(etali).transformed && !g.obj(gem).transformed);
        g.check_invariants().unwrap();
    }
}

/// Duskmantle Guildmage's trigger has a number of its own (bolt-core game/lp_p.rs, `OWN_TRIGGERS`), past
/// those this lane uses.
#[test]
fn a_trigger_numbered_by_another_lane_resolves_in_a_game_with_mutate() {
    let mut g = multi(4);
    let guildmage = put(&mut g, 0, "Duskmantle Guildmage");
    let bear = put(&mut g, 0, BEAR);
    let ring = put(&mut g, 2, "Sol Ring");
    let gem = hand(&mut g, 0, GEM);
    act(&mut g, Action::Activate(guildmage, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40; 4]);
    mutate_with(&mut g, gem, bear, true, vec![ring]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 39, 40], "its owner loses 1 life");
    // The merged permanent's own cards are seat 0's: nobody loses life for them.
    cast_at(&mut g, "Murder", bear);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

// ---- The same id is the same thing across a merge ----

#[test]
fn a_spell_that_targets_the_creature_still_does_once_it_has_mutated() {
    let mut g = game2();
    let bear = put(&mut g, 0, BEAR);
    let shark = hand(&mut g, 0, "Pouncing Shoreshark");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(bear)));
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastAlternative(shark)); // in response
    act(&mut g, Action::Target(obj(bear)));
    run(&mut g, |g| match g.decision {
        Some(Decision::W4cMutateTopOrBottom { .. }) => Action::Mode(0),
        _ => no_or_first(g),
    });
    assert_eq!(
        [bear, shark].map(|c| g.obj(c).zone),
        [Zone::Graveyard, Zone::Graveyard]
    );
    g.check_invariants().unwrap();
}

#[test]
fn attachments_and_exile_links_follow_a_permanent_that_became_a_commander() {
    let (mut g, otrimi) = game_commander(4, "Otrimi, the Ever-Playful");
    let bear = put(&mut g, 0, BEAR);
    cast_at(&mut g, "Rancor", bear);
    let rancor = named(&g, 0, "Rancor")[0];
    mutate(&mut g, otrimi, bear, true);
    assert_eq!(g.obj(rancor).attached_to, Some((bear, g.obj(bear).zcc)));
    assert_eq!(g.power(bear), g.def_of(bear).power + 2);
    // Exiled until Oblivion Ring leaves: both cards return, each as itself.
    let ring = hand(&mut g, 0, "Oblivion Ring");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(ring));
    run(&mut g, answers(true, vec![bear]));
    let exiled = cards_in(&g, 0, Zone::Exile);
    let command = cards_in(&g, 0, Zone::Command);
    assert!(exiled.contains(&BEAR.to_string()), "{exiled:?}");
    assert_eq!(
        exiled.len() + command.len(),
        2,
        "Otrimi in one of the two: {exiled:?} {command:?}"
    );
    let commander = g.commanders[0].unwrap();
    assert_eq!(g.defs[g.obj(commander).def].name, "Otrimi, the Ever-Playful");
    g.move_card(ring, Zone::Graveyard);
    run(&mut g, first);
    assert_eq!(cards_in(&g, 0, Zone::Exile), Vec::<String>::new());
    assert_eq!(named(&g, 0, BEAR).len(), 1);
    g.check_invariants().unwrap();
}

const NETHROI: &str = "Nethroi, Apex of Death";

/// The given targets in order of preference, else yes, else the first legal action.
fn yes_at(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(obj(x)))
            .chain([Action::Yes])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn cast_yes(g: &mut Game, name: &str, target: ObjId) -> ObjId {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    cast_with(g, c, yes_at(vec![target]));
    g.check_invariants().unwrap();
    c
}

/// Seat 0's commander Nethroi merged with another card: Nethroi mutated onto Grizzly Bears, or Gemrazer
/// onto Nethroi. The permanent, and the other card's name. With `choice`, the owner is asked whether it
/// goes to the command zone (and says yes in `yes_at`); without, it goes there at once.
fn merged_with_commander(choice: bool, joins: bool) -> (Game, ObjId, &'static str) {
    let (mut g, cmd) = game_commander(4, NETHROI);
    g.commander_choice = choice;
    if joins {
        let bear = put(&mut g, 0, BEAR);
        mutate(&mut g, cmd, bear, true);
        (g, bear, BEAR)
    } else {
        act(&mut g, Action::Cast(cmd));
        settle(&mut g);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, cmd, true);
        (g, cmd, GEM)
    }
}

const WITH_COMMANDER: [(bool, bool); 4] = [(false, false), (false, true), (true, false), (true, true)];

/// CR 731.3c: what exiled the permanent until it leaves returns every card still there. The commander went
/// to the command zone, whichever of the two it was.
#[test]
fn exiled_until_something_leaves_with_a_commander_in_it() {
    let exilers = [
        "Oblivion Ring",
        "Journey to Nowhere",
        "Fiend Hunter",
        "All-Fates Stalker",
        "Phantom Steed",
    ];
    for name in exilers {
        for (choice, joins) in WITH_COMMANDER {
            let what = format!("{name}, asked {choice}, commander mutates {joins}");
            let (mut g, host, other) = merged_with_commander(choice, joins);
            let exiler = cast_yes(&mut g, name, host);
            assert_eq!(cards_in(&g, 0, Zone::Exile), vec![other], "{what}");
            assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI], "{what}");
            g.move_card(exiler, Zone::Graveyard);
            run(&mut g, yes_at(vec![]));
            assert_eq!(cards_in(&g, 0, Zone::Exile), Vec::<String>::new(), "{what}");
            assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI], "{what}");
            assert_eq!(named(&g, 0, other).len(), 1, "{what}");
            g.check_invariants().unwrap();
        }
        // Without a commander: both.
        let mut g = game2();
        let bear = put(&mut g, 0, BEAR);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, bear, true);
        let exiler = cast_yes(&mut g, name, bear);
        assert_eq!(cards_in(&g, 0, Zone::Exile), both(BEAR, GEM), "{name}");
        g.move_card(exiler, Zone::Graveyard);
        run(&mut g, yes_at(vec![]));
        assert_eq!(
            (named(&g, 0, BEAR), named(&g, 0, GEM)),
            (vec![bear], vec![gem]),
            "{name}"
        );
        g.check_invariants().unwrap();
    }
}

#[test]
fn blinked_with_a_commander_in_it() {
    for (choice, joins) in WITH_COMMANDER {
        let what = format!("asked {choice}, commander mutates {joins}");
        // At once: before anyone is asked about the command zone, so the commander returns too.
        let (mut g, host, other) = merged_with_commander(choice, joins);
        cast_yes(&mut g, "Cloudshift", host);
        assert_eq!(cards_in(&g, 0, Zone::Exile), Vec::<String>::new(), "{what}");
        assert_eq!(named(&g, 0, other).len(), 1, "{what}");
        assert_eq!(named(&g, 0, NETHROI).len(), usize::from(choice), "{what}");
        assert_eq!(
            cards_in(&g, 0, Zone::Command).len(),
            usize::from(!choice),
            "{what}"
        );
        // At the next end step: the commander has gone.
        for name in ["Flickerwisp", "Ghostway"] {
            let (mut g, host, other) = merged_with_commander(choice, joins);
            cast_yes(&mut g, name, host);
            assert_eq!(cards_in(&g, 0, Zone::Exile), vec![other], "{name}, {what}");
            assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI], "{name}, {what}");
            play_to(&mut g, 4, 1);
            assert_eq!(
                cards_in(&g, 0, Zone::Exile),
                Vec::<String>::new(),
                "{name}, {what}"
            );
            assert_eq!(named(&g, 0, other).len(), 1, "{name}, {what}");
            g.check_invariants().unwrap();
        }
    }
}

/// "When this creature dies, return it": every card that's still in the graveyard.
#[test]
fn a_granted_return_finds_every_card_of_a_permanent_that_died() {
    for name in ["Feign Death", "Undying Malice", "Kaya's Ghostform"] {
        let counters = i32::from(name != "Kaya's Ghostform");
        let mut g = game2();
        let bear = put(&mut g, 0, BEAR);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, bear, true);
        cast_yes(&mut g, name, bear);
        cast_yes(&mut g, "Murder", bear);
        for c in [bear, gem] {
            let o = g.obj(c);
            assert_eq!((o.zone, o.counters), (Zone::Battlefield, counters), "{name}");
        }
        for (choice, joins) in WITH_COMMANDER {
            let what = format!("{name}, asked {choice}, commander mutates {joins}");
            let (mut g, host, other) = merged_with_commander(choice, joins);
            cast_yes(&mut g, name, host);
            cast_yes(&mut g, "Murder", host);
            assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI], "{what}");
            let back = named(&g, 0, other);
            assert_eq!(back.len(), 1, "{what}");
            assert_eq!(g.obj(back[0]).counters, counters, "{what}");
            g.check_invariants().unwrap();
        }
    }
}

/// As `yes_at`, but no.
fn no_at(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(obj(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn cast_no(g: &mut Game, name: &str, target: ObjId) -> ObjId {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    cast_with(g, c, no_at(vec![target]));
    g.check_invariants().unwrap();
    c
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    v.sort();
    v
}

/// The owner leaves the commander where it went: it's one more card of the permanent, and returns too.
#[test]
fn a_merged_commander_left_where_it_went_returns_with_the_rest() {
    let on_field = |g: &Game, other: &str, what: &str| {
        assert_eq!(cards_in(g, 0, Zone::Exile), Vec::<String>::new(), "{what}");
        assert_eq!(cards_in(g, 0, Zone::Command), Vec::<String>::new(), "{what}");
        let (a, b) = (named(g, 0, other), named(g, 0, NETHROI));
        assert_eq!((a.len(), b.len()), (1, 1), "{what}");
        assert_eq!(g.commanders[0], Some(b[0]), "{what}");
        [a[0], b[0]]
    };
    for joins in [false, true] {
        let what = format!("commander mutates {joins}");
        let (mut g, host, other) = merged_with_commander(true, joins);
        let ring = cast_no(&mut g, "Oblivion Ring", host);
        assert_eq!(cards_in(&g, 0, Zone::Exile), both(other, NETHROI), "{what}");
        g.move_card(ring, Zone::Graveyard);
        run(&mut g, no_at(vec![]));
        on_field(&g, other, &what);

        let (mut g, host, other) = merged_with_commander(true, joins);
        cast_no(&mut g, "Flickerwisp", host);
        assert_eq!(cards_in(&g, 0, Zone::Exile), both(other, NETHROI), "{what}");
        play_to(&mut g, 4, 1);
        on_field(&g, other, &what);

        let (mut g, host, other) = merged_with_commander(true, joins);
        cast_no(&mut g, "Feign Death", host);
        cast_no(&mut g, "Murder", host);
        for c in on_field(&g, other, &what) {
            assert_eq!((g.obj(c).counters, g.obj(c).tapped), (1, true), "{what}");
        }
        g.check_invariants().unwrap();
    }
}

/// CR 800.4a: every card of a merged permanent leaves the game with its owner, whoever controls it.
#[test]
fn a_player_who_leaves_takes_every_card_of_a_merged_permanent() {
    for stolen in [false, true] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, BEAR);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, bear, true);
        if stolen {
            g.objects[bear.0 as usize].controller = 1;
        }
        g.concede(0);
        assert!(g.has_left(0));
        assert_eq!([bear, gem].map(|c| g.obj(c).zone), [Zone::Left; 2]);
        assert!(g.w4cmut.piles.is_empty());
        g.check_invariants().unwrap();
    }
    for (choice, joins) in WITH_COMMANDER {
        let (mut g, ..) = merged_with_commander(choice, joins);
        g.concede(0);
        for zone in [Zone::Exile, Zone::Gone, Zone::Command] {
            assert_eq!(cards_in(&g, 0, zone), Vec::<String>::new());
        }
        g.check_invariants().unwrap();
    }
}

/// CR 603.6c: "put into a graveyard from anywhere" isn't a leaves-the-battlefield ability, so only the
/// card that has it triggers, in the graveyard, and only that card is shuffled away.
#[test]
fn a_card_with_its_own_graveyard_trigger_is_shuffled_in_alone() {
    for name in ["Vigor", "Serra Avatar"] {
        for on_top in [true, false] {
            let mut g = game2();
            let host = put(&mut g, 0, name);
            let gem = hand(&mut g, 0, GEM);
            mutate(&mut g, gem, host, on_top);
            cast_yes(&mut g, "Murder", host);
            assert_eq!(cards_in(&g, 0, Zone::Library), vec![name], "{on_top}");
            assert_eq!(
                cards_in(&g, 0, Zone::Graveyard),
                sorted(&[GEM, "Murder"]),
                "{name} {on_top}"
            );
        }
        // Nethroi on it: its trigger stays its own when the ids swap, and doesn't become Nethroi's.
        for (choice, yes) in [(false, true), (true, true), (true, false)] {
            let what = format!("{name}, asked {choice}, {yes}");
            let (mut g, cmd) = game_commander(4, NETHROI);
            g.commander_choice = choice;
            let host = put(&mut g, 0, name);
            mutate(&mut g, cmd, host, true);
            let bait = graveyard(&mut g, 0, BEAR);
            if yes {
                cast_yes(&mut g, "Murder", host);
            } else {
                cast_no(&mut g, "Murder", host);
            }
            assert_eq!(cards_in(&g, 0, Zone::Library), vec![name], "{what}");
            assert_eq!(g.obj(bait).zone, Zone::Graveyard, "{what}: Nethroi didn't mutate");
            let mut left = vec![BEAR, "Murder"];
            let mut command = vec![NETHROI];
            if !yes {
                left.append(&mut command);
            }
            assert_eq!(cards_in(&g, 0, Zone::Graveyard), sorted(&left), "{what}");
            assert_eq!(cards_in(&g, 0, Zone::Command), command, "{what}");
        }
    }
}

/// CR 903.9b: a commander shuffled into the library instead of dying may go to the command zone, alone
/// (CR 903.9c).
#[test]
fn a_commander_that_would_be_shuffled_in_goes_to_the_command_zone() {
    for choice in [true, false] {
        let (mut g, cmd) = game_commander(4, NETHROI);
        g.commander_choice = choice;
        let host = put(&mut g, 0, "Blightsteel Colossus");
        mutate(&mut g, cmd, host, true);
        let before = g.players[0].library.clone();
        g.move_card(host, Zone::Graveyard);
        run(&mut g, yes_at(vec![]));
        assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI], "asked {choice}");
        assert_eq!(
            cards_in(&g, 0, Zone::Library),
            vec!["Blightsteel Colossus"],
            "asked {choice}"
        );
        let mut now = g.players[0].library.clone();
        now.retain(|x| before.contains(x));
        assert_ne!(now, before, "asked {choice}: shuffled");
        g.check_invariants().unwrap();
        // The same for one that isn't merged.
        let (mut g, cmd) = game_commander(4, "Progenitus");
        g.commander_choice = choice;
        g.move_card(cmd, Zone::Battlefield);
        g.move_card(cmd, Zone::Graveyard);
        assert_eq!(g.obj(cmd).zone, Zone::Command, "asked {choice}");
        g.check_invariants().unwrap();
    }
}

/// CR 731.3d: a replacement effect applied to the permanent applies to all its components.
#[test]
fn every_card_exiled_by_dauthi_voidwalker_has_a_void_counter() {
    let mut g = game2();
    put(&mut g, 1, "Dauthi Voidwalker");
    let bear = put(&mut g, 0, BEAR);
    let gem = hand(&mut g, 0, GEM);
    mutate(&mut g, gem, bear, true);
    cast_yes(&mut g, "Murder", bear);
    for c in [bear, gem] {
        assert_eq!((g.obj(c).zone, g.obj(c).void_counter), (Zone::Exile, true));
    }
    for (choice, joins) in WITH_COMMANDER {
        let (mut g, host, other) = merged_with_commander(choice, joins);
        put(&mut g, 1, "Dauthi Voidwalker");
        cast_yes(&mut g, "Murder", host);
        assert_eq!(cards_in(&g, 0, Zone::Command), vec![NETHROI]);
        let at = g.exile.iter().find(|&&c| g.defs[g.obj(c).def].name == other);
        assert!(
            g.obj(*at.unwrap()).void_counter,
            "asked {choice}, commander mutates {joins}"
        );
    }
}

/// Hellkite Courser's "Return it to the command zone" is an effect, not the replacement effect of CR
/// 903.9b that CR 903.9c limits to the commander: every component goes where the permanent goes (CR 731.3).
#[test]
fn hellkite_courser_returns_every_card_to_the_command_zone() {
    for choice in [true, false] {
        let (mut g, cmd) = game_commander(4, NETHROI);
        g.commander_choice = choice;
        cast_yes(&mut g, "Hellkite Courser", cmd);
        assert_eq!(g.obj(cmd).zone, Zone::Battlefield);
        let gem = hand(&mut g, 0, GEM);
        mutate(&mut g, gem, cmd, true);
        play_to(&mut g, 4, 1);
        assert_eq!(
            cards_in(&g, 0, Zone::Command),
            both(GEM, NETHROI),
            "asked {choice}"
        );
        g.check_invariants().unwrap();
    }
}

// ---- The same seed is the same game ----

/// What a step leaves: every object with its card numbers (what the encoder reads), the zones, the stack
/// and what's asked.
fn snapshot(g: &Game) -> String {
    let cards: Vec<(usize, Option<usize>, u8)> = g
        .objects
        .iter()
        .map(|o| (o.def, o.printed_def, o.command_zone_casts))
        .collect();
    format!(
        "{cards:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        g.objects, g.players, g.battlefield, g.items, g.commanders, g.pending, g.decision
    )
}

#[test]
fn the_same_seed_plays_the_same_game_with_mutate() {
    let mut spells: Vec<&str> = PLAIN.to_vec();
    spells.extend(bolt_cards::scripts::W4_C_MUTATE_SCRIPTED);
    let cmd = [
        "Otrimi, the Ever-Playful",
        "Illuna, Apex of Wishes",
        "Nethroi, Apex of Death",
        "Brokkos, Apex of Forever",
    ];
    let pool = set("CMD").unwrap().defs.len();
    let mut swapped = 0;
    for seed in 0..4 {
        let mut one = random_seats(4, seed, &spells, &cmd);
        let mut two = random_seats(4, seed, &spells, &cmd);
        let mut rng = bolt_core::rng::Rng::new(seed);
        let mut actions = Vec::new();
        for step in 0..1500 {
            if one.result.is_some() {
                break;
            }
            let l = one.legal_actions();
            assert_eq!(l, two.legal_actions(), "seed {seed} step {step}");
            let alt = l.iter().find(|a| matches!(a, Action::CastAlternative(_)));
            let a = match alt {
                Some(&a) if rng.below(2) == 0 => a,
                _ => l[rng.below(l.len())],
            };
            actions.push(a);
            let was = one.commanders;
            let (x, y) = (act(&mut one, a), act(&mut two, a));
            assert_eq!(format!("{x:?}"), format!("{y:?}"), "seed {seed} step {step}");
            swapped += usize::from(one.commanders != was);
            // Every card number the encoder reads is a card of the pool.
            for o in &one.objects {
                assert!(o.def < pool && o.printed_def.is_none_or(|d| d < pool));
            }
            if step % 50 == 0 {
                assert_eq!(snapshot(&one), snapshot(&two), "seed {seed} step {step}");
            }
        }
        // A replay: the recorded actions on a new game.
        let mut replay = random_seats(4, seed, &spells, &cmd);
        for a in actions {
            act(&mut replay, a);
        }
        assert_eq!(snapshot(&one), snapshot(&two), "seed {seed}");
        assert_eq!(snapshot(&one), snapshot(&replay), "seed {seed}");
        assert_eq!(one.result, replay.result);
    }
    assert!(swapped > 0, "no commander mutated onto a creature");
}
