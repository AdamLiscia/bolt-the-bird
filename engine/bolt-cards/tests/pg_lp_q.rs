//! Mac lane Q, Counter Proliferation (Atraxa, NL 102): one behaviour test (or more) per card, the
//! engine pieces in game/lp_q.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone};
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

fn with_counters(g: &mut Game, p: usize, name: &str, n: i32) -> ObjId {
    let c = ready(g, p, name);
    g.objects[c.0 as usize].counters = n;
    c
}

/// A planeswalker on the battlefield with `loyalty`.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let c = ready(g, p, name);
    g.objects[c.0 as usize].loyalty = loyalty;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Casts `name` from `p`'s hand with these targets and answers, then passes until the stack is
/// empty.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
    c
}

/// Activates and resolves, answering with `answers`.
fn activate(g: &mut Game, a: Action, answers: &[Action]) {
    act(g, a);
    resolve_all(g, answers);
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

/// Player 0 attacks with `attackers`; player 1 makes `blocks` (blocker, attacker). Then passes to
/// the end of combat, answering each decision with `answers` in order.
fn combat(g: &mut Game, attackers: &[ObjId], blocks: &[(ObjId, ObjId)], answers: &[Action]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    let mut answers = answers.iter();
    while g.step != Step::EndCombat && g.step != Step::Main2 && !g.is_over() {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                for &(blocker, attacker) in blocks {
                    act(g, Action::Block { blocker, attacker });
                }
                Action::FinishBlocks
            }
            Pending::ChooseTarget(_) | Pending::Decide(_) => *answers
                .next()
                .unwrap_or_else(|| panic!("no answer for {:?}", g.legal_actions())),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(answers.next().is_none(), "unused answers");
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.creatures(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .collect()
}

#[test]
fn every_lane_lp_q_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_Q_SCRIPTED {
        supported(name);
    }
}

// ---- Ajani Goldmane ----

#[test]
fn ajani_goldmane_plus_one_gains_two_life() {
    let mut g = table();
    let ajani = walker(&mut g, 0, "Ajani Goldmane", 4);
    let life = g.players[0].life;
    activate(&mut g, Action::Loyalty(ajani, 0), &[]);
    assert_eq!(g.players[0].life, life + 2);
    assert_eq!(g.obj(ajani).loyalty, 5);
}

#[test]
fn ajani_goldmane_minus_one_counters_and_vigilance_for_your_creatures() {
    let mut g = table();
    let ajani = walker(&mut g, 0, "Ajani Goldmane", 4);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    activate(&mut g, Action::Loyalty(ajani, 1), &[]);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(theirs).counters, 0);
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(ajani).loyalty, 3);
}

#[test]
fn ajani_goldmanes_avatar_is_as_big_as_your_life_total() {
    let mut g = table();
    let ajani = walker(&mut g, 0, "Ajani Goldmane", 6);
    activate(&mut g, Action::Loyalty(ajani, 2), &[]);
    let avatar = tokens(&g, 0, "Avatar");
    assert_eq!(avatar.len(), 1);
    let life = g.players[0].life;
    assert_eq!((g.power(avatar[0]), g.toughness(avatar[0])), (life, life));
    assert!(g.colors_of(avatar[0])[0], "white");
    cast(&mut g, 0, "Lightning Bolt", &[Target::Player(0)], &[]);
    assert_eq!(g.power(avatar[0]), life - 3, "it changes with your life");
}

// ---- Ajani, the Greathearted ----

#[test]
fn ajani_the_greathearted_gives_vigilance_and_gains_three() {
    let mut g = table();
    let ajani = walker(&mut g, 0, "Ajani, the Greathearted", 5);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
    let life = g.players[0].life;
    activate(&mut g, Action::Loyalty(ajani, 0), &[]);
    assert_eq!(g.players[0].life, life + 3);
}

#[test]
fn ajani_the_greathearted_minus_two_counters_and_loyalty_on_other_planeswalkers() {
    let mut g = table();
    let ajani = walker(&mut g, 0, "Ajani, the Greathearted", 5);
    let other = walker(&mut g, 0, "Ajani Goldmane", 4);
    let theirs = walker(&mut g, 1, "Ajani Goldmane", 4);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    activate(&mut g, Action::Loyalty(ajani, 1), &[]);
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(
        g.obj(other).loyalty,
        5,
        "a loyalty counter on each other planeswalker"
    );
    assert_eq!(g.obj(ajani).loyalty, 3, "not on itself");
    assert_eq!(g.obj(theirs).loyalty, 4, "only yours");
}

