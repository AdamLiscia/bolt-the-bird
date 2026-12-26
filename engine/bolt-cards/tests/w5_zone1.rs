//! Cards push 5, lane zone1: the cards core lane zone1's pieces unlock (src/scripts/w5_zone1.rs).
//! Helpers copied from tests/w5_post1.rs. tests/w5_core_zone1.rs plays the pieces on made-up cards.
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

/// On top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Picks `want` whenever it's offered (else the first legal answer).
fn prefer(want: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

/// Answers targets with the first offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Resolves everything on the stack, answering targets and decisions with `f`. Stops at a cast
/// window (`Pending::FreeCast`).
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
            Pending::FreeCast(_) => return,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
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

/// Player 0 attacks with `c` alone (seat 1 in two seats), then the attack triggers resolve with
/// `f` (stopping at a cast window).
fn attack(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| {
            matches!(*a, Action::Attack(x) if x == c) || matches!(*a, Action::AttackPlayer(x, 1) if x == c)
        })
        .expect("can attack");
    act(g, a);
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// From the attack to player 0's second main phase, no blocks; combat damage triggers resolve with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2 && matches!(g.pending, Pending::Priority(0)) && g.items.is_empty()) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// ---- beam me up ----

/// Casts graveyard card `c` with beam me up, returning `creature`, then resolves with `f`.
fn beam(g: &mut Game, c: ObjId, creature: ObjId, f: impl FnMut(&Game) -> Action) {
    assert!(
        !legal(g, Action::CastFlashback(c)),
        "beam me up needs the creature"
    );
    assert!(legal(g, Action::CastWith(c, creature)));
    act(g, Action::CastWith(c, creature));
    run(g, f);
    assert_eq!(
        zone(g, creature),
        Zone::Hand,
        "the creature returned to its owner's hand"
    );
    assert_eq!(zone(g, c), Zone::Exile, "then exile this spell");
}

#[test]
fn energize_beams_up_returning_your_creature_and_bouncing_theirs() {
    let mut g = game_with(2, 1);
    let e = graveyard(&mut g, 0, "Energize");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    beam(&mut g, e, bears, pick(vec![Target::Object(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Hand);
}

#[test]
fn energize_from_hand_is_an_ordinary_sorcery() {
    let mut g = game_with(2, 1);
    let e = hand(&mut g, 0, "Energize");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(e));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Hand);
    assert_eq!(zone(&g, e), Zone::Graveyard);
}

#[test]
fn beam_me_up_needs_its_mana_too() {
    let mut g = game_with(2, 0);
    let e = graveyard(&mut g, 0, "Open Communications");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    assert!(
        !legal(&g, Action::CastWith(e, bears)),
        "{{2}}{{U}} with two lands"
    );
    put(&mut g, 0, "Island");
    assert!(legal(&g, Action::CastWith(e, bears)));
}

#[test]
fn federation_resupply_finds_a_spacecraft_aura_or_equipment() {
    let mut g = game_with(2, 2);
    let c = graveyard(&mut g, 0, "Federation Resupply");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let greaves = top(&mut g, 0, "Lightning Greaves");
    let div = top(&mut g, 0, "Divination");
    beam(&mut g, c, bears, |g: &Game| {
        assert!(!g.legal_actions().contains(&Action::Pick(div)));
        prefer(Action::Pick(greaves))(g)
    });
    assert_eq!(zone(&g, greaves), Zone::Hand);
}

#[test]
fn adversary_by_algorithm_makes_a_three_three_illusion_artifact() {
    let mut g = game_with(2, 2);
    let c = graveyard(&mut g, 0, "Adversary by Algorithm");
    let bears = put(&mut g, 0, "Grizzly Bears");
    beam(&mut g, c, bears, first);
    let t = tokens(&g, 0, "Illusion");
    assert_eq!(t.len(), 1);
    assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (3, 3));
}

#[test]
fn theres_coffee_in_that_nebula_takes_a_plains_or_small_permanent() {
    let mut g = game_with(2, 1);
    let c = graveyard(&mut g, 0, "There's Coffee in that Nebula");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dread = top(&mut g, 0, "Colossal Dreadmaw");
    let div = top(&mut g, 0, "Divination");
    let ring = top(&mut g, 0, "Sol Ring");
    let plains = top(&mut g, 0, "Plains");
    let small = top(&mut g, 0, "Grizzly Bears");
    let mut seen = false;
    beam(&mut g, c, bears, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(small)) {
            seen = true;
            assert!(l.contains(&Action::Pick(ring)) && l.contains(&Action::Pick(plains)));
            assert!(!l.contains(&Action::Pick(div)) && !l.contains(&Action::Pick(dread)));
            return Action::Pick(ring);
        }
        l[0]
    });
    assert!(seen);
    assert_eq!(zone(&g, ring), Zone::Hand);
    let lib = &g.players[0].library;
    let bottom = &lib[..4];
    for x in [dread, div, plains, small] {
        assert!(bottom.contains(&x), "the rest on the bottom");
    }
}

