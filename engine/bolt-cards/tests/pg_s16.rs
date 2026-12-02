//! Mac lane S, round 16: Nezahal, Titans' Nest, Rally the Galadhrim, Lae'zel, Faerie Artisans, Felidar
//! Retreat (held from rounds 14 and 15). One behavior test per card, plus the shared cost pick.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, ManaSource, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool at player 0's first main phase on turn 3, five of each basic
/// for both players.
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

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn untap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn tap_all_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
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

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn pool(g: &Game, p: usize) -> Vec<ManaSource> {
    g.players[p].pool.clone()
}

fn one_color(c: usize) -> ManaSource {
    ManaSource::of(&[bolt_core::Color::ALL[c]])
}

/// Cards on top of `p`'s library, the first named on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let ids: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    ids.into_iter().rev().collect()
}

fn pass_to_decision(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::PassPriority);
    }
}

fn count_named(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).count()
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

/// Player 0 attacks with `attackers` this turn.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn in_zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Puts `p`'s opening hand on the bottom of their library.
fn empty_hand(g: &mut Game, p: usize) {
    for c in std::mem::take(&mut g.players[p].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[p].library.insert(0, c);
    }
}

#[test]
fn nezahal_discards_three_picked_cards_to_blink_and_returns_tapped_at_the_end_step() {
    let mut g = table();
    let nez = ready(&mut g, 0, "Nezahal, Primal Tide");
    empty_hand(&mut g, 0);
    assert!(g.def_of(nez).uncounterable && g.def_of(nez).no_max_hand_size);
    let cards: Vec<ObjId> = ["Opt", "Shock", "Divination", "Sol Ring"]
        .iter()
        .map(|n| hand(&mut g, 0, n))
        .collect();
    let legal = g.legal_actions();
    for &c in &cards {
        assert!(
            legal.contains(&Action::ActivateWith(nez, 0, c)),
            "any card names the first"
        );
    }
    // Not paid: `No` leaves everything where it was.
    act(&mut g, Action::ActivateWith(nez, 0, cards[0]));
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(cards.iter().all(|&c| in_zone(&g, c) == Zone::Hand));
    act(&mut g, Action::ActivateWith(nez, 0, cards[0]));
    assert!(matches!(decision(&g), Decision::PayWithObjects { need: 3, .. }));
    assert_eq!(
        g.legal_actions(),
        vec![
            Action::Pick(cards[1]),
            Action::Pick(cards[2]),
            Action::Pick(cards[3]),
            Action::No
        ]
    );
    act(&mut g, Action::Pick(cards[2]));
    assert!(
        !g.legal_actions().contains(&Action::Pick(cards[2])),
        "picked once"
    );
    act(&mut g, Action::Pick(cards[3]));
    resolve_all(&mut g, &[]);
    assert_eq!(in_zone(&g, nez), Zone::Exile);
    for c in [cards[0], cards[2], cards[3]] {
        assert_eq!(in_zone(&g, c), Zone::Graveyard);
    }
    assert_eq!(in_zone(&g, cards[1]), Zone::Hand);
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    let back = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Nezahal, Primal Tide")
        .expect("returned");
    assert!(g.obj(back).tapped);
}

#[test]
fn nezahal_needs_three_cards_and_draws_when_an_opponent_casts_a_noncreature_spell() {
    let mut g = table();
    let nez = ready(&mut g, 1, "Nezahal, Primal Tide");
    let mine = ready(&mut g, 0, "Nezahal, Primal Tide");
    empty_hand(&mut g, 0);
    let a = hand(&mut g, 0, "Opt");
    hand(&mut g, 0, "Divination");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|x| matches!(x, Action::ActivateWith(n, ..) if *n == mine)));
    let before = g.players[1].hand.len();
    act(&mut g, Action::Cast(a));
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        let x = if matches!(g.pending, Pending::Decide(_)) {
            g.legal_actions()[0]
        } else {
            Action::PassPriority
        };
        act(&mut g, x);
    }
    assert_eq!(g.players[1].hand.len(), before + 1, "{nez:?} drew");
}

#[test]
fn titans_nest_exiles_a_graveyard_card_for_c_only_for_a_colored_spell_without_x() {
    let mut g = table();
    let nest = ready(&mut g, 0, "Titans' Nest");
    let gy = g.add_card(0, cid("Opt"), Zone::Graveyard);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let ring = hand(&mut g, 0, "Sol Ring");
    let wastes = hand(&mut g, 0, "Secure the Wastes");
    tap_all_lands(&mut g, 0);
    let land = |g: &Game, name: &str| g.permanents(0).find(|&x| g.def_of(x).name == name).expect("land");
    let (forest, plains) = (land(&g, "Forest"), land(&g, "Plains"));
    act(&mut g, Action::ActivateWith(nest, 0, gy));
    assert_eq!(in_zone(&g, gy), Zone::Exile);
    assert_eq!(g.s16.colored_spell_mana[0].0, 1);
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Cast(ring)),
        "a colorless spell can't spend it"
    );
    assert!(
        !legal.contains(&Action::Cast(bears)),
        "{{G}} still needs a Forest"
    );
    g.objects[plains.0 as usize].tapped = false;
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::CastX(wastes, 0)));
    assert!(!legal.contains(&Action::CastX(wastes, 1)), "nor a spell with X");
    g.objects[plains.0 as usize].tapped = true;
    g.objects[forest.0 as usize].tapped = false;
    assert!(g.legal_actions().contains(&Action::Cast(bears)));
    act(&mut g, Action::Cast(bears));
    resolve_all(&mut g, &[]);
    assert_eq!(in_zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.s16.colored_spell_mana[0].0, 0);
    // "At the beginning of your upkeep, surveil 1."
    on_top(&mut g, 0, &["Shock"]);
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
}

