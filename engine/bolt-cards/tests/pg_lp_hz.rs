//! Mac lane HZ: the last four cards of Adam's Hazel (NL 3546): Valley Rotcaller's drain, Thornvault
//! Forager's mana and forage (the player names the Food or the three graveyard cards), Nuka-Cola
//! Vending Machine and The Unbeatable Squirrel Girl. Engine pieces in game/lp_hz.rs.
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// A card at the bottom of `p`'s library (the draw step doesn't draw it).
fn library_card(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.rotate_right(1);
    c
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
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

/// `p`'s tokens named `name`.
fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .collect()
}

/// Player 0 declares these attackers at the player, then finishes; to the first priority after.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// The index of `id`'s activated ability whose effects match `pred`.
fn ability(g: &Game, id: ObjId, pred: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    g.def_of(id).activated.iter().position(pred).expect("the ability")
}

#[test]
fn every_lane_lp_hz_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_HZ_SCRIPTED {
        supported(name);
    }
}

// ---- Valley Rotcaller ----

#[test]
fn valley_rotcaller_has_menace_and_drains_per_other_squirrel_bat_lizard_rat() {
    let mut g = table();
    let rot = put(&mut g, 0, "Valley Rotcaller");
    assert!(g.keywords(rot).has(Keywords::MENACE), "menace");
    put(&mut g, 0, "Squirrel Sovereign"); // a Squirrel
    put(&mut g, 0, "Typhoid Rats"); // a Rat
    put(&mut g, 0, "Mirror Entity"); // changeling: every type, counted once
    put(&mut g, 0, "Grizzly Bears"); // a Bear: not counted
    put(&mut g, 1, "Burglar Rat"); // the opponent's Rat: not counted
    let (me, opp) = (g.players[0].life, g.players[1].life);
    attack_with(&mut g, &[rot]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, opp - 3, "each opponent loses X = 3");
    assert_eq!(g.players[0].life, me + 3, "you gain X = 3");
}

#[test]
fn valley_rotcaller_counts_as_the_trigger_resolves() {
    let mut g = table();
    let rot = put(&mut g, 0, "Valley Rotcaller");
    let (me, opp) = (g.players[0].life, g.players[1].life);
    attack_with(&mut g, &[rot]);
    assert!(!g.items.is_empty(), "the trigger waits on the stack");
    put(&mut g, 0, "Typhoid Rats"); // arrives before it resolves
    put(&mut g, 0, "Mirkwood Bats");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, opp - 2, "X = 2, counted on resolution");
    assert_eq!(g.players[0].life, me + 2);
}

// ---- Thornvault Forager ----

fn forager_mana_ability(g: &Game, f: ObjId) -> usize {
    ability(g, f, |a| a.forage)
}

#[test]
fn thornvault_forager_taps_for_green() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    assert!(g.def_of(f).mana.is_some_and(|m| m.colors[4]), "{{T}}: Add {{G}}");
}

#[test]
fn thornvault_forager_forage_offers_each_food_and_each_graveyard_card_to_the_player() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    let n = forager_mana_ability(&g, f);
    // Nothing to forage with: not offered.
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(x, k, _) | Action::Activate(x, k) if *x == f && *k == n)));
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Typhoid Rats");
    // Two graveyard cards: still not enough.
    assert!(!g
        .legal_actions()
        .iter()
        .any(|x| matches!(x, Action::ActivateWith(y, k, _) if *y == f && *k == n)));
    let c = graveyard(&mut g, 0, "Burglar Rat");
    let nuka = put(&mut g, 0, "Nuka-Cola Vending Machine");
    let make = ability(&g, nuka, |a| !a.forage);
    act(&mut g, Action::Activate(nuka, make));
    resolve_all(&mut g, &[]);
    let food = tokens(&g, 0, "Food")[0];
    let mut offered: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|x| match x {
            Action::ActivateWith(y, k, v) if y == f && k == n => Some(v),
            _ => None,
        })
        .collect();
    offered.sort();
    let mut want = vec![food, a, b, c];
    want.sort();
    assert_eq!(offered, want, "the Food, or any of the graveyard cards first");
    assert!(
        !g.legal_actions().contains(&Action::Activate(f, n)),
        "never the engine's pick"
    );
}

