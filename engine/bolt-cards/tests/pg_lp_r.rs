//! Mac lane R, K'rrik, Son of Yawgmoth (NL 99): the deck's cards and their engine pieces in
//! game/lp_r.rs. One behaviour test (or more) per card.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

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

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Activates ability `n` of `id` with these targets, then passes until the stack is empty.
fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

/// Taps every land `p` controls.
fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
}

/// Player 0 attacks with `attackers`; player 1 blocks as `blocks` (blocker, attacker); the game
/// goes on to the second main phase.
fn attack(g: &mut Game, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    if !blocks.is_empty() {
        advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
        act(g, Action::FinishBlocks);
    }
    advance(g, |g| g.step == Step::Main2);
}

/// Kills `victim` with Visara the Dreadful (a creature dies this turn), answering what comes up.
fn kill(g: &mut Game, victim: ObjId, answers: &[Action]) {
    let visara = ready(g, 0, "Visara the Dreadful");
    activate(g, visara, 0, &[obj(victim)], answers);
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

#[test]
fn every_lane_lp_r_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_R_SCRIPTED {
        supported(name);
    }
}

// ---- Dread ----

#[test]
fn dread_destroys_a_creature_that_damages_you() {
    let mut g = table();
    put(&mut g, 0, "Dread");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let life = g.players[0].life;
    g.start_turn(4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "destroyed by Dread");
}

#[test]
fn dread_shuffles_itself_into_its_library_from_a_graveyard() {
    let mut g = table();
    let dread = put(&mut g, 1, "Dread");
    let size = g.players[1].library.len();
    kill(&mut g, dread, &[]);
    assert_eq!(g.obj(dread).zone, Zone::Library);
    assert_eq!(g.players[1].library.len(), size + 1);
}

// ---- Geth, Lord of the Vault ----

#[test]
fn geth_takes_an_artifact_or_creature_card_with_mana_value_x_tapped_then_its_owner_mills_x() {
    let mut g = table();
    let geth = put(&mut g, 0, "Geth, Lord of the Vault");
    let dragon = grave(&mut g, 1, "Shivan Dragon"); // 6
    let ring = grave(&mut g, 1, "Sol Ring"); // 1, an artifact
    let murder = grave(&mut g, 1, "Murder"); // 3, an instant
    let mine = grave(&mut g, 0, "Grizzly Bears");
    let x = |x| Action::ActivateX {
        id: geth,
        n: 0,
        victim: None,
        x,
    };
    assert!(legal(&g, x(1)) && legal(&g, x(6)));
    assert!(!legal(&g, x(3)), "only an instant has mana value 3");
    assert!(!legal(&g, x(2)), "your own graveyard's Grizzly Bears");
    act(&mut g, x(6));
    assert!(!legal(&g, Action::Target(obj(ring))), "mana value 1");
    assert!(!legal(&g, Action::Target(obj(murder))));
    assert!(!legal(&g, Action::Target(obj(mine))));
    let size = g.players[1].library.len();
    act(&mut g, Action::Target(obj(dragon)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert!(g.obj(dragon).tapped);
    assert_eq!((g.obj(dragon).controller, g.obj(dragon).owner), (0, 1));
    assert_eq!(g.players[1].library.len(), size - 6, "that player mills X");
}

// ---- Gild ----

#[test]
fn gild_exiles_a_creature_and_makes_gold_that_sacrifices_untapped_or_not() {
    let mut g = table();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let gild = hand(&mut g, 0, "Gild");
    play(&mut g, gild, false, &[obj(dragon)], &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Exile);
    let gold = tokens(&g, 0, "Gold");
    assert_eq!(gold.len(), 1);
    let gold = gold[0];
    assert!(g.types_of(gold).artifact && !g.types_of(gold).creature);
    // No {T} in its cost: even tapped, it pays for a white spell with every land tapped.
    g.objects[gold.0 as usize].tapped = true;
    tap_lands(&mut g, 0);
    let lions = hand(&mut g, 0, "Savannah Lions");
    assert!(legal(&g, Action::Cast(lions)));
    play(&mut g, lions, false, &[], &[]);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Gold").is_empty(), "sacrificed for the mana");
}

// ---- Gix's Command (modes in pairs: 01 02 03 12 13 23) ----

#[test]
fn gix_command_counters_and_lifelink_then_destroys_power_two_or_less() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let lions = put(&mut g, 1, "Savannah Lions");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let cmd = hand(&mut g, 0, "Gix's Command");
    act(&mut g, Action::CastModal(cmd, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(decision(&g), Decision::LpRCountersLifelinkUpToOne);
    assert!(picks(&g).contains(&dragon), "any creature, not targeted");
    resolve_all(&mut g, &[Action::Pick(bears)]);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "the counters came first");
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
}

#[test]
fn gix_command_returns_up_to_two_creature_cards_and_edicts_the_biggest() {
    let mut g = table();
    let a = grave(&mut g, 0, "Grizzly Bears");
    let b = grave(&mut g, 0, "Serra Angel");
    let c = grave(&mut g, 0, "Llanowar Elves");
    let murder = grave(&mut g, 0, "Murder");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let cmd = hand(&mut g, 0, "Gix's Command");
    act(&mut g, Action::CastModal(cmd, 5));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(decision(&g), Decision::LpRReturnCreatureCardsUpTo { left: 1 });
    assert!(!picks(&g).contains(&murder), "creature cards only");
    assert!(legal(&g, Action::No), "up to");
    resolve_all(&mut g, &[Action::Pick(a), Action::Pick(b)]);
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "two at most");
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "the greatest power");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);

    // Up to two: none.
    let mut g = table();
    let a = grave(&mut g, 0, "Grizzly Bears");
    let cmd = hand(&mut g, 0, "Gix's Command");
    act(&mut g, Action::CastModal(cmd, 1)); // counters (on no creature) and cards
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

