//! Mac lane X, meld (CR 701.42, 712.4, 712.8g): Gisela, the Broken Blade + Bruna, the Fading Light
//! into Brisela, Voice of Nightmares; Titania, Voice of Gaea + Argoth, Sanctum of Nature into
//! Titania, Gaea Incarnate. The engine pieces are in game/lp_x.rs: the meld trigger and its "both
//! own and control" check, the melded permanent as one object, both cards leaving together (dies,
//! bounce, exile, the bottom of the library, Containment Priest), commanders, and the two melded
//! permanents' own text.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

const BRISELA: &str = "Brisela, Voice of Nightmares";
const INCARNATE: &str = "Titania, Gaea Incarnate";

/// A Commander game on the CMD pool (99 Plains each) with these commanders, at player 0's first
/// main phase on turn 3, five of each basic for both players.
fn table_with(commanders: [&str; 2]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid(commanders[0]), cid(commanders[1])],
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

fn table() -> Game {
    table_with(["Bello, Bard of the Brambles", "Ms. Bumbleflower"])
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// The permanent named `name` on the battlefield, if any.
fn named(g: &Game, name: &str) -> Option<ObjId> {
    g.battlefield.iter().copied().find(|&x| g.name_of(x) == name)
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut n = 0;
    while !done(g) {
        n += 1;
        assert!(n < 2000, "never got there: {:?} {:?}", g.step, g.pending);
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

/// Passes until the stack is empty and `p` has priority.
fn settle(g: &mut Game, p: usize) {
    advance(g, |g| g.items.is_empty() && g.pending == Pending::Priority(p));
}

/// Casts `card` with `targets`, then lets the stack resolve back to `p`.
fn cast(g: &mut Game, p: usize, card: ObjId, targets: &[Target]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, p);
}

/// Gisela and Bruna on player 0's battlefield, melded at the end of turn 3, then on to player 0's
/// next main phase (turn 5). Returns Brisela (the melded permanent), Gisela and Bruna.
fn brisela(g: &mut Game) -> (ObjId, ObjId, ObjId) {
    let gisela = put(g, 0, "Gisela, the Broken Blade");
    let bruna = put(g, 0, "Bruna, the Fading Light");
    advance(g, |g| named(g, BRISELA).is_some());
    let b = named(g, BRISELA).unwrap();
    advance(g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    (b, gisela, bruna)
}

/// Every object is listed once, in the zone it says it's in (`Game::check_invariants`' zone check,
/// with the command zone, which it doesn't list).
fn consistent(g: &Game) {
    let mut seen = vec![0u8; g.objects.len()];
    let mut mark = |ids: &[ObjId], zone: Zone| {
        for &id in ids {
            assert_eq!(g.obj(id).zone, zone, "{id:?}");
            seen[id.0 as usize] += 1;
        }
    };
    for pl in &g.players {
        mark(&pl.library, Zone::Library);
        mark(&pl.hand, Zone::Hand);
        mark(&pl.graveyard, Zone::Graveyard);
    }
    mark(&g.battlefield, Zone::Battlefield);
    mark(&g.stack, Zone::Stack);
    mark(&g.exile, Zone::Exile);
    mark(&g.gone, Zone::Gone);
    mark(&g.command, Zone::Command);
    assert!(seen.iter().all(|&n| n == 1), "{seen:?}");
}

/// Puts `p`'s hand back into the library, so no cleanup discard puts land cards in the graveyard.
fn empty_hand(g: &mut Game, p: usize) {
    for id in std::mem::take(&mut g.players[p].hand) {
        g.objects[id.0 as usize].zone = Zone::Library;
        g.players[p].library.push(id);
    }
}

fn in_graveyard(g: &Game, p: usize, x: ObjId) -> bool {
    g.players[p].graveyard.contains(&x)
}

fn casts(g: &Game, card: ObjId) -> bool {
    g.legal_actions().iter().any(|a| match *a {
        Action::Cast(c) | Action::CastX(c, _) => c == card,
        _ => false,
    })
}

#[test]
fn every_lane_lp_x_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_X_SCRIPTED {
        supported(name);
    }
    // Their meld partners are scripted already (lanes B and D1): unchanged here.
    supported("Bruna, the Fading Light");
    supported("Argoth, Sanctum of Nature");
}

// ---- Gisela, the Broken Blade + Bruna, the Fading Light -> Brisela, Voice of Nightmares ----

#[test]
fn gisela_and_bruna_meld_into_brisela_at_your_end_step() {
    let mut g = table();
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    let before = g.battlefield.len();
    advance(&mut g, |g| g.step == Step::End);
    assert_eq!(g.items.len(), 1, "the meld trigger");
    advance(&mut g, |g| named(g, BRISELA).is_some());
    let b = named(&g, BRISELA).unwrap();
    // One permanent made of both cards: one fewer object on the battlefield, nothing in exile.
    assert_eq!(g.battlefield.len(), before - 1);
    assert!(b == gisela || b == bruna);
    assert!(g.exile.is_empty());
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(b).controller, 0);
    assert_eq!((g.power(b), g.toughness(b)), (9, 10));
    let k = g.keywords(b);
    for kw in [
        Keywords::FLYING,
        Keywords::FIRST_STRIKE,
        Keywords::VIGILANCE,
        Keywords::LIFELINK,
    ] {
        assert!(k.has(kw), "{kw:?}");
    }
    assert!(g.types_of(b).legendary && g.types_of(b).creature);
    assert_eq!(
        g.def_of(b).cost.mana_value(),
        11,
        "Gisela 4 + Bruna 7 (CR 712.8g)"
    );
    consistent(&g);
}

#[test]
fn gisela_alone_doesnt_meld() {
    let mut g = table();
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    advance(&mut g, |g| g.step == Step::End);
    assert!(g.items.is_empty(), "no trigger without Bruna (intervening if)");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(gisela).zone, Zone::Battlefield);
    assert!(named(&g, BRISELA).is_none());
}