#[test]
fn transporter_malfunction_deals_three_from_the_graveyard_four_seats() {
    let mut g = game_with(4, 3);
    let c = graveyard(&mut g, 0, "Transporter Malfunction");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    beam(&mut g, c, bears, pick(vec![Target::Player(2)]));
    let after = life(&g);
    assert_eq!(after[2], before[2] - 3);
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn boarding_action_makes_a_hasty_klingon_warrior() {
    let mut g = game_with(2, 2);
    let c = graveyard(&mut g, 0, "Boarding Action");
    let bears = put(&mut g, 0, "Grizzly Bears");
    beam(&mut g, c, bears, first);
    let t = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
}

#[test]
fn open_communications_draws_from_the_graveyard() {
    let mut g = game_with(2, 1);
    let c = graveyard(&mut g, 0, "Open Communications");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    beam(&mut g, c, bears, first);
    assert_eq!(hand_len(&g, 0), n + 2, "the card drawn and the Bears");
}

#[test]
fn pattern_buffer_preservation_takes_one_and_mills_the_other() {
    let mut g = game_with(2, 1);
    let c = graveyard(&mut g, 0, "Pattern Buffer Preservation");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = top(&mut g, 0, "Divination");
    let b = top(&mut g, 0, "Sol Ring");
    beam(&mut g, c, bears, prefer(Action::Pick(a)));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn pure_energy_puts_both_counters_on_one_creature() {
    let mut g = game_with(2, 1);
    let c = graveyard(&mut g, 0, "Pure Energy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::CastWith(c, bears));
    let mut chosen = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(other));
        if !chosen && l.contains(&t) {
            chosen = true;
            return t;
        }
        // One target only: stop choosing more.
        l.iter()
            .copied()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(g.objects[other.0 as usize].counters, 2);
    assert_eq!(zone(&g, c), Zone::Exile);
}

// ---- exiled cards to play ----

#[test]
fn fallen_shinobi_plays_the_damaged_players_top_two_free() {
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Fallen Shinobi");
    let bears = top(&mut g, 1, "Grizzly Bears");
    let bolt = top(&mut g, 1, "Lightning Bolt");
    attack(&mut g, s, first);
    to_main2(&mut g, first);
    assert_eq!((zone(&g, bolt), zone(&g, bears)), (Zone::Exile, Zone::Exile));
    assert!(legal(&g, Action::Cast(bears)), "free, with no lands");
    act(&mut g, Action::Cast(bears));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 0);
    assert!(legal(&g, Action::Cast(bolt)));
}

#[test]
fn daxos_exiles_gains_life_and_casts_with_any_color() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let dx = put(&mut g, 0, "Daxos of Meletis");
    let div = top(&mut g, 1, "Divination");
    let before = life(&g);
    attack(&mut g, dx, first);
    to_main2(&mut g, first);
    assert_eq!(zone(&g, div), Zone::Exile);
    assert_eq!(life(&g)[0], before[0] + 3, "Divination's mana value");
    assert!(legal(&g, Action::Cast(div)), "{{2}}{{U}} paid with Plains");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn daxos_cant_be_blocked_by_power_three_or_more() {
    let mut g = game_with(2, 0);
    let dx = put(&mut g, 0, "Daxos of Meletis");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let small = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Attack(x) if x == dx))
        .unwrap();
    act(&mut g, a);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!legal(
        &g,
        Action::Block {
            blocker: big,
            attacker: dx
        }
    ));
    assert!(legal(
        &g,
        Action::Block {
            blocker: small,
            attacker: dx
        }
    ));
}

#[test]
fn oracles_vault_plays_for_its_cost_then_free_at_three_bricks() {
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Oracle's Vault");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    assert!(!legal(&g, Action::Activate(v, 1)), "no bricks yet");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(g.objects[v.0 as usize].kind_counters, 1);
    assert!(legal(&g, Action::Cast(bolt)));
    g.objects[v.0 as usize].kind_counters = 3;
    g.objects[v.0 as usize].tapped = false;
    let dread = top(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(v, 1));
    run(&mut g, first);
    assert_eq!(zone(&g, dread), Zone::Exile);
    act(&mut g, Action::Cast(dread));
    run(&mut g, first);
    assert_eq!(zone(&g, dread), Zone::Battlefield, "cast free");
}