// ---- Grave Betrayal ----

#[test]
fn grave_betrayal_returns_an_opponents_creature_at_the_end_step_as_a_black_zombie() {
    let mut g = table();
    put(&mut g, 0, "Grave Betrayal");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    kill(&mut g, bears, &[]);
    kill(&mut g, elves, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "not until the end step");
    advance(&mut g, |g| g.step == Step::End);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!((g.obj(bears).controller, g.obj(bears).owner), (0, 1));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.has_subtype(bears, "Zombie") && g.has_subtype(bears, "Bear"));
    assert_eq!(
        g.colors_of(bears),
        [false, false, true, false, true],
        "black and green"
    );
    assert_eq!(g.obj(elves).zone, Zone::Graveyard, "your own creature");
    // Still a black Zombie on later turns.
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(g.has_subtype(bears, "Zombie"));
    assert!(g.colors_of(bears)[2]);
}

// ---- Harvester of Souls ----

#[test]
fn harvester_of_souls_may_draw_when_another_nontoken_creature_dies() {
    for draw in [true, false] {
        let mut g = table();
        put(&mut g, 0, "Harvester of Souls");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let cards = g.players[0].hand.len();
        kill(&mut g, bears, &[if draw { Action::Yes } else { Action::No }]);
        assert_eq!(g.players[0].hand.len(), cards + usize::from(draw));
    }
}

// ---- Lake of the Dead ----

#[test]
fn lake_of_the_dead_sacrifices_a_swamp_to_enter_and_taps_for_black() {
    let mut g = table();
    let swamp = g.permanents(0).find(|&x| g.def_of(x).name == "Swamp").unwrap();
    let lake = hand(&mut g, 0, "Lake of the Dead");
    act(&mut g, Action::PlayLand(lake));
    assert_eq!(decision(&g), Decision::LpRSacrificeSwamp { card: lake });
    assert_eq!(picks(&g).len(), 5, "the five Swamps");
    assert!(!legal(&g, Action::No));
    act(&mut g, Action::Pick(swamp));
    assert_eq!(g.obj(swamp).zone, Zone::Graveyard);
    assert_eq!(g.obj(lake).zone, Zone::Battlefield);
    assert_eq!(g.players[0].lands_played, 1);
    assert!(g.def_of(lake).mana.is_some(), "it taps for black");
    // {T}, Sacrifice a Swamp: Add {B}{B}{B}{B}.
    let swamps = g.permanents(0).filter(|&x| g.def_of(x).name == "Swamp").count();
    let swamp = g.permanents(0).find(|&x| g.def_of(x).name == "Swamp").unwrap();
    let pool = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(lake, 0, swamp));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(swamp).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), pool + 4);
    assert_eq!(
        g.permanents(0).filter(|&x| g.def_of(x).name == "Swamp").count(),
        swamps - 1
    );
    assert!(g.obj(lake).tapped);
}

#[test]
fn lake_of_the_dead_without_a_swamp_goes_to_the_graveyard() {
    let mut g = table();
    let swamps: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).name == "Swamp").collect();
    for s in swamps {
        g.objects[s.0 as usize].zone = Zone::Graveyard;
        g.battlefield.retain(|&x| x != s);
    }
    let lake = hand(&mut g, 0, "Lake of the Dead");
    act(&mut g, Action::PlayLand(lake));
    assert_eq!(g.obj(lake).zone, Zone::Graveyard);
    assert_eq!(g.players[0].lands_played, 1);
}

// ---- Lord of the Void ----