// ---- Bred for the Hunt ----

#[test]
fn bred_for_the_hunt_draws_for_creatures_with_counters_that_connect() {
    let mut g = table();
    put(&mut g, 0, "Bred for the Hunt");
    let big = with_counters(&mut g, 0, "Grizzly Bears", 1);
    let plain = ready(&mut g, 0, "Grizzly Bears");
    let cards = g.players[0].hand.len();
    combat(&mut g, &[big, plain], &[], &[Action::Yes]);
    assert_eq!(
        g.players[0].hand.len(),
        cards + 1,
        "one draw: only the creature with a counter"
    );
}

// ---- Coalition Relic ----

#[test]
fn coalition_relic_stores_charge_and_pays_it_out_at_your_first_main_phase() {
    let mut g = table();
    let relic = ready(&mut g, 0, "Coalition Relic");
    activate(&mut g, Action::Activate(relic, 0), &[]);
    assert_eq!(g.obj(relic).kind_counters, 1);
    assert!(g.obj(relic).tapped);
    g.objects[relic.0 as usize].kind_counters = 2;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1 && g.items.is_empty());
    assert_eq!(g.obj(relic).kind_counters, 0, "all removed");
    assert_eq!(g.players[0].pool.len(), 2, "one mana of any color for each");
    assert!(g.players[0].pool.iter().all(|m| m.colors == [true; 5]));
}

// ---- Corpsejack Menace ----

#[test]
fn corpsejack_menace_doubles_the_counters_your_creature_enters_with() {
    let mut g = table();
    ready(&mut g, 0, "Corpsejack Menace");
    let ghave = cast(&mut g, 0, "Ghave, Guru of Spores", &[], &[]);
    assert_eq!(g.obj(ghave).counters, 10, "enters with twice five");
}

#[test]
fn corpsejack_menace_doesnt_double_an_opponents_creature() {
    let mut g = table();
    ready(&mut g, 0, "Corpsejack Menace");
    let ghave = with_counters(&mut g, 0, "Ghave, Guru of Spores", 5);
    let victim = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ghave, 1, victim));
    act(&mut g, Action::Target(obj(theirs)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(theirs).counters, 1, "not a creature you control");
    let victim = ready(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(ghave, 1, victim));
    act(&mut g, Action::Target(obj(ghave)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ghave).counters, 7, "twice one on yours");
}

// ---- Corrupted Conscience ----

#[test]
fn corrupted_conscience_steals_the_creature_and_gives_it_infect() {
    let mut g = table();
    let bears = ready(&mut g, 1, "Grizzly Bears");
    let aura = cast(&mut g, 0, "Corrupted Conscience", &[obj(bears)], &[]);
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let life = g.players[1].life;
    combat(&mut g, &[bears], &[], &[]);
    assert_eq!(g.players[1].poison, 2, "infect: poison counters");
    assert_eq!(g.players[1].life, life, "not life loss");
}

// ---- Custodi Soulbinders ----

#[test]
fn custodi_soulbinders_enters_with_a_counter_per_other_creature_and_makes_spirits() {
    let mut g = table();
    ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 1, "Grizzly Bears");
    ready(&mut g, 1, "Llanowar Elves");
    let custodi = cast(&mut g, 0, "Custodi Soulbinders", &[], &[]);
    assert_eq!(
        g.obj(custodi).counters,
        3,
        "other creatures on the battlefield, anyone's"
    );
    activate(&mut g, Action::Activate(custodi, 0), &[]);
    assert_eq!(g.obj(custodi).counters, 2);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
}

#[test]
fn custodi_soulbinders_alone_dies_as_a_zero_zero() {
    let mut g = table();
    let custodi = cast(&mut g, 0, "Custodi Soulbinders", &[], &[]);
    assert_eq!(zone(&g, custodi), Zone::Graveyard);
}

// ---- Darksteel Reactor ----

