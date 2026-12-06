//! Mac lane N: Phenax, God of Deception (NL 65, mill), lane N's half. One behaviour test (or a few)
//! per card; the engine pieces are in bolt-core/src/game/lp_n.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

/// Untaps the lands of the card's owner, then casts `card` and resolves (common::play).
fn play(g: &mut Game, card: ObjId, targets: &[Target], answers: &[Action]) {
    let p = g.obj(card).controller;
    untap_lands(g, p);
    common::play(g, card, false, targets, answers);
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Goes to player 0's declare attackers step and attacks with `attackers`.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn yard(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .count()
}

/// Player 0 casts Traumatize at `q` (half their library, rounded down, milled).
fn traumatize(g: &mut Game, q: usize, answers: &[Action]) {
    let t = hand(g, 0, "Traumatize");
    play(g, t, &[Target::Player(q)], answers);
}

#[test]
fn every_lane_lp_n_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_N_SCRIPTED {
        supported(name);
    }
}

// ---- Traumatize ----

#[test]
fn traumatize_mills_half_the_library_rounded_down() {
    let mut g = table();
    library(&mut g, 1, "Grizzly Bears"); // make the library odd or even, whichever it isn't
    let before = lib(&g, 1);
    let yard_before = yard(&g, 1);
    traumatize(&mut g, 1, &[]);
    assert_eq!(lib(&g, 1), before - before / 2);
    assert_eq!(yard(&g, 1), yard_before + before / 2);
}

// ---- Terisian Mindbreaker ----

#[test]
fn terisian_mindbreaker_attack_mills_half_rounded_up() {
    let mut g = table();
    let m = ready(&mut g, 0, "Terisian Mindbreaker");
    if lib(&g, 1).is_multiple_of(2) {
        library(&mut g, 1, "Plains");
    }
    let before = lib(&g, 1);
    assert!(!before.is_multiple_of(2));
    attack(&mut g, &[m]);
    advance(&mut g, |g| g.items.is_empty() && g.step != Step::DeclareAttackers);
    assert_eq!(lib(&g, 1), before / 2, "half rounded up milled");
}

#[test]
fn terisian_mindbreaker_unearths_from_the_graveyard() {
    let mut g = table();
    let m = grave(&mut g, 0, "Terisian Mindbreaker");
    let unearth = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == m))
        .expect("unearth offered");
    act(&mut g, unearth);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert!(g.keywords(m).has(Keywords::HASTE));
}

// ---- Mind Grind ----

#[test]
fn mind_grind_reveals_until_x_lands_and_isnt_a_mill() {
    let mut g = table();
    // Zellix would make a Horror if a creature card were milled: revealing isn't milling.
    put(&mut g, 0, "Zellix, Sanity Flayer");
    // Top of the opponent's library: Bears, Plains, Shivan Dragon, Plains, then more Plains.
    library(&mut g, 1, "Plains");
    library(&mut g, 1, "Shivan Dragon");
    library(&mut g, 1, "Plains");
    let bears = library(&mut g, 1, "Grizzly Bears");
    let before = lib(&g, 1);
    let grind = hand(&mut g, 0, "Mind Grind");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::CastX(grind, 0)), "X can't be 0");
    assert!(legal.contains(&Action::CastX(grind, 2)));
    act(&mut g, Action::CastX(grind, 2));
    resolve_all(&mut g, &[]);
    assert_eq!(lib(&g, 1), before - 4, "Bears, Plains, Dragon, Plains");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Horror"), 0, "not milled");
}

// ---- Mindcrank ----

#[test]
fn mindcrank_mills_the_life_an_opponent_loses() {
    let mut g = table();
    put(&mut g, 0, "Mindcrank");
    let before = lib(&g, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, &[Target::Player(1)], &[]);
    assert_eq!(lib(&g, 1), before - 3);
    // Your own life loss doesn't.
    let mine = lib(&g, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, &[Target::Player(0)], &[]);
    assert_eq!(lib(&g, 0), mine);
}

// ---- Mirelurk Queen ----

