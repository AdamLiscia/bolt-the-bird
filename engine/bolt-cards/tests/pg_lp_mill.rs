//! Mac lane MILL: every mill goes through `Game::mill` (bolt-core/src/game/lp_mill.rs), so Bruvac
//! the Grandiloquent's replacement reaches mills from every module. Bruvac doubles an opponent's mill
//! (Watcher of the Wayside's plain mill, Traumatize, Breach the Multiverse, Geth, Sphinx's Tutelage,
//! Colossal Grave-Reaver), not its controller's own; two Bruvacs quadruple; a mill past the library
//! takes the library; and the "one or more cards milled" triggers fire once per mill.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ObjId, Pending, Step, Target, Zone};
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
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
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

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Untaps the caster's lands, casts `card` with `targets`, then passes until the stack is empty,
/// answering every trigger's target with `then` (no other decision may come up).
fn cast(g: &mut Game, card: ObjId, targets: &[Target], then: Target) {
    let p = g.obj(card).controller;
    untap_lands(g, p);
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        if let Pending::ChooseTarget(_) = g.pending {
            act(g, Action::Target(then));
        } else {
            act(g, Action::PassPriority);
        }
    }
    assert!(!matches!(g.pending, Pending::Decide(_)), "{:?}", g.decision);
}

/// Player `caster` casts Watcher of the Wayside: "target player mills two cards" at `q`.
fn watcher(g: &mut Game, caster: usize, q: usize) {
    let w = hand(g, caster, "Watcher of the Wayside");
    cast(g, w, &[], Target::Player(q));
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .count()
}

#[test]
fn every_lane_lp_mill_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_MILL_SCRIPTED {
        supported(name);
    }
}

// ---- The mill path without Bruvac: unchanged ----

#[test]
fn a_mill_without_bruvac_mills_the_number_it_says() {
    let mut g = table();
    let before = lib(&g, 1);
    watcher(&mut g, 0, 1);
    assert_eq!(lib(&g, 1), before - 2);
}

// ---- Bruvac the Grandiloquent ----

#[test]
fn bruvac_doubles_an_opponents_plain_mill() {
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let before = lib(&g, 1);
    let yard = g.players[1].graveyard.len();
    watcher(&mut g, 0, 1);
    assert_eq!(lib(&g, 1), before - 4, "mills two: four instead");
    assert_eq!(g.players[1].graveyard.len(), yard + 4);
}

#[test]
fn bruvac_doesnt_double_its_controllers_own_mill() {
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let before = lib(&g, 0);
    watcher(&mut g, 0, 0);
    assert_eq!(lib(&g, 0), before - 2, "you aren't your own opponent");
}

#[test]
fn bruvac_doubles_an_opponents_mill_of_themselves() {
    // Player 1 controls Bruvac; player 0 has themselves mill: they're Bruvac's controller's opponent.
    let mut g = table();
    put(&mut g, 1, "Bruvac the Grandiloquent");
    let before = lib(&g, 0);
    watcher(&mut g, 0, 0);
    assert_eq!(lib(&g, 0), before - 4);
}

#[test]
fn two_bruvacs_quadruple_the_mill() {
    let mut g = table();
    // Sakashima turns the legend rule off for its controller, so both Bruvacs stay.
    put(&mut g, 0, "Sakashima of a Thousand Faces");
    let a = put(&mut g, 0, "Bruvac the Grandiloquent");
    let b = put(&mut g, 0, "Bruvac the Grandiloquent");
    let before = lib(&g, 1);
    watcher(&mut g, 0, 1);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(
        lib(&g, 1),
        before - 8,
        "two doubled twice (CR 616.1: each applies once)"
    );
}

#[test]
fn a_doubled_mill_past_the_library_mills_the_whole_library() {
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    g.players[1].library.clear();
    for _ in 0..3 {
        library(&mut g, 1, "Plains");
    }
    let yard = g.players[1].graveyard.len();
    watcher(&mut g, 0, 1);
    assert_eq!(lib(&g, 1), 0, "four asked, three there (CR 701.13b)");
    assert_eq!(g.players[1].graveyard.len(), yard + 3);
}

#[test]
fn bruvac_doubles_traumatize() {
    // Lane N's half-library mill (game/lp_n.rs).
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    if lib(&g, 1) % 2 == 1 {
        library(&mut g, 1, "Plains");
    }
    let t = hand(&mut g, 0, "Traumatize");
    cast(&mut g, t, &[Target::Player(1)], Target::Player(1));
    assert_eq!(lib(&g, 1), 0, "half the library, twice: all of it");
}