#[test]
fn meld_needs_both_cards_owned_and_controlled() {
    // Bruna owned by the opponent, controlled by player 0 (CR 701.42b): no meld.
    let mut g = table();
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 1, "Bruna, the Fading Light");
    g.objects[bruna.0 as usize].controller = 0;
    advance(&mut g, |g| g.step == Step::End);
    assert!(g.items.is_empty(), "no trigger");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(gisela).zone, Zone::Battlefield);
    assert_eq!(g.obj(bruna).zone, Zone::Battlefield);
    assert!(named(&g, BRISELA).is_none());
}

#[test]
fn meld_checks_again_as_it_resolves() {
    // Bruna leaves with the trigger on the stack: nothing is exiled, nothing melds.
    let mut g = table();
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    assert_eq!(g.pending, Pending::Priority(0));
    cast(&mut g, 0, downfall, &[obj(bruna)]);
    assert!(in_graveyard(&g, 0, bruna));
    assert_eq!(g.obj(gisela).zone, Zone::Battlefield, "Gisela isn't exiled");
    assert!(named(&g, BRISELA).is_none());
}

#[test]
fn brisela_dying_puts_both_cards_into_the_graveyard() {
    let mut g = table();
    let (b, gisela, bruna) = brisela(&mut g);
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    cast(&mut g, 0, downfall, &[obj(b)]);
    assert!(named(&g, BRISELA).is_none());
    assert!(in_graveyard(&g, 0, gisela) && in_graveyard(&g, 0, bruna));
    assert_eq!(
        g.name_of(gisela),
        "Gisela, the Broken Blade",
        "its own card again"
    );
    assert_eq!(g.name_of(bruna), "Bruna, the Fading Light");
    assert!(g.gone.is_empty());
    consistent(&g);
}

#[test]
fn brisela_bounced_returns_both_cards_to_hand() {
    let mut g = table();
    let (b, gisela, bruna) = brisela(&mut g);
    let rebuff = hand(&mut g, 0, "Ureni's Rebuff");
    cast(&mut g, 0, rebuff, &[obj(b)]);
    assert!(g.players[0].hand.contains(&gisela) && g.players[0].hand.contains(&bruna));
    assert!(named(&g, BRISELA).is_none());
    // Each is its own card again, cast for its own cost (Brisela's back half never is).
    assert!(casts(&g, gisela));
    consistent(&g);
}

#[test]
fn brisela_exiled_exiles_both_cards() {
    let mut g = table();
    let (b, gisela, bruna) = brisela(&mut g);
    let life = g.players[0].life;
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    cast(&mut g, 0, swords, &[obj(b)]);
    assert!(g.exile.contains(&gisela) && g.exile.contains(&bruna));
    assert_eq!(g.players[0].life, life + 9, "its power as it last existed");
    consistent(&g);
}

#[test]
fn brisela_stops_opponents_spells_with_mana_value_3_or_less() {
    let mut g = table();
    let _ = brisela(&mut g);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let downfall = hand(&mut g, 1, "Hero's Downfall");
    let dragon = hand(&mut g, 1, "Shivan Dragon");
    let krasis = hand(&mut g, 1, "Hydroid Krasis");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    assert!(casts(&g, mine), "its controller isn't stopped");
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    assert!(named(&g, BRISELA).is_some());
    assert!(!casts(&g, bolt), "mana value 1");
    assert!(!casts(&g, downfall), "mana value 3");
    assert!(casts(&g, dragon), "mana value 6");
    // An X spell's mana value counts X (CR 202.3e): {X}{G}{U} with X = 1 is 3, with X = 2 is 4.
    let xs: Vec<u8> = g
        .legal_actions()
        .iter()
        .filter_map(|a| match *a {
            Action::CastX(c, x) if c == krasis => Some(x),
            _ => None,
        })
        .collect();
    assert!(
        !xs.is_empty() && !xs.contains(&0) && !xs.contains(&1) && xs.contains(&2),
        "{xs:?}"
    );
}