#[test]
fn mirelurk_queen_gives_rad_and_grows_once_each_turn_on_nonland_mills() {
    let mut g = table();
    let q = hand(&mut g, 0, "Mirelurk Queen");
    play(&mut g, q, &[], &[Action::Target(Target::Player(1))]);
    assert_eq!(g.t8.rad[1].0, 2, "two rad counters");
    // A mill of lands only doesn't trigger it.
    let hand_before = g.players[0].hand.len();
    traumatize(&mut g, 0, &[]); // player 0's library is all Plains
    assert_eq!(g.players[0].hand.len(), hand_before);
    assert_eq!(g.obj(q).counters, 0);
    // Nonland cards milled: draw a card, then a +1/+1 counter.
    library(&mut g, 1, "Grizzly Bears");
    traumatize(&mut g, 1, &[]);
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
    assert_eq!(g.obj(q).counters, 1);
    // Only once each turn.
    library(&mut g, 1, "Grizzly Bears");
    traumatize(&mut g, 1, &[]);
    assert_eq!(g.obj(q).counters, 1);
}

#[test]
fn mirelurk_queens_rad_counters_mill_at_the_players_precombat_main() {
    let mut g = table();
    let q = hand(&mut g, 0, "Mirelurk Queen");
    play(&mut g, q, &[], &[Action::Target(Target::Player(1))]);
    let before = lib(&g, 1);
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.items.is_empty()
    });
    // Player 1 drew one and milled two Plains (lands: no life lost, rad counters stay).
    assert_eq!(lib(&g, 1), before - 3);
    assert_eq!(g.t8.rad[1].0, 2);
}

// ---- Mortivore ----

#[test]
fn mortivore_counts_creature_cards_in_all_graveyards_and_regenerates() {
    let mut g = table();
    let m = put(&mut g, 0, "Mortivore");
    grave(&mut g, 0, "Grizzly Bears");
    grave(&mut g, 1, "Shivan Dragon");
    grave(&mut g, 1, "Lightning Bolt");
    assert_eq!(pt(&g, m), (2, 2));
    act(&mut g, Action::Activate(m, 0));
    resolve_all(&mut g, &[]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, &[obj(m)], &[]);
    assert_eq!(g.obj(m).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(m).tapped);
}

// ---- Nighthowler ----

#[test]
fn nighthowler_as_a_creature_and_bestowed() {
    let mut g = table();
    grave(&mut g, 1, "Grizzly Bears");
    grave(&mut g, 1, "Shivan Dragon");
    let n = hand(&mut g, 0, "Nighthowler");
    play(&mut g, n, &[], &[]);
    assert_eq!(pt(&g, n), (2, 2));

    let mut g = table();
    grave(&mut g, 1, "Grizzly Bears");
    grave(&mut g, 1, "Shivan Dragon");
    grave(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let n = hand(&mut g, 0, "Nighthowler");
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastAlternative(n));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(n).attached_to.map(|x| x.0), Some(bears));
    assert!(!g.types_of(n).creature, "an Aura while attached");
    assert_eq!(pt(&g, bears), (5, 5));
}

// ---- Phenax, God of Deception ----

#[test]
fn phenax_gives_creatures_a_toughness_mill_and_isnt_a_creature_without_devotion() {
    let mut g = table();
    let phenax = put(&mut g, 0, "Phenax, God of Deception");
    assert!(!g.types_of(phenax).creature, "devotion below seven");
    let wall = ready(&mut g, 0, "Typhoid Rats");
    let legal = g.legal_actions();
    assert!(
        !legal
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == phenax)),
        "Phenax isn't a creature"
    );
    let ability = legal
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == wall))
        .expect("the granted ability");
    let before = lib(&g, 1);
    act(&mut g, ability);
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(lib(&g, 1), before - g.toughness(wall) as usize);
    assert!(g.obj(wall).tapped);
    // An opponent's creature doesn't have it.
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == theirs)));
}

#[test]
fn phenax_is_a_creature_with_seven_devotion() {
    let mut g = table();
    let phenax = put(&mut g, 0, "Phenax, God of Deception"); // {U}{B}: 2
    put(&mut g, 0, "Gray Merchant of Asphodel"); // {B}{B}: 4
    put(&mut g, 0, "Mortivore"); // {B}{B}: 6
    assert!(!g.types_of(phenax).creature);
    put(&mut g, 0, "Typhoid Rats"); // {B}: 7
    assert!(g.types_of(phenax).creature);
    assert_eq!(pt(&g, phenax), (4, 7));
}