#[test]
fn bruvac_doubles_only_the_opponents_half_of_breach_the_multiverse() {
    // Lane P's mill (game/lp_p.rs): each player mills ten. All Plains: nothing to choose.
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let (l0, l1) = (lib(&g, 0), lib(&g, 1));
    let breach = hand(&mut g, 0, "Breach the Multiverse");
    cast(&mut g, breach, &[], Target::Player(1));
    assert_eq!(lib(&g, 0), l0 - 10, "your own ten");
    assert_eq!(lib(&g, 1), l1 - 20, "the opponent's twenty");
}

#[test]
fn bruvac_doubles_geths_mill() {
    // Lane R's mill (game/lp_r.rs): "Then that player mills X cards."
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let geth = put(&mut g, 0, "Geth, Lord of the Vault");
    let bears = grave(&mut g, 1, "Grizzly Bears");
    let before = lib(&g, 1);
    untap_lands(&mut g, 0);
    act(
        &mut g,
        Action::ActivateX {
            id: geth,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(lib(&g, 1), before - 4, "X = 2, doubled");
}

/// Player 0 activates Sphinx's Tutelage's "{5}{U}: Draw a card, then discard a card.": the draw
/// triggers its mill at player 1; the discard takes the first card offered.
fn tutelage_loot(g: &mut Game, t: ObjId) {
    untap_lands(g, 0);
    act(g, Action::Activate(t, 0));
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
            Pending::Decide(_) => g.legal_actions()[0],
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn bruvac_doubles_sphinxs_tutelage() {
    // The engine's own "mill two, repeat" (game.rs `Effect::TutelageMill`): four milled for the
    // draw, all Plains, so no repeat.
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let t = put(&mut g, 0, "Sphinx's Tutelage");
    let before = lib(&g, 1);
    tutelage_loot(&mut g, t);
    assert_eq!(lib(&g, 1), before - 4, "two, doubled");
}

#[test]
fn sphinxs_tutelage_repeats_when_two_of_the_four_doubled_cards_share_a_color() {
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let t = put(&mut g, 0, "Sphinx's Tutelage");
    // Top four of player 1's library: Plains, Shivan Dragon, Plains, Lightning Bolt (both red,
    // apart: only the doubled mill sees them together), then all Plains.
    library(&mut g, 1, "Lightning Bolt");
    library(&mut g, 1, "Plains");
    library(&mut g, 1, "Shivan Dragon");
    library(&mut g, 1, "Plains");
    let before = lib(&g, 1);
    tutelage_loot(&mut g, t);
    assert_eq!(
        lib(&g, 1),
        before - 8,
        "the red pair repeats it once: four Plains, stop"
    );
}

// ---- Mill triggers still fire once per mill ----

#[test]
fn zellix_makes_one_horror_for_one_doubled_mill() {
    // Lane N's mill counter (`lpn_milled`): a creature card only the doubling reaches, and two
    // creature cards in the one mill, still one event.
    let mut g = table();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    put(&mut g, 0, "Zellix, Sanity Flayer");
    library(&mut g, 1, "Shivan Dragon");
    library(&mut g, 1, "Grizzly Bears");
    library(&mut g, 1, "Plains");
    library(&mut g, 1, "Plains");
    watcher(&mut g, 0, 1);
    assert_eq!(tokens(&g, 0, "Horror"), 1);
}

#[test]
fn colossal_grave_reaver_puts_one_creature_from_a_doubled_mill() {
    // `creatures_milled_pending` (game.rs): "whenever one or more creature cards are put into your
    // graveyard from your library" fires once for the doubled mill.
    let mut g = table();
    put(&mut g, 1, "Bruvac the Grandiloquent");
    // Top: three Plains (the mill of three), then Grizzly Bears and Shivan Dragon (the doubling's).
    library(&mut g, 0, "Shivan Dragon");
    let bears = library(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        library(&mut g, 0, "Plains");
    }
    let before = lib(&g, 0);
    let r = hand(&mut g, 0, "Colossal Grave-Reaver");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(r));
    while !matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(lib(&g, 0), before - 6, "three, doubled");
    act(&mut g, Action::Pick(bears));
    resolve_all(&mut g, &[]); // a second trigger would ask again and find no answer
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}