#[test]
fn thornvault_forager_forage_by_sacrificing_the_named_food_adds_two_mana_of_any_colors() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    let n = forager_mana_ability(&g, f);
    let gy: Vec<ObjId> = ["Grizzly Bears", "Typhoid Rats", "Burglar Rat"]
        .iter()
        .map(|c| graveyard(&mut g, 0, c))
        .collect();
    let nuka = put(&mut g, 0, "Nuka-Cola Vending Machine");
    let make = ability(&g, nuka, |a| !a.forage);
    act(&mut g, Action::Activate(nuka, make));
    resolve_all(&mut g, &[]);
    let food = tokens(&g, 0, "Food")[0];
    let pool = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(f, n, food));
    assert!(g.obj(f).tapped, "{{T}}");
    assert_ne!(g.obj(food).zone, Zone::Battlefield, "the Food is sacrificed");
    assert!(
        gy.iter().all(|&c| g.obj(c).zone == Zone::Graveyard),
        "the graveyard is untouched"
    );
    assert_eq!(
        g.players[0].pool.len(),
        pool + 2,
        "two mana, at once (a mana ability)"
    );
    for m in &g.players[0].pool[pool..] {
        assert_eq!(
            m.colors, [true; 5],
            "each of any color, the player's when it's spent"
        );
    }
    // Nuka-Cola: "Whenever you sacrifice a Food, create a tapped Treasure token."
    resolve_all(&mut g, &[]);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1);
    assert!(g.obj(t[0]).tapped, "tapped");
}

#[test]
fn thornvault_forager_forage_exiles_the_three_graveyard_cards_the_player_picks() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    let n = forager_mana_ability(&g, f);
    let gy: Vec<ObjId> = [
        "Grizzly Bears",
        "Typhoid Rats",
        "Burglar Rat",
        "Squirrel Sovereign",
    ]
    .iter()
    .map(|c| graveyard(&mut g, 0, c))
    .collect();
    let pool = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(f, n, gy[3]));
    let Decision::PayWithObjects { chosen, need, .. } = decision(&g) else {
        panic!("not the cost's question: {:?}", g.decision)
    };
    assert_eq!((chosen, need), (vec![gy[3]], 3));
    let mut opts = g.legal_actions();
    opts.sort_by_key(|a| format!("{a:?}"));
    let mut want = vec![
        Action::Pick(gy[0]),
        Action::Pick(gy[1]),
        Action::Pick(gy[2]),
        Action::No,
    ];
    want.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(opts, want, "any of the others, or don't pay");
    act(&mut g, Action::Pick(gy[1]));
    act(&mut g, Action::Pick(gy[0]));
    for &c in &[gy[3], gy[1], gy[0]] {
        assert_eq!(g.obj(c).zone, Zone::Exile, "the named three are exiled");
    }
    assert_eq!(g.obj(gy[2]).zone, Zone::Graveyard, "the unnamed one stays");
    assert!(g.obj(f).tapped);
    assert_eq!(g.players[0].pool.len(), pool + 2, "two mana");
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn thornvault_forager_forage_declined_midway_pays_nothing() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    let n = forager_mana_ability(&g, f);
    let gy: Vec<ObjId> = ["Grizzly Bears", "Typhoid Rats", "Burglar Rat"]
        .iter()
        .map(|c| graveyard(&mut g, 0, c))
        .collect();
    let pool = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(f, n, gy[0]));
    act(&mut g, Action::Pick(gy[1]));
    act(&mut g, Action::No);
    assert!(
        gy.iter().all(|&c| g.obj(c).zone == Zone::Graveyard),
        "nothing exiled"
    );
    assert!(!g.obj(f).tapped, "not tapped");
    assert_eq!(g.players[0].pool.len(), pool, "no mana");
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn thornvault_forager_searches_for_a_squirrel_card_the_player_picks() {
    let mut g = table();
    let f = put(&mut g, 0, "Thornvault Forager");
    let n = ability(&g, f, |a| !a.forage && a.mana.mana_value() == 4);
    let sq = library_card(&mut g, 0, "Squirrel Sovereign");
    let girl = library_card(&mut g, 0, "The Unbeatable Squirrel Girl");
    let bears = library_card(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(f, n));
    assert!(g.obj(f).tapped);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let Decision::Search { .. } = decision(&g) else {
        panic!("not a search: {:?}", g.decision)
    };
    let opts = g.legal_actions();
    assert!(
        opts.contains(&Action::Pick(sq)) && opts.contains(&Action::Pick(girl)),
        "Squirrel cards"
    );
    assert!(!opts.contains(&Action::Pick(bears)), "not a Bear");
    assert!(opts.contains(&Action::No), "may find nothing");
    act(&mut g, Action::Pick(girl));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(girl).zone, Zone::Hand, "to hand");
    assert_eq!(g.obj(sq).zone, Zone::Library);
}