// ---- Riddlekeeper ----

#[test]
fn riddlekeeper_mills_the_attackers_controller_two() {
    let mut g = table();
    put(&mut g, 1, "Riddlekeeper");
    let a = ready(&mut g, 0, "Grizzly Bears");
    let b = ready(&mut g, 0, "Llanowar Elves");
    let before = lib(&g, 0);
    attack(&mut g, &[a, b]);
    advance(&mut g, |g| g.items.is_empty() && g.step != Step::DeclareAttackers);
    assert_eq!(lib(&g, 0), before - 4, "two for each attacker");
}

// ---- Screeching Scorchbeast ----

#[test]
fn screeching_scorchbeast_attack_gives_each_player_two_rad() {
    let mut g = table();
    let s = ready(&mut g, 0, "Screeching Scorchbeast");
    attack(&mut g, &[s]);
    advance(&mut g, |g| g.items.is_empty() && g.step != Step::DeclareAttackers);
    assert_eq!((g.t8.rad[0].0, g.t8.rad[1].0), (2, 2));
}

#[test]
fn screeching_scorchbeast_makes_a_zombie_per_nonland_card_milled_once_each_turn() {
    let mut g = table();
    put(&mut g, 0, "Screeching Scorchbeast");
    library(&mut g, 1, "Grizzly Bears");
    library(&mut g, 1, "Shivan Dragon");
    library(&mut g, 1, "Lightning Bolt");
    // Decline the first time: it can still be done later this turn.
    let t = hand(&mut g, 0, "Traumatize");
    play(&mut g, t, &[Target::Player(1)], &[Action::No]);
    assert_eq!(tokens(&g, 0, "Zombie Mutant"), 0);
    library(&mut g, 1, "Grizzly Bears");
    library(&mut g, 1, "Shivan Dragon");
    traumatize(&mut g, 1, &[Action::Yes]);
    assert_eq!(tokens(&g, 0, "Zombie Mutant"), 2, "that many");
    library(&mut g, 1, "Grizzly Bears");
    traumatize(&mut g, 1, &[Action::Yes]);
    assert_eq!(tokens(&g, 0, "Zombie Mutant"), 2, "only once each turn");
}

// ---- Sepulchral Primordial ----

#[test]
fn sepulchral_primordial_takes_a_creature_card_from_the_opponents_graveyard() {
    let mut g = table();
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    let mine = grave(&mut g, 0, "Grizzly Bears");
    let p = hand(&mut g, 0, "Sepulchral Primordial");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(p));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(obj(mine))),
        "an opponent's graveyard"
    );
    assert!(legal.contains(&Action::No), "up to one");
    act(&mut g, Action::Target(obj(dragon)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).controller, 0);
    assert_eq!(g.obj(dragon).owner, 1);
    assert!(g.keywords(p).has(Keywords::INTIMIDATE));
}

// ---- Sewer Nemesis ----

#[test]
fn sewer_nemesis_counts_the_chosen_opponents_graveyard() {
    let mut g = table();
    for _ in 0..3 {
        grave(&mut g, 1, "Plains");
    }
    let n = hand(&mut g, 0, "Sewer Nemesis");
    play(&mut g, n, &[], &[Action::Mode(0)]);
    assert_eq!(pt(&g, n), (3, 3));
    traumatize(&mut g, 1, &[]);
    assert_eq!(pt(&g, n).0 as usize, yard(&g, 1));
}

#[test]
fn sewer_nemesis_chosen_player_mills_a_card_per_spell() {
    let mut g = table();
    grave(&mut g, 0, "Plains");
    let n = hand(&mut g, 0, "Sewer Nemesis");
    play(&mut g, n, &[], &[Action::Mode(1)]);
    // Sewer Nemesis itself was cast before it was chosen; player 0's graveyard holds the Plains.
    assert_eq!(pt(&g, n), (1, 1));
    let before = lib(&g, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, &[Target::Player(1)], &[]);
    assert_eq!(lib(&g, 0), before - 1, "the trigger mills one");
    assert_eq!(pt(&g, n), (3, 3), "Plains, the milled card, Lightning Bolt");
}