#[test]
fn exploratory_mission_exiles_to_a_nonland_card_and_adds_red_at_five() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Exploratory Mission");
    g.objects[m.0 as usize].quest = 4;
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let plains = top(&mut g, 0, "Plains");
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    run(&mut g, first);
    assert_eq!(g.objects[m.0 as usize].quest, 5);
    assert_eq!((zone(&g, plains), zone(&g, bolt)), (Zone::Exile, Zone::Exile));
    assert_eq!(g.players[0].pool.len(), 2, "{{R}}{{R}}");
    assert!(legal(&g, Action::Cast(bolt)), "paid with the red mana");
}

#[test]
fn exploratory_mission_adds_nothing_below_five() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Exploratory Mission");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    run(&mut g, first);
    assert_eq!(g.objects[m.0 as usize].quest, 1);
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert!(g.players[0].pool.is_empty());
}

#[test]
fn apex_of_power_from_hand_adds_ten_and_casts_spells_not_lands() {
    let mut g = game_with(2, 3);
    let apex = hand(&mut g, 0, "Apex of Power");
    let forest = top(&mut g, 0, "Forest");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    for _ in 0..5 {
        top(&mut g, 0, "Plains");
    }
    act(&mut g, Action::Cast(apex));
    run(&mut g, prefer(Action::Mode(3))); // red
    assert_eq!((zone(&g, bolt), zone(&g, forest)), (Zone::Exile, Zone::Exile));
    assert_eq!(g.players[0].pool.len(), 10);
    assert!(legal(&g, Action::Cast(bolt)));
    assert!(!legal(&g, Action::PlayLand(forest)), "spells only");
}

// ---- casts as an ability resolves ----

#[test]
fn velomachus_casts_up_to_its_power_free_and_bottoms_the_rest() {
    let mut g = game_with(2, 0);
    let v = put(&mut g, 0, "Velomachus Lorehold");
    let dread = top(&mut g, 0, "Colossal Dreadmaw");
    let div = top(&mut g, 0, "Divination");
    for _ in 0..5 {
        top(&mut g, 0, "Plains");
    }
    attack(&mut g, v, first);
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(legal(&g, Action::Cast(div)));
    assert!(
        !legal(&g, Action::Cast(dread)),
        "a creature, not an instant or sorcery"
    );
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), n + 2);
    assert!(
        g.players[0].library[..6].contains(&dread),
        "the rest on the bottom"
    );
}

#[test]
fn diviner_of_mist_mills_and_casts_a_small_spell_then_exiles_it() {
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Diviner of Mist");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    for _ in 0..3 {
        top(&mut g, 0, "Plains");
    }
    let before = life(&g);
    attack(&mut g, d, first);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert!(legal(&g, Action::Cast(bolt)));
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 3);
    assert_eq!(zone(&g, bolt), Zone::Exile, "exiled instead of the graveyard");
}

#[test]
fn yennett_casts_an_odd_card_free_or_draws() {
    let mut g = game_with(2, 0);
    let y = put(&mut g, 0, "Yennett, Cryptic Sovereign");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0);
    attack(&mut g, y, first);
    assert!(legal(&g, Action::Cast(bolt)), "mana value 1");
    act(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, bolt), Zone::Hand, "not cast: drew it");
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn yennett_draws_an_even_card() {
    let mut g = game_with(2, 0);
    let y = put(&mut g, 0, "Yennett, Cryptic Sovereign");
    let bears = top(&mut g, 0, "Grizzly Bears");
    attack(&mut g, y, first);
    assert!(!matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn yennett_casting_it_draws_nothing() {
    let mut g = game_with(2, 0);
    let y = put(&mut g, 0, "Yennett, Cryptic Sovereign");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0);
    let before = life(&g);
    attack(&mut g, y, first);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before[1] - 3);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn epistolary_librarian_casts_up_to_the_attackers_from_hand() {
    let mut g = game_with(4, 0);
    let l = put(&mut g, 0, "Epistolary Librarian");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let div = hand(&mut g, 0, "Divination");
    let dread = hand(&mut g, 0, "Colossal Dreadmaw");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for c in [l, bears] {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::AttackPlayer(x, 2) if x == c))
            .expect("can attack seat 2");
        act(&mut g, a);
    }
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(
        legal(&g, Action::Cast(bolt)) && !legal(&g, Action::Cast(div)) && !legal(&g, Action::Cast(dread))
    );
    let before = life(&g);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g)[2], before[2] - 3);
}