#[test]
fn a_meld_result_card_cant_be_cast() {
    let mut g = table();
    let card = hand(&mut g, 0, BRISELA);
    assert!(!casts(&g, card));
}

#[test]
fn containment_priest_exiles_the_melded_permanent_as_both_cards() {
    let mut g = table();
    put(&mut g, 1, "Containment Priest");
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    advance(&mut g, |g| g.turn == 4);
    assert!(named(&g, BRISELA).is_none());
    assert!(g.exile.contains(&gisela) && g.exile.contains(&bruna));
    assert_eq!(g.name_of(gisela), "Gisela, the Broken Blade");
    assert!(g.gone.is_empty());
    consistent(&g);
}

#[test]
fn a_commander_half_goes_to_the_command_zone_and_nothing_melds() {
    // Gisela is player 0's commander; exiled, she goes to the command zone instead, so Bruna stays
    // exiled alone (CR 701.42c, 903.9).
    let mut g = table_with(["Gisela, the Broken Blade", "Ms. Bumbleflower"]);
    let gisela = g.commanders[0].unwrap();
    act(&mut g, Action::Cast(gisela));
    settle(&mut g, 0);
    assert_eq!(g.obj(gisela).zone, Zone::Battlefield);
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(gisela).zone, Zone::Command);
    assert_eq!(g.obj(bruna).zone, Zone::Exile);
    assert!(named(&g, BRISELA).is_none());
}

#[test]
fn a_melded_commander_leaves_as_two_cards_its_commander_to_the_command_zone() {
    // With the owner's commander choice (CR 903.9a) the commander is exiled and melds; Brisela is
    // then a commander. When it dies, Gisela may go to the command zone and Bruna goes to the
    // graveyard.
    let mut g = table_with(["Gisela, the Broken Blade", "Ms. Bumbleflower"]);
    let gisela = g.commanders[0].unwrap();
    act(&mut g, Action::Cast(gisela));
    settle(&mut g, 0);
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    g.commander_choice = true;
    advance(&mut g, |g| named(g, BRISELA).is_some());
    let b = named(&g, BRISELA).unwrap();
    assert_eq!(b, gisela, "the commander card is the melded permanent");
    assert!(g.is_commander(b));
    g.commander_choice = false;
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    cast(&mut g, 0, downfall, &[obj(b)]);
    assert_eq!(g.obj(gisela).zone, Zone::Command);
    assert!(in_graveyard(&g, 0, bruna));
    consistent(&g);
}

#[test]
fn brisela_on_the_bottom_of_the_library_takes_both_cards() {
    // Condemn on an attacking Brisela: both cards go to the bottom.
    let mut g = table();
    let (b, gisela, bruna) = brisela(&mut g);
    // Brisela's lock stops the opponent's Condemn (mana value 1), so its owner's own is used: any
    // attacking creature is a legal target.
    let mine = hand(&mut g, 0, "Condemn");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.step == Step::DeclareAttackers
    });
    cast(&mut g, 0, mine, &[obj(b)]);
    let lib = &g.players[0].library;
    assert!(
        lib[..2].contains(&gisela) && lib[..2].contains(&bruna),
        "both on the bottom"
    );
    consistent(&g);
}

// ---- Titania, Voice of Gaea + Argoth, Sanctum of Nature -> Titania, Gaea Incarnate ----

#[test]
fn titania_gains_2_life_when_land_cards_go_to_your_graveyard() {
    let mut g = table();
    put(&mut g, 0, "Titania, Voice of Gaea");
    let forest = g
        .battlefield
        .iter()
        .copied()
        .find(|&x| g.name_of(x) == "Forest" && g.obj(x).controller == 0)
        .unwrap();
    let life = g.players[0].life;
    let within = hand(&mut g, 0, "Beast Within");
    cast(&mut g, 0, within, &[obj(forest)]);
    assert!(in_graveyard(&g, 0, forest));
    assert_eq!(g.players[0].life, life + 2);
}

/// Titania and Argoth on player 0's battlefield with `lands` land cards in the graveyard, then on
/// to player 0's next upkeep's end (turn 5, main phase).
fn titania_table(lands: usize) -> (Game, ObjId, ObjId) {
    let mut g = table();
    let titania = put(&mut g, 0, "Titania, Voice of Gaea");
    let argoth = put(&mut g, 0, "Argoth, Sanctum of Nature");
    empty_hand(&mut g, 0);
    for _ in 0..lands {
        g.add_card(0, cid("Forest"), Zone::Graveyard);
    }
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    (g, titania, argoth)
}