#[test]
fn lord_of_the_void_exiles_seven_and_takes_a_creature_among_them() {
    let mut g = table();
    let lord = ready(&mut g, 0, "Lord of the Void");
    let deep = library(&mut g, 1, "Serra Angel"); // eighth from the top: stays
    let bears = library(&mut g, 1, "Grizzly Bears");
    for _ in 0..4 {
        library(&mut g, 1, "Plains");
    }
    let dragon = library(&mut g, 1, "Shivan Dragon");
    let murder = library(&mut g, 1, "Murder");
    let size = g.players[1].library.len();
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(lord));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![bears, dragon];
    want.sort();
    assert_eq!(offered, want, "the creature cards among the seven");
    assert!(!legal(&g, Action::No), "a creature card must be chosen");
    act(&mut g, Action::Pick(dragon));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!((g.obj(dragon).controller, g.obj(dragon).owner), (0, 1));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(murder).zone, Zone::Exile);
    assert_eq!(g.obj(deep).zone, Zone::Library);
    assert_eq!(g.players[1].library.len(), size - 7);
}

// ---- Malicious Affliction ----

#[test]
fn malicious_affliction_destroys_a_nonblack_creature_without_a_copy_if_nothing_died() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ghoul = put(&mut g, 1, "Hungry Ghoul");
    let ma = hand(&mut g, 0, "Malicious Affliction");
    act(&mut g, Action::Cast(ma));
    assert!(!legal(&g, Action::Target(obj(ghoul))), "nonblack");
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]); // no morbid copy offered
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn malicious_affliction_morbid_copies_it_with_a_new_target() {
    let mut g = table();
    let lions = put(&mut g, 1, "Savannah Lions");
    kill(&mut g, lions, &[]);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let ma = hand(&mut g, 0, "Malicious Affliction");
    act(&mut g, Action::Cast(ma));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[Action::Yes, Action::Target(obj(dragon))]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "the copy");
}

// ---- Midnight Banshee ----

#[test]
fn midnight_banshee_puts_a_counter_on_each_nonblack_creature_in_your_upkeep() {
    let mut g = table();
    let banshee = put(&mut g, 0, "Midnight Banshee");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let ghoul = put(&mut g, 1, "Hungry Ghoul");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Draw);
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard, "a 1/1 with a -1/-1 counter");
    assert_eq!(g.toughness(ghoul), 2, "black");
    assert_eq!(g.toughness(banshee), 5);
    // Not in the opponent's upkeep.
    g.start_turn(6, 1);
    advance(&mut g, |g| g.step == Step::Draw);
    assert_eq!(g.toughness(bears), 1);
}

#[test]
fn midnight_banshee_wither_deals_damage_to_creatures_as_counters() {
    let mut g = table();
    let banshee = ready(&mut g, 0, "Midnight Banshee");
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    let life = g.players[1].life;
    attack(&mut g, &[banshee], &[(maw, banshee)]);
    assert_eq!(g.obj(maw).zone, Zone::Battlefield);
    assert_eq!((g.power(maw), g.toughness(maw)), (1, 1), "five -1/-1 counters");
    assert_eq!(g.obj(maw).damage, 0, "no damage marked");
    assert_eq!(g.obj(banshee).zone, Zone::Graveyard, "6 damage on a 5/5");
    assert_eq!(g.players[1].life, life);
}

// ---- Myojin of Night's Reach ----

#[test]
fn myojin_cast_from_hand_is_indestructible_until_it_spends_its_counter() {
    let mut g = table();
    let myojin = hand(&mut g, 0, "Myojin of Night's Reach");
    play(&mut g, myojin, false, &[], &[]);
    assert_eq!(g.obj(myojin).kind_counters, 1, "a divinity counter");
    assert!(g.keywords(myojin).has(Keywords::INDESTRUCTIBLE));
    for name in ["Grizzly Bears", "Murder", "Shivan Dragon"] {
        hand(&mut g, 1, name);
    }
    let theirs = g.players[1].hand.len();
    let mine = g.players[0].hand.len();
    activate(&mut g, myojin, 0, &[], &[]);
    assert!(g.players[1].hand.is_empty());
    assert_eq!(g.players[1].graveyard.len(), theirs);
    assert_eq!(g.players[0].hand.len(), mine, "only opponents");
    assert_eq!(g.obj(myojin).kind_counters, 0);
    assert!(!g.keywords(myojin).has(Keywords::INDESTRUCTIBLE));
    assert!(
        !legal(&g, Action::Activate(myojin, 0)),
        "no counter left to remove"
    );
}

#[test]
fn myojin_put_onto_the_battlefield_has_no_counter() {
    let mut g = table();
    let myojin = put(&mut g, 0, "Myojin of Night's Reach");
    assert_eq!(g.obj(myojin).kind_counters, 0);
    assert!(!g.keywords(myojin).has(Keywords::INDESTRUCTIBLE));
    kill(&mut g, myojin, &[]);
}