// ---- permissions ----

#[test]
fn zaffai_casts_one_instant_or_sorcery_from_hand_free_each_turn() {
    let mut g = game_with(2, 0);
    let z = put(&mut g, 0, "Zaffai and the Tempests");
    let div = hand(&mut g, 0, "Divination");
    let div2 = hand(&mut g, 0, "Divination");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(div)));
    assert!(!legal(&g, Action::CastWith(bears, z)), "a creature");
    assert!(legal(&g, Action::CastWith(div, z)));
    act(&mut g, Action::CastWith(div, z));
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::Cast(div));
    let n = hand_len(&g, 0);
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), n + 2);
    assert!(!legal(&g, Action::CastWith(div2, z)), "once each turn");
}

#[test]
fn zaffai_does_nothing_on_an_opponents_turn() {
    let mut g = game_with(2, 0);
    let z = put(&mut g, 0, "Zaffai and the Tempests");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| {
        g.active == 1 && matches!(g.pending, Pending::Priority(0))
    });
    assert!(!legal(&g, Action::CastWith(bolt, z)));
}

#[test]
fn omnipresence_casts_free_up_to_your_creature_count() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Omnipresence");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let div = hand(&mut g, 0, "Divination");
    assert!(legal(&g, Action::Cast(bolt)) && legal(&g, Action::Cast(bears)));
    assert!(!legal(&g, Action::Cast(div)), "three is more than two creatures");
    act(&mut g, Action::Cast(bears));
    run(&mut g, first);
    assert!(legal(&g, Action::Cast(div)), "three creatures now");
}

#[test]
fn overflow_submatrix_casts_an_artifact_creature_from_the_graveyard_with_finality() {
    let mut g = game_with(2, 1);
    let o = put(&mut g, 0, "Overflow Submatrix");
    let thopter = graveyard(&mut g, 0, "Ornithopter");
    let myr = graveyard(&mut g, 0, "Myr Retriever");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::CastWith(bears, o)), "not an artifact");
    assert!(legal(&g, Action::CastWith(thopter, o)));
    act(&mut g, Action::CastWith(thopter, o));
    act(&mut g, Action::Cast(thopter));
    run(&mut g, first);
    assert_eq!(zone(&g, thopter), Zone::Battlefield);
    assert!(g.objects[thopter.0 as usize].finality);
    assert!(!legal(&g, Action::CastWith(myr, o)), "once each turn");
    // Dies: exiled instead.
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(thopter)]));
    assert_eq!(zone(&g, thopter), Zone::Exile);
}

#[test]
fn zefram_casts_an_artifact_from_the_top_once_and_spacecraft_get_two_more_charge() {
    let mut g = game_with(2, 1);
    let z = put(&mut g, 0, "Zefram Cochrane, Warp Pioneer");
    let ring = top(&mut g, 0, "Sol Ring");
    let sphere = top(&mut g, 0, "Borg Scout Sphere");
    assert!(legal(&g, Action::CastWith(sphere, z)));
    act(&mut g, Action::CastWith(sphere, z));
    act(&mut g, Action::Cast(sphere));
    run(&mut g, first);
    assert_eq!(zone(&g, sphere), Zone::Battlefield);
    assert_eq!(g.objects[sphere.0 as usize].kind_counters, 2);
    assert!(!legal(&g, Action::CastWith(ring, z)), "once each turn");
}

#[test]
fn zefram_doesnt_cast_a_nonartifact_from_the_top() {
    let mut g = game_with(2, 1);
    let z = put(&mut g, 0, "Zefram Cochrane, Warp Pioneer");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    assert!(!legal(&g, Action::CastWith(bolt, z)) && !legal(&g, Action::Cast(bolt)));
}

