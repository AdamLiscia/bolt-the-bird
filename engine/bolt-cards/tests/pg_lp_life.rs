//! Mac lane LIFE: "whenever you pay life" (Font of Agonies, K'rrik, Son of Yawgmoth, NL 99) and the
//! life-payment event in game/lp_life.rs (`Game::pay_life`, `When::YouPayLife`, CR 119.4).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Target, Zone};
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

/// A Commander game on the CMD pool (99 Plains each) at player 0's first main phase on turn 3:
/// player 0 has `lands` (every basic five times if `None`), player 1 every basic five times.
fn game(lands: Option<&[&str]>) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    let basics: Vec<&str> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .flat_map(|&l| std::iter::repeat_n(l, 5))
        .collect();
    for &l in lands.unwrap_or(&basics) {
        put(&mut g, 0, l);
    }
    for &l in &basics {
        put(&mut g, 1, l);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn table() -> Game {
    game(None)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Font of Agonies's triggered abilities waiting on the stack.
fn font_triggers(g: &Game, font: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == font).count()
}

#[test]
fn every_lane_lp_life_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_LIFE_SCRIPTED {
        supported(name);
    }
}

// ---- Paying life: each kind of cost ----

#[test]
fn font_counts_phyrexian_mana_paid_with_life_once_for_the_whole_payment() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let dm = hand(&mut g, 0, "Dismember"); // {1}{B/P}{B/P}
    act(&mut g, Action::CastAlternative(dm)); // both pips with life
    act(&mut g, Action::Target(obj(theirs)));
    assert_eq!(g.players[0].life, 36);
    assert_eq!(font_triggers(&g, font), 1, "one payment, one trigger");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(font).kind_counters, 4, "that many: 4");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn font_counts_phyrexian_mana_paid_with_mana_as_nothing() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let dm = hand(&mut g, 0, "Dismember");
    play(&mut g, dm, false, &[obj(theirs)], &[]);
    assert_eq!(g.players[0].life, 40, "paid with {{B}}{{B}}");
    assert_eq!(g.obj(font).kind_counters, 0);
}

#[test]
fn font_counts_a_pay_n_life_activated_cost() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let necro = put(&mut g, 0, "Necropotence");
    act(&mut g, Action::Activate(necro, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 39);
    assert_eq!(g.obj(font).kind_counters, 1);
}

#[test]
fn font_counts_krrik_paying_black_mana_with_life_but_not_life_lost_on_resolution() {
    let mut g = game(Some(&["Swamp"]));
    let font = put(&mut g, 0, "Font of Agonies");
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    let nw = hand(&mut g, 0, "Night's Whisper"); // {1}{B}: draw two, lose 2 life
    play(&mut g, nw, false, &[], &[]);
    assert_eq!(g.obj(nw).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 40 - 2 - 2);
    assert_eq!(
        g.obj(font).kind_counters,
        2,
        "the {{B}} paid with 2 life, not the 2 lost"
    );
}

#[test]
fn font_counts_an_alternative_cost_paying_life() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let snuff = hand(&mut g, 0, "Snuff Out");
    act(&mut g, Action::CastAlternative(snuff));
    act(&mut g, Action::Target(obj(elf)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 36);
    assert_eq!(g.obj(font).kind_counters, 4);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
}

#[test]
fn font_counts_an_additional_pay_x_life_cost_and_paying_0_life_is_not_paying() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let td = hand(&mut g, 0, "Toxic Deluge");
    act(&mut g, Action::CastX(td, 3));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 37);
    assert_eq!(g.obj(font).kind_counters, 3);

    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let td = hand(&mut g, 0, "Toxic Deluge");
    act(&mut g, Action::CastX(td, 0));
    assert_eq!(font_triggers(&g, font), 0, "0 life paid (CR 118.3c)");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(font).kind_counters, 0);
}

#[test]
fn font_counts_a_shock_land_and_a_mana_ability_paying_life() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let shrine = hand(&mut g, 0, "Godless Shrine");
    act(&mut g, Action::PlayLand(shrine));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.players[0].life, 38);
    assert!(!g.obj(shrine).tapped);
    assert_eq!(g.obj(font).kind_counters, 2);

    // Mana Confluence: "{T}, Pay 1 life", one payment per mana ability.
    let mut g = game(Some(&["Mana Confluence", "Swamp"]));
    let font = put(&mut g, 0, "Font of Agonies");
    let nw = hand(&mut g, 0, "Night's Whisper");
    play(&mut g, nw, false, &[], &[]);
    assert_eq!(g.players[0].life, 40 - 1 - 2);
    assert_eq!(g.obj(font).kind_counters, 1);
}

// ---- Losing life isn't paying it ----

#[test]
fn font_ignores_life_lost_or_damage_and_an_opponents_payment() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let nw = hand(&mut g, 0, "Night's Whisper");
    play(&mut g, nw, false, &[], &[]);
    let sib = hand(&mut g, 0, "Sign in Blood");
    play(&mut g, sib, false, &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].life, 36);
    assert_eq!(g.obj(font).kind_counters, 0, "lost, not paid");

    // "Whenever you pay life": the opponent's Snuff Out pays theirs, not yours.
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let snuff = hand(&mut g, 1, "Snuff Out");
    act(&mut g, Action::PassPriority);
    assert!(matches!(g.pending, Pending::Priority(1)));
    act(&mut g, Action::CastAlternative(snuff));
    act(&mut g, Action::Target(obj(elf)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, 36);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.obj(font).kind_counters, 0);
}

// ---- Font of Agonies's destroy ability ----

#[test]
fn font_removes_four_blood_counters_to_destroy_target_creature() {
    let mut g = table();
    let font = put(&mut g, 0, "Font of Agonies");
    let elf = put(&mut g, 1, "Llanowar Elves");
    g.objects[font.0 as usize].kind_counters = 3;
    assert!(!legal(&g, Action::Activate(font, 0)), "three counters");
    // Earn two more by paying life (Necropotence twice).
    let necro = put(&mut g, 0, "Necropotence");
    for _ in 0..2 {
        act(&mut g, Action::Activate(necro, 0));
        resolve_all(&mut g, &[]);
    }
    assert_eq!(g.obj(font).kind_counters, 5);
    act(&mut g, Action::Activate(font, 0));
    act(&mut g, Action::Target(obj(elf)));
    assert_eq!(g.obj(font).kind_counters, 1, "removed as a cost");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
}