// ---- Tree of Perdition ----

#[test]
fn tree_of_perdition_exchanges_life_and_toughness() {
    let mut g = table();
    let tree = ready(&mut g, 0, "Tree of Perdition");
    let life = g.players[1].life;
    act(&mut g, Action::Activate(tree, 0));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(Target::Player(0))),
        "target opponent"
    );
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, 13);
    assert_eq!(pt(&g, tree), (0, life));
}

// ---- Uchuulon ----

#[test]
fn uchuulon_power_counts_crabs_oozes_horrors_and_copies_itself() {
    let mut g = table();
    let u = put(&mut g, 0, "Uchuulon");
    assert_eq!(pt(&g, u), (1, 4));
    put(&mut g, 0, "Zellix, Sanity Flayer"); // a Horror
    assert_eq!(pt(&g, u), (2, 4));
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(dragon)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Exile);
    let copies: Vec<ObjId> = g
        .permanents(0)
        .filter(|&c| c != u && g.def_of(c).name == "Uchuulon")
        .collect();
    assert_eq!(copies.len(), 1, "a token copy");
    assert!(g.is_token(copies[0]));
    assert_eq!(pt(&g, u), (3, 4));
}

#[test]
fn uchuulon_makes_no_copy_without_exiling() {
    let mut g = table();
    put(&mut g, 0, "Uchuulon");
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::No); // up to one: none
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(
        g.permanents(0)
            .filter(|&c| g.def_of(c).name == "Uchuulon")
            .count(),
        1
    );
}

// ---- Visions of Beyond ----

#[test]
fn visions_of_beyond_draws_one_or_three() {
    let mut g = table();
    let before = g.players[0].hand.len();
    let v = hand(&mut g, 0, "Visions of Beyond");
    play(&mut g, v, &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
    for _ in 0..20 {
        grave(&mut g, 1, "Plains");
    }
    let before = g.players[0].hand.len();
    let v = hand(&mut g, 0, "Visions of Beyond");
    play(&mut g, v, &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 3);
}

// ---- Memory Plunder ----

#[test]
fn memory_plunder_casts_an_opponents_sorcery_free() {
    let mut g = table();
    let div = grave(&mut g, 1, "Lightning Bolt");
    let mine = grave(&mut g, 0, "Lightning Bolt");
    let mp = hand(&mut g, 0, "Memory Plunder");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(mp));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Target(obj(mine))),
        "an opponent's graveyard"
    );
    act(&mut g, Action::Target(obj(div)));
    // Tap every land, so the Bolt is cast without paying.
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    while !matches!(g.pending, Pending::FreeCast(_)) {
        assert!(!g.items.is_empty(), "the free-cast window opens: {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let life = g.players[1].life;
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Cast(x) | Action::CastFromGraveyard(x) if *x == div))
        .unwrap_or_else(|| panic!("the Bolt castable free: {:?}", g.legal_actions()));
    act(&mut g, cast);
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, life - 3);
    assert_eq!(g.obj(div).zone, Zone::Graveyard);
    assert_eq!(g.obj(div).owner, 1);
}

// ---- Zellix, Sanity Flayer ----

#[test]
fn zellix_makes_a_horror_when_a_player_mills_creature_cards() {
    let mut g = table();
    let z = ready(&mut g, 0, "Zellix, Sanity Flayer");
    act(&mut g, Action::Activate(z, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Horror"), 0, "three Plains");
    library(&mut g, 1, "Grizzly Bears");
    library(&mut g, 1, "Shivan Dragon");
    traumatize(&mut g, 1, &[]);
    assert_eq!(
        tokens(&g, 0, "Horror"),
        1,
        "one or more creature cards: one token"
    );
    // Your own mills count too ("a player").
    library(&mut g, 0, "Grizzly Bears");
    traumatize(&mut g, 0, &[]);
    assert_eq!(tokens(&g, 0, "Horror"), 2);
}