#[test]
fn darksteel_reactor_adds_a_charge_counter_each_upkeep() {
    let mut g = table();
    let reactor = ready(&mut g, 0, "Darksteel Reactor");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.pending == Pending::Decide(0));
    act(&mut g, Action::Yes);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(reactor).kind_counters, 1);
    assert!(g.keywords(reactor).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn darksteel_reactor_wins_at_twenty_charge_counters() {
    let mut g = table();
    let reactor = ready(&mut g, 0, "Darksteel Reactor");
    g.objects[reactor.0 as usize].kind_counters = 19;
    act(&mut g, Action::PassPriority);
    assert!(g.result.is_none(), "nineteen: not yet");
    let mut g = table();
    let reactor = ready(&mut g, 0, "Darksteel Reactor");
    g.objects[reactor.0 as usize].kind_counters = 20;
    advance(&mut g, |g| g.is_over());
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

// ---- Fathom Mage ----

#[test]
fn fathom_mage_draws_for_each_counter_put_on_it() {
    let mut g = table();
    ready(&mut g, 0, "Master Biomancer"); // power 2: it enters with two counters
    let cards = g.players[0].hand.len();
    let mage = cast(&mut g, 0, "Fathom Mage", &[], &[Action::Yes, Action::No]);
    assert_eq!(g.obj(mage).counters, 2);
    assert_eq!(
        g.players[0].hand.len(),
        cards + 1,
        "two triggers: one draw taken, one declined"
    );
}

#[test]
fn fathom_mage_evolves_and_draws() {
    let mut g = table();
    let mage = ready(&mut g, 0, "Fathom Mage");
    let cards = g.players[0].hand.len();
    cast(&mut g, 0, "Grizzly Bears", &[], &[Action::Yes]);
    assert_eq!(g.obj(mage).counters, 1, "evolve: a 2/2 is bigger");
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

// ---- Ghave, Guru of Spores ----

#[test]
fn ghave_enters_with_five_and_makes_saprolings_from_any_of_your_counters() {
    let mut g = table();
    let ghave = cast(&mut g, 0, "Ghave, Guru of Spores", &[], &[]);
    assert_eq!(g.obj(ghave).counters, 5);
    let bears = with_counters(&mut g, 0, "Grizzly Bears", 1);
    let plain = ready(&mut g, 0, "Llanowar Elves");
    let theirs = with_counters(&mut g, 1, "Grizzly Bears", 1);
    let choices = g.legal_actions();
    assert!(choices.contains(&Action::ActivateWith(ghave, 0, bears)));
    assert!(choices.contains(&Action::ActivateWith(ghave, 0, ghave)));
    assert!(
        !choices.contains(&Action::ActivateWith(ghave, 0, plain)),
        "no counter"
    );
    assert!(
        !choices.contains(&Action::ActivateWith(ghave, 0, theirs)),
        "not yours"
    );
    activate(&mut g, Action::ActivateWith(ghave, 0, bears), &[]);
    assert_eq!(g.obj(bears).counters, 0);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn ghave_sacrifices_a_creature_to_put_a_counter_on_target_creature() {
    let mut g = table();
    let ghave = with_counters(&mut g, 0, "Ghave, Guru of Spores", 2);
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let bears = ready(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ghave, 1, elves));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 1);
}

// ---- Master Biomancer ----

#[test]
fn master_biomancer_gives_entering_creatures_counters_and_makes_them_mutants() {
    let mut g = table();
    ready(&mut g, 0, "Master Biomancer");
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(g.obj(bears).counters, 2, "its power");
    assert!(g.has_subtype(bears, "Mutant"));
    assert!(g.has_subtype(bears, "Bear"));
}

#[test]
fn master_biomancer_only_helps_its_controllers_creatures() {
    let mut g = table();
    ready(&mut g, 1, "Master Biomancer");
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(g.obj(bears).counters, 0);
    assert!(!g.has_subtype(bears, "Mutant"));
}

// ---- Nykthos Paragon ----

#[test]
fn nykthos_paragon_puts_that_many_counters_once_each_turn() {
    let mut g = table();
    let paragon = ready(&mut g, 0, "Nykthos Paragon");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    let ajani = walker(&mut g, 0, "Ajani Goldmane", 4);
    activate(&mut g, Action::Loyalty(ajani, 0), &[Action::Yes]);
    assert_eq!(g.obj(bears).counters, 2, "two life: two counters");
    assert_eq!(g.obj(paragon).counters, 2, "on each creature you control");
    assert_eq!(g.obj(theirs).counters, 0);
    let other = walker(&mut g, 0, "Ajani, the Greathearted", 5);
    activate(&mut g, Action::Loyalty(other, 0), &[Action::Yes]);
    assert_eq!(g.obj(bears).counters, 2, "only once each turn");
}

// ---- Phyrexian Hydra ----

#[test]
fn phyrexian_hydra_turns_damage_into_minus_counters() {
    let mut g = table();
    let hydra = ready(&mut g, 0, "Phyrexian Hydra");
    cast(&mut g, 0, "Lightning Bolt", &[obj(hydra)], &[]);
    assert_eq!(g.obj(hydra).damage, 0, "prevented");
    assert_eq!(g.obj(hydra).counters, -3);
    assert_eq!((g.power(hydra), g.toughness(hydra)), (4, 4));
}

#[test]
fn phyrexian_hydra_has_infect() {
    let mut g = table();
    let hydra = ready(&mut g, 0, "Phyrexian Hydra");
    combat(&mut g, &[hydra], &[], &[]);
    assert_eq!(g.players[1].poison, 7);
}

// ---- Plaxcaster Frogling ----

#[test]
fn plaxcaster_frogling_grafts_and_gives_shroud_to_creatures_with_counters() {
    let mut g = table();
    let frog = cast(&mut g, 0, "Plaxcaster Frogling", &[], &[]);
    assert_eq!(g.obj(frog).counters, 3);
    let bears = cast(&mut g, 0, "Grizzly Bears", &[], &[Action::Yes]);
    assert_eq!(g.obj(bears).counters, 1, "graft moved a counter");
    assert_eq!(g.obj(frog).counters, 2);
    let plain = ready(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Activate(frog, 0));
    let choices = g.legal_actions();
    assert!(choices.contains(&Action::Target(obj(bears))));
    assert!(
        !choices.contains(&Action::Target(obj(plain))),
        "needs a +1/+1 counter"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(bears).has(Keywords::SHROUD));
}

// ---- Predator Ooze ----

#[test]
fn predator_ooze_grows_when_it_attacks_and_when_its_victims_die() {
    let mut g = table();
    let ooze = with_counters(&mut g, 0, "Predator Ooze", 2);
    let bears = ready(&mut g, 1, "Grizzly Bears");
    combat(&mut g, &[ooze], &[(bears, ooze)], &[]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, ooze), Zone::Battlefield, "indestructible");
    assert_eq!(g.obj(ooze).counters, 4, "one for attacking, one for the bears");
}

#[test]
fn predator_ooze_ignores_creatures_it_didnt_damage() {
    let mut g = table();
    let ooze = with_counters(&mut g, 0, "Predator Ooze", 1);
    let bears = ready(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Lightning Bolt", &[obj(bears)], &[]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.obj(ooze).counters, 1);
}

// ---- Primal Vigor ----

#[test]
fn primal_vigor_doubles_everyones_tokens_and_counters() {
    let mut g = table();
    ready(&mut g, 1, "Primal Vigor"); // the opponent's: it still applies to you
    let ghave = cast(&mut g, 0, "Ghave, Guru of Spores", &[], &[]);
    assert_eq!(g.obj(ghave).counters, 10, "twice five");
    activate(&mut g, Action::ActivateWith(ghave, 0, ghave), &[]);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2, "twice one token");
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ghave, 1, elves));
    act(&mut g, Action::Target(obj(theirs)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(theirs).counters, 2, "any creature");
}