#[test]
fn brainstealer_dragon_exiles_each_opponents_top_and_punishes_their_permanents_four_seats() {
    let mut g = game_with(4, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    put(&mut g, 0, "Brainstealer Dragon");
    let tops: Vec<ObjId> = (1..4).map(|q| top(&mut g, q, "Grizzly Bears")).collect();
    let t0 = tops[0];
    advance(&mut g, |g| {
        g.objects[t0.0 as usize].zone == Zone::Exile && g.items.is_empty()
    });
    for &t in &tops {
        assert_eq!(zone(&g, t), Zone::Exile);
    }
    let before = life(&g);
    // Next turn of player 0 (four seats on): cast seat 2's Bears with Plains.
    advance(&mut g, |g| {
        g.active == 0 && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(0))
    });
    assert!(legal(&g, Action::Cast(tops[1])), "{{1}}{{G}} with Plains");
    act(&mut g, Action::Cast(tops[1]));
    run(&mut g, first);
    assert_eq!(zone(&g, tops[1]), Zone::Battlefield);
    let after = life(&g);
    assert_eq!(after[2], before[2] - 2, "seat 2 owns it");
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn suspend_aggression_lets_each_owner_play_their_card() {
    let mut g = game_with(4, 2);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mine = top(&mut g, 0, "Lightning Bolt");
    let s = hand(&mut g, 0, "Suspend Aggression");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!((zone(&g, theirs), zone(&g, mine)), (Zone::Exile, Zone::Exile));
    assert!(legal(&g, Action::Cast(mine)), "mine to cast");
    assert_eq!(
        g.objects[theirs.0 as usize].playable.map(|x| x.0),
        Some(2),
        "its owner may play it"
    );
    advance(&mut g, |g| {
        g.active == 2 && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(2))
    });
    assert!(legal(&g, Action::Cast(theirs)));
}

#[test]
fn overflow_submatrix_pays_for_a_creature_that_costs_mana() {
    let mut g = game_with(2, 0);
    let o = put(&mut g, 0, "Overflow Submatrix");
    let myr = graveyard(&mut g, 0, "Myr Retriever");
    put(&mut g, 0, "Plains");
    assert!(!legal(&g, Action::CastWith(myr, o)), "{{2}} with one land");
    put(&mut g, 0, "Plains");
    assert!(legal(&g, Action::CastWith(myr, o)));
    act(&mut g, Action::CastWith(myr, o));
    act(&mut g, Action::Cast(myr));
    run(&mut g, first);
    assert_eq!(zone(&g, myr), Zone::Battlefield);
    assert!(g.objects[myr.0 as usize].finality);
    assert!(g
        .permanents(0)
        .filter(|&l| g.types_of(l).land)
        .all(|l| g.objects[l.0 as usize].tapped));
}

#[test]
fn omnipresence_casts_an_adventure_by_the_half_cast() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Omnipresence");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Sol Ring"); // Petty Theft's target
    let bb = hand(&mut g, 0, "Brazen Borrower // Petty Theft");
    assert!(legal(&g, Action::CastOmen(bb)), "Petty Theft: mana value 2, free");
    assert!(
        !legal(&g, Action::Cast(bb)),
        "Brazen Borrower: mana value 3, no lands"
    );
}

#[test]
fn suspend_aggression_runs_out_after_the_owners_next_turn() {
    let mut g = game_with(4, 2);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let s = hand(&mut g, 0, "Suspend Aggression");
    top(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    let start = g.turn;
    advance(&mut g, |g| {
        g.active == 2 && g.turn > start && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(2))
    });
    let theirs_turn = g.turn;
    assert!(legal(&g, Action::Cast(theirs)));
    advance(&mut g, |g| {
        g.active == 2
            && g.turn > theirs_turn
            && g.step == Step::Main1
            && matches!(g.pending, Pending::Priority(2))
    });
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert!(
        !legal(&g, Action::Cast(theirs)),
        "only until the end of their next turn"
    );
}

#[test]
fn every_lane_w5_zone1_card_is_supported() {
    for name in bolt_cards::scripts::W5_ZONE1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Melek, Izzet Paragon: [needs:zone-cast][needs:copy] cast instants and sorceries from the top; copy
    //   those cast from the library (no "cast from your library" trigger).
    // Spelltwine: [needs:copy] copies of two graveyard cards cast "if able" (no mandatory copy cast).
    // Brazen Bluff: [needs:choice] the spell's controller may exile it.
    // Havengul Lich: [needs:other] gains all activated abilities of the card cast.
    // The Holodeck: [needs:other] permanent cards from outside the game.
}

#[test]
fn only_lane_w5_zone1_cards_use_the_zone1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_ZONE1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_zone1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics
                );
                s.contains("LaneW5cZone1") || s.contains("W5cZone1PlainsOrSmallPermanent")
            }
        });
        if uses {
            assert!(mine.contains(&d.name.as_str()), "{} uses a zone1 piece", d.name);
        }
    }
}