fn lands(g: &Game, p: usize) -> i32 {
    g.permanents(p).filter(|&x| g.types_of(x).land).count() as i32
}

#[test]
fn titania_and_argoth_meld_at_upkeep_with_four_lands_in_the_graveyard() {
    let (g, titania, argoth) = titania_table(4);
    let t = named(&g, INCARNATE).expect("melded");
    assert!(t == titania || t == argoth);
    assert!(named(&g, "Argoth, Sanctum of Nature").is_none());
    // "When Titania enters, return all land cards from your graveyard to the battlefield tapped."
    assert!(!g.players[0].graveyard.iter().any(|&c| g.def_of(c).types.land));
    let n = lands(&g, 0);
    assert_eq!(
        n,
        25 + 4,
        "the 25 basics and the 4 returned (Argoth is part of Titania)"
    );
    assert_eq!((g.power(t), g.toughness(t)), (n, n));
    let k = g.keywords(t);
    for kw in [
        Keywords::REACH,
        Keywords::VIGILANCE,
        Keywords::TRAMPLE,
        Keywords::HASTE,
    ] {
        assert!(k.has(kw), "{kw:?}");
    }
    assert!(!g.types_of(t).land, "a creature, not a land");
    assert_eq!(
        g.def_of(t).cost.mana_value(),
        3,
        "Titania 3 + Argoth 0 (CR 712.8g)"
    );
    consistent(&g);
}

#[test]
fn titania_doesnt_meld_with_three_lands_in_the_graveyard() {
    let (g, titania, argoth) = titania_table(3);
    assert!(named(&g, INCARNATE).is_none());
    assert_eq!(g.obj(titania).zone, Zone::Battlefield);
    assert_eq!(g.obj(argoth).zone, Zone::Battlefield);
}

#[test]
fn titania_gaea_incarnate_animates_a_land_with_four_counters_and_haste() {
    let (mut g, _, _) = titania_table(4);
    let t = named(&g, INCARNATE).unwrap();
    let forest = g
        .permanents(0)
        .find(|&x| g.name_of(x) == "Forest" && !g.obj(x).tapped)
        .unwrap();
    act(&mut g, Action::Activate(t, 0));
    act(&mut g, Action::Target(obj(forest)));
    settle(&mut g, 0);
    let ty = g.types_of(forest);
    assert!(ty.creature && ty.land, "a creature that's still a land");
    assert_eq!(g.obj(forest).counters, 4);
    assert_eq!((g.power(forest), g.toughness(forest)), (4, 4));
    assert!(g.keywords(forest).has(Keywords::HASTE));
    assert!(g.has_subtype(forest, "Elemental"));
}

#[test]
fn titania_gaea_incarnate_dying_puts_titania_and_argoth_into_the_graveyard() {
    let (mut g, titania, argoth) = titania_table(4);
    let t = named(&g, INCARNATE).unwrap();
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    cast(&mut g, 0, downfall, &[obj(t)]);
    assert!(in_graveyard(&g, 0, titania) && in_graveyard(&g, 0, argoth));
    assert_eq!(g.name_of(argoth), "Argoth, Sanctum of Nature");
    assert!(g.def_of(argoth).types.land);
    assert!(g.gone.is_empty());
    consistent(&g);
}

#[test]
fn titania_gaea_incarnates_enters_trigger_resolves_after_it_leaves() {
    // Its "return all land cards" trigger on the stack still resolves as the melded permanent's
    // once the permanent is gone (not as Titania, Voice of Gaea's first ability, the life gain):
    // the four Forests and Argoth, put there as Titania left, all come back.
    let mut g = table();
    let titania = put(&mut g, 0, "Titania, Voice of Gaea");
    let argoth = put(&mut g, 0, "Argoth, Sanctum of Nature");
    empty_hand(&mut g, 0);
    let life = g.players[0].life;
    for _ in 0..4 {
        g.add_card(0, cid("Forest"), Zone::Graveyard);
    }
    advance(&mut g, |g| {
        named(g, INCARNATE).is_some() && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    let t = named(&g, INCARNATE).unwrap();
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    let p = match g.pending {
        Pending::Priority(p) => p,
        _ => unreachable!(),
    };
    if p != 0 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Cast(downfall));
    act(&mut g, Action::Target(obj(t)));
    settle(&mut g, 0);
    assert!(in_graveyard(&g, 0, titania));
    assert!(!g.players[0].graveyard.iter().any(|&c| g.def_of(c).types.land));
    assert_eq!(g.obj(argoth).zone, Zone::Battlefield);
    assert_eq!(
        g.players[0].life, life,
        "no life gained: Titania, Voice of Gaea wasn't on the battlefield"
    );
}