// ---- Reaper from the Abyss ----

#[test]
fn reaper_from_the_abyss_destroys_a_non_demon_at_each_end_step_after_a_death() {
    let mut g = table();
    put(&mut g, 0, "Reaper from the Abyss");
    let harvester = put(&mut g, 0, "Harvester of Souls");
    let lions = put(&mut g, 1, "Savannah Lions");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    kill(&mut g, lions, &[Action::No]); // Harvester's draw
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    assert!(!legal(&g, Action::Target(obj(harvester))), "a Demon");
    act(&mut g, Action::Target(obj(dragon)));
    resolve_all(&mut g, &[Action::No]); // Harvester's draw again
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
}

#[test]
fn reaper_from_the_abyss_does_nothing_if_no_creature_died() {
    let mut g = table();
    put(&mut g, 0, "Reaper from the Abyss");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn == 6);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
}

// ---- The Haunt of Hightower ----

#[test]
fn the_haunt_of_hightower_makes_the_defender_discard_and_grows_per_card_to_their_graveyard() {
    let mut g = table();
    let haunt = ready(&mut g, 0, "The Haunt of Hightower");
    let cards = g.players[1].hand.len();
    let life = (g.players[0].life, g.players[1].life);
    attack(&mut g, &[haunt], &[]);
    assert_eq!(g.players[1].hand.len(), cards - 1, "discarded");
    // 3/3, +1/+1 for the discarded card: 4 lifelink damage.
    assert_eq!(g.power(haunt), 4);
    assert_eq!(g.players[1].life, life.1 - 4);
    assert_eq!(g.players[0].life, life.0 + 4);
    // Any card to an opponent's graveyard, from anywhere (a creature dying); not your own.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    kill(&mut g, bears, &[]);
    assert_eq!(g.power(haunt), 5);
    kill(&mut g, elves, &[]);
    assert_eq!(g.power(haunt), 5, "your own graveyard");
}

// ---- Throne of Eldraine ----

/// Taps every land `p` controls except one of each name in `keep` (repeat a name for more).
fn leave_untapped(g: &mut Game, p: usize, keep: &[&str]) {
    tap_lands(g, p);
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for name in keep {
        let l = lands
            .iter()
            .copied()
            .find(|&l| g.objects[l.0 as usize].tapped && g.def_of(l).name == *name)
            .unwrap_or_else(|| panic!("an untapped {name}"));
        g.objects[l.0 as usize].tapped = false;
    }
}

#[test]
fn throne_of_eldraine_mana_casts_only_monocolored_spells_of_the_chosen_color() {
    let mut g = table();
    let throne = hand(&mut g, 0, "Throne of Eldraine");
    play(&mut g, throne, false, &[], &[Action::Mode(2)]); // black
    assert_eq!(g.obj(throne).zone, Zone::Battlefield);
    assert_eq!(g.obj(throne).chosen_color, Some(2));
    tap_lands(&mut g, 0);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let ghoul = hand(&mut g, 0, "Hungry Ghoul");
    assert!(!legal(&g, Action::Cast(bears)), "green");
    assert!(legal(&g, Action::Cast(ghoul)));
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::TapForMana(x, _) if *x == throne)),
        "restricted mana stays automatic"
    );
    play(&mut g, ghoul, false, &[], &[]);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    assert!(g.obj(throne).tapped);
}

#[test]
fn throne_of_eldraine_draws_two_paid_only_with_the_chosen_color() {
    let mut g = table();
    let throne = put(&mut g, 0, "Throne of Eldraine");
    g.objects[throne.0 as usize].chosen_color = Some(2); // black
    leave_untapped(&mut g, 0, &["Mountain", "Mountain", "Forest", "Swamp", "Swamp"]);
    assert!(!legal(&g, Action::Activate(throne, 0)), "two black mana");
    leave_untapped(&mut g, 0, &["Mountain", "Swamp", "Swamp", "Swamp"]);
    assert!(legal(&g, Action::Activate(throne, 0)));
    let cards = g.players[0].hand.len();
    activate(&mut g, throne, 0, &[], &[]);
    assert_eq!(g.players[0].hand.len(), cards + 2);
    let mountain = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Mountain" && !g.obj(x).tapped);
    assert!(mountain.is_some(), "the Mountain didn't pay");
}

// ---- Visara the Dreadful ----

#[test]
fn visara_destroys_target_creature() {
    let mut g = table();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let visara = ready(&mut g, 0, "Visara the Dreadful");
    activate(&mut g, visara, 0, &[obj(dragon)], &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert!(g.obj(visara).tapped);
}