// ---- Reyhan, Last of the Abzan ----

#[test]
fn reyhan_moves_a_dead_creatures_counters() {
    let mut g = table();
    let reyhan = cast(&mut g, 0, "Reyhan, Last of the Abzan", &[], &[]);
    assert_eq!(g.obj(reyhan).counters, 3);
    let bears = with_counters(&mut g, 0, "Grizzly Bears", 2);
    let elves = ready(&mut g, 0, "Llanowar Elves");
    cast(
        &mut g,
        0,
        "Doom Blade",
        &[obj(bears)],
        &[Action::Target(obj(elves)), Action::Yes],
    );
    assert_eq!(g.obj(elves).counters, 2, "that many");
    // Reyhan itself dying with its counters.
    cast(
        &mut g,
        0,
        "Lightning Bolt",
        &[obj(reyhan)],
        &[Action::Target(obj(elves)), Action::Yes],
    );
    assert_eq!(g.obj(elves).counters, 5);
}

#[test]
fn reyhan_ignores_a_creature_without_counters() {
    let mut g = table();
    with_counters(&mut g, 0, "Reyhan, Last of the Abzan", 3);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Doom Blade", &[obj(bears)], &[]);
    assert!(g.items.is_empty());
}

#[test]
fn reyhan_sees_a_commander_put_into_the_command_zone() {
    let mut g = table();
    g.commander_choice = false;
    with_counters(&mut g, 0, "Reyhan, Last of the Abzan", 3);
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let cmdr = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(cmdr));
    resolve_all(&mut g, &[]);
    assert_eq!(zone(&g, cmdr), Zone::Battlefield);
    g.objects[cmdr.0 as usize].counters = 2;
    let blade = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(cmdr)));
    resolve_all(&mut g, &[Action::Target(obj(elves)), Action::Yes]);
    assert_eq!(zone(&g, cmdr), Zone::Command);
    assert_eq!(g.obj(elves).counters, 2);
}