// ---- Nuka-Cola Vending Machine ----

#[test]
fn nuka_cola_makes_food_and_a_tapped_treasure_whenever_you_sacrifice_a_food() {
    let mut g = table();
    let nuka = put(&mut g, 0, "Nuka-Cola Vending Machine");
    let make = ability(&g, nuka, |a| a.mana.mana_value() == 1);
    act(&mut g, Action::Activate(nuka, make));
    assert!(g.obj(nuka).tapped, "{{1}}, {{T}}");
    resolve_all(&mut g, &[]);
    let food = tokens(&g, 0, "Food");
    assert_eq!(food.len(), 1, "a Food");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(food[0], 0)); // {2}, {T}, Sacrifice this token: gain 3 life
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, life + 3);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1, "a Treasure");
    assert!(g.obj(t[0]).tapped, "tapped");
    // The opponent sacrificing their Food doesn't trigger it.
    let theirs = g.add_card(
        1,
        g.defs.iter().position(|d| d.token && d.name == "Food").unwrap(),
        Zone::Battlefield,
    );
    g.objects[theirs.0 as usize].since_turn = 0;
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Activate(theirs, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(
        tokens(&g, 0, "Treasure").len() + tokens(&g, 1, "Treasure").len(),
        1,
        "not theirs"
    );
}

// ---- The Unbeatable Squirrel Girl ----

#[test]
fn squirrel_girl_makes_a_squirrel_as_she_enters_and_attacks() {
    let mut g = table();
    let girl = hand(&mut g, 0, "The Unbeatable Squirrel Girl");
    act(&mut g, Action::Cast(girl));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(girl).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Squirrel").len(), 1, "enters");
    let sq = tokens(&g, 0, "Squirrel")[0];
    assert_eq!((g.power(sq), g.toughness(sq)), (1, 1));
    g.objects[girl.0 as usize].since_turn = 0;
    attack_with(&mut g, &[girl]);
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Squirrel").len(), 2, "attacks");
}

#[test]
fn squirrel_girl_doubles_your_squirrels_counting_herself_on_resolution() {
    let mut g = table();
    let girl = put(&mut g, 0, "The Unbeatable Squirrel Girl"); // no enter trigger: put there
    put(&mut g, 0, "Squirrel Sovereign"); // a Squirrel
    put(&mut g, 0, "Grizzly Bears"); // not one
    let n = ability(&g, girl, |a| a.mana.mana_value() == 4);
    act(&mut g, Action::Activate(girl, n));
    assert!(!g.items.is_empty(), "uses the stack");
    put(&mut g, 0, "Typhoid Rats"); // not a Squirrel
    put(&mut g, 0, "Mirror Entity"); // a Squirrel too, by the time it resolves
    resolve_all(&mut g, &[]);
    assert_eq!(
        tokens(&g, 0, "Squirrel").len(),
        3,
        "X = her, the Sovereign and the changeling"
    );
}