#[test]
fn rally_the_galadhrim_conspires_with_two_creatures_sharing_a_color_and_copies() {
    let mut g = table();
    let b1 = ready(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 0, "Llanowar Elves"); // summoning sick: conspire isn't a {T} cost
    let lions = ready(&mut g, 0, "Savannah Lions"); // white: no shared color
    let rally = hand(&mut g, 0, "Rally the Galadhrim");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(rally)));
    assert!(legal.contains(&Action::CastWith(rally, b1)));
    assert!(legal.contains(&Action::CastWith(rally, b2)));
    assert!(!legal.contains(&Action::CastWith(rally, lions)));
    act(&mut g, Action::CastWith(rally, b1));
    assert_eq!(g.legal_actions(), vec![Action::Pick(b2), Action::No]);
    act(&mut g, Action::Pick(b2));
    assert!(g.obj(b1).tapped && g.obj(b2).tapped);
    act(&mut g, Action::Target(obj(b1)));
    // The copy may choose a new target: Llanowar Elves.
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::ChooseTarget(_) => {
                let l = g.legal_actions();
                if l.contains(&Action::Target(obj(b2))) {
                    Action::Target(obj(b2))
                } else {
                    l[0]
                }
            }
            Pending::Decide(_) => g.legal_actions()[0],
            _ => Action::PassPriority,
        };
        act(&mut g, a);
        guard += 1;
        assert!(guard < 50);
    }
    assert_eq!(count_named(&g, 0, "Grizzly Bears"), 2);
    assert_eq!(count_named(&g, 0, "Llanowar Elves"), 2);
}

#[test]
fn rally_the_galadhrim_without_conspire_makes_one_copy() {
    let mut g = table();
    let b1 = ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 0, "Llanowar Elves");
    let rally = hand(&mut g, 0, "Rally the Galadhrim");
    act(&mut g, Action::Cast(rally));
    act(&mut g, Action::Target(obj(b1)));
    resolve_all(&mut g, &[]);
    assert_eq!(count_named(&g, 0, "Grizzly Bears"), 2);
    assert_eq!(count_named(&g, 0, "Llanowar Elves"), 1);
    assert!(!g.obj(b1).tapped);
}

#[test]
fn felidar_retreat_makes_a_white_cat_beast() {
    let mut g = table();
    put(&mut g, 0, "Felidar Retreat");
    let land = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(land));
    pass_to_decision(&mut g);
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(0));
    resolve_all(&mut g, &[]);
    let cat = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Cat Beast")
        .expect("the token");
    assert_eq!((g.power(cat), g.toughness(cat)), (2, 2));
    assert_eq!(g.colors_of(cat), [true, false, false, false, false]);
    assert!(g.has_subtype(cat, "Cat") && g.has_subtype(cat, "Beast"));
}

#[test]
fn laezel_adds_one_counter_with_felidar_retreat_and_to_a_planeswalkers_loyalty() {
    let mut g = table();
    put(&mut g, 0, "Felidar Retreat");
    let lae = put(&mut g, 0, "Lae'zel, Vlaakith's Champion");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let land = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(land));
    pass_to_decision(&mut g);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).counters, 2, "that many plus one");
    assert_eq!(g.obj(lae).counters, 2);
    assert_eq!(g.obj(theirs).counters, 0);
    assert!(g.keywords(bears).has(bolt_core::Keywords::VIGILANCE));
    let teferi = hand(&mut g, 0, "Teferi, Time Raveler");
    act(&mut g, Action::Cast(teferi));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(teferi).loyalty, 5, "4 plus one");
}

#[test]
fn faerie_artisans_copies_an_opponents_entering_creature_as_an_artifact_and_exiles_the_last() {
    let mut g = table();
    put(&mut g, 0, "Faerie Artisans");
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    let bears = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    resolve_all(&mut g, &[]);
    let first = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Grizzly Bears")
        .expect("the copy");
    assert!(g.types_of(first).artifact && g.types_of(first).creature);
    let lions = hand(&mut g, 1, "Savannah Lions");
    act(&mut g, Action::Cast(lions));
    resolve_all(&mut g, &[]);
    assert_eq!(count_named(&g, 0, "Savannah Lions"), 1);
    assert_eq!(
        count_named(&g, 0, "Grizzly Bears"),
        0,
        "the earlier token is exiled"
    );
    assert_eq!(count_named(&g, 1, "Grizzly Bears"), 1);
}