// ---- Sekki, Seasons' Guide ----

#[test]
fn sekki_turns_damage_into_spirits() {
    let mut g = table();
    let sekki = cast(&mut g, 0, "Sekki, Seasons' Guide", &[], &[]);
    assert_eq!(g.obj(sekki).counters, 8);
    cast(&mut g, 0, "Lightning Bolt", &[obj(sekki)], &[]);
    assert_eq!(g.obj(sekki).damage, 0);
    assert_eq!(g.obj(sekki).counters, 5);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 3);
    assert_eq!(g.colors_of(spirits[0]), [false; 5], "colorless");
    assert_eq!((g.power(spirits[0]), g.toughness(spirits[0])), (1, 1));
}

#[test]
fn sekki_returns_from_the_graveyard_for_eight_spirits() {
    let mut g = table();
    let sekki = graveyard(&mut g, 0, "Sekki, Seasons' Guide");
    let mut spirits = Vec::new();
    for _ in 0..7 {
        spirits.push(ready(&mut g, 0, "Silent Observer"));
    }
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(s, 0, _) if *s == sekki)),
        "seven Spirits aren't enough"
    );
    spirits.push(ready(&mut g, 0, "Silent Observer"));
    activate(&mut g, Action::ActivateWith(sekki, 0, spirits[0]), &[]);
    assert_eq!(zone(&g, sekki), Zone::Battlefield);
    assert_eq!(g.obj(sekki).counters, 8);
    assert!(spirits.iter().all(|&s| zone(&g, s) == Zone::Graveyard));
}

// ---- Vorel of the Hull Clade ----

#[test]
fn vorel_doubles_each_kind_of_counter() {
    let mut g = table();
    let vorel = ready(&mut g, 0, "Vorel of the Hull Clade");
    let bears = with_counters(&mut g, 1, "Grizzly Bears", 2);
    act(&mut g, Action::Activate(vorel, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).counters, 4);
}

#[test]
fn vorel_doubles_charge_counters_on_an_artifact() {
    let mut g = table();
    let vorel = ready(&mut g, 0, "Vorel of the Hull Clade");
    let relic = ready(&mut g, 0, "Coalition Relic");
    g.objects[relic.0 as usize].kind_counters = 3;
    act(&mut g, Action::Activate(vorel, 0));
    act(&mut g, Action::Target(obj(relic)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(relic).kind_counters, 6);
}

// ---- Yisan, the Wanderer Bard ----

#[test]
fn yisan_finds_a_creature_with_mana_value_equal_to_its_verse_counters() {
    let mut g = table();
    let yisan = ready(&mut g, 0, "Yisan, the Wanderer Bard");
    let elves = library(&mut g, 0, "Llanowar Elves");
    let bears = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(yisan, 0));
    assert_eq!(g.obj(yisan).kind_counters, 1, "the verse counter is a cost");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let picks: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Pick(_)))
        .collect();
    assert!(picks.contains(&Action::Pick(elves)));
    assert!(!picks.contains(&Action::Pick(bears)), "mana value 2, not 1");
    resolve_all(&mut g, &[Action::Pick(elves)]);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Library);
}
