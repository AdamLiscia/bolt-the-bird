//! Cards push 4, engine lane "skipslots". Scripts in src/scripts/w4_c_skipslots.rs; engine pieces:
//! bolt-core game/w4c_skipslots.rs, and lane targets' `skippable` words (tested alone in bolt-core
//! tests/w4c_targets.rs). Helpers copied from tests/w4_c_ruxa.rs. All games here have four seats.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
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
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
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

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// A token of this name on `p`'s battlefield.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let s = set("CMD").unwrap();
    let def = (0..s.defs.len()).find(|&c| s.is_token(c) && s.defs[c].name == name);
    g.add_card(p, def.expect("a token"), Zone::Battlefield)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Answers the target words in order: `Some` is chosen, `None` skipped. Each must be offered a skip.
fn words(g: &mut Game, answers: &[Option<ObjId>]) {
    for (i, a) in answers.iter().enumerate() {
        assert!(
            matches!(g.pending, Pending::ChooseTarget(0)),
            "word {i}: {:?}",
            g.pending
        );
        assert!(g.legal_actions().contains(&Action::No), "word {i} can be skipped");
        act(g, a.map_or(Action::No, target));
    }
    assert!(!matches!(g.pending, Pending::ChooseTarget(_)), "no word left");
}

/// Passes priority until something is asked or the stack is empty.
fn resolve(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SKIPSLOTS_SCRIPTED {
        supported(name);
    }
}

// ---- Reconstruct History ----

#[test]
fn reconstruct_history_skips_words_by_themselves() {
    let mut g = game_n(4);
    let bident = graveyard(&mut g, 0, "Bident of Thassa"); // an artifact and an enchantment
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let sorcery = graveyard(&mut g, 0, "Divination");
    let ajani = graveyard(&mut g, 0, "Ajani Goldmane");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Sol Ring");
    let c = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    for a in [None, Some(bident), None, Some(sorcery), None] {
        offered.push(object_targets(&g));
        words_one(&mut g, a);
    }
    assert_eq!(
        offered,
        [
            vec![bident, ring],
            vec![bident],
            vec![bolt],
            vec![sorcery],
            vec![ajani]
        ],
        "each word by itself, only from your graveyard"
    );
    resolve(&mut g);
    assert_eq!([bident, sorcery].map(|x| zone(&g, x)), [Zone::Hand; 2]);
    assert_eq!(
        [ring, bolt, ajani, bears, theirs].map(|x| zone(&g, x)),
        [Zone::Graveyard; 5]
    );
    assert_eq!(zone(&g, c), Zone::Exile);
}

/// One word's answer, without looking at what follows.
fn words_one(g: &mut Game, a: Option<ObjId>) {
    assert!(g.legal_actions().contains(&Action::No));
    act(g, a.map_or(Action::No, target));
}

#[test]
fn reconstruct_history_one_card_for_two_words() {
    let mut g = game_n(4);
    let bident = graveyard(&mut g, 0, "Bident of Thassa");
    let c = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(c));
    // CR 115.3: once for each "target" word.
    words(&mut g, &[Some(bident), Some(bident), None, None, None]);
    resolve(&mut g);
    assert_eq!(zone(&g, bident), Zone::Hand);
    assert_eq!(g.players[0].hand.iter().filter(|&&x| x == bident).count(), 1);
}

#[test]
fn reconstruct_history_with_no_target_still_resolves() {
    let mut g = game_n(4);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(c));
    words(&mut g, &[None; 5]);
    resolve(&mut g);
    assert_eq!((zone(&g, ring), zone(&g, c)), (Zone::Graveyard, Zone::Exile));
}

// ---- Chaotic Transformation ----

/// Seat 2 has a Sol Ring and a Serra Angel; on its library an artifact creature, then a creature.
fn chaos() -> (Game, [ObjId; 4]) {
    let mut g = game_n(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = top(&mut g, 2, "Grizzly Bears");
    let juggernaut = top(&mut g, 2, "Juggernaut");
    let c = hand(&mut g, 0, "Chaotic Transformation");
    act(&mut g, Action::Cast(c));
    words(&mut g, &[Some(ring), Some(angel), None, None, None]);
    resolve(&mut g);
    // Both are exiled before anything is revealed, and their controller chooses, not the caster.
    assert_eq!([ring, angel].map(|x| zone(&g, x)), [Zone::Exile; 2]);
    assert_eq!(g.pending, Pending::Decide(2));
    assert_eq!(g.legal_actions(), [Action::Pick(ring), Action::Pick(angel)]);
    (g, [ring, angel, bears, juggernaut])
}

#[test]
fn chaotic_transformation_the_artifact_first() {
    let (mut g, [ring, _, bears, juggernaut]) = chaos();
    act(&mut g, Action::Pick(ring));
    resolve(&mut g);
    assert_eq!([bears, juggernaut].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
    assert_eq!(g.objects[bears.0 as usize].controller, 2);
}

#[test]
fn chaotic_transformation_the_creature_first() {
    let (mut g, [_, angel, bears, juggernaut]) = chaos();
    act(&mut g, Action::Pick(angel));
    resolve(&mut g);
    // The Juggernaut came for the Angel, and no artifact card is left for the Ring.
    assert_eq!(
        [bears, juggernaut].map(|x| zone(&g, x)),
        [Zone::Library, Zone::Battlefield]
    );
}

/// Seat 1 is asked which permanent is first and concedes, at the first question or the second: seat 2
/// still gets a card for its own.
#[test]
fn chaotic_transformation_goes_on_when_the_player_asked_concedes() {
    for answers in [0, 1] {
        let mut g = game_n(4);
        let ring = put(&mut g, 1, "Sol Ring");
        let angel = put(&mut g, 1, "Serra Angel");
        let growth = put(&mut g, 1, "Glorious Anthem");
        let island = named(&g, 2, "Island")[0];
        top(&mut g, 1, "Juggernaut");
        let (plains, library) = (named(&g, 2, "Plains").len(), g.players[2].library.len());
        let c = hand(&mut g, 0, "Chaotic Transformation");
        act(&mut g, Action::Cast(c));
        words(
            &mut g,
            &[Some(ring), Some(angel), Some(growth), None, Some(island)],
        );
        resolve(&mut g);
        for _ in 0..answers {
            act(&mut g, Action::Pick(ring));
            resolve(&mut g);
        }
        assert_eq!(g.pending, Pending::Decide(1), "after {answers} answers");
        g.concede(1);
        resolve(&mut g);
        assert!(g.items.is_empty() && g.decision.is_none());
        assert_eq!((zone(&g, island), zone(&g, c)), (Zone::Exile, Zone::Graveyard));
        assert_eq!(
            named(&g, 2, "Plains").len(),
            plains + 1,
            "after {answers} answers"
        );
        assert_eq!(g.players[2].library.len(), library - 1);
    }
}

#[test]
fn chaotic_transformation_one_permanent_for_two_words_and_a_land() {
    let mut g = game_n(4);
    let solemn = put(&mut g, 3, "Solemn Simulacrum");
    let island = named(&g, 1, "Island")[0];
    let bears = top(&mut g, 3, "Grizzly Bears");
    let juggernaut = top(&mut g, 3, "Juggernaut");
    let (plains, library) = (named(&g, 1, "Plains").len(), g.players[1].library.len());
    let c = hand(&mut g, 0, "Chaotic Transformation");
    act(&mut g, Action::Cast(c));
    words(&mut g, &[Some(solemn), Some(solemn), None, None, Some(island)]);
    resolve(&mut g);
    assert!(
        g.items.is_empty() && g.decision.is_none(),
        "one permanent each: nothing to choose"
    );
    assert_eq!([solemn, island].map(|x| zone(&g, x)), [Zone::Exile; 2]);
    assert_eq!(
        [juggernaut, bears].map(|x| zone(&g, x)),
        [Zone::Battlefield, Zone::Library]
    );
    assert_eq!(named(&g, 1, "Plains").len(), plains + 1);
    assert_eq!(g.players[1].library.len(), library - 1);
}

#[test]
fn chaotic_transformation_a_planeswalker_only_and_nothing_found() {
    let mut g = game_n(4);
    let ajani = put(&mut g, 2, "Ajani Goldmane");
    g.objects[ajani.0 as usize].loyalty = 4;
    let library = g.players[2].library.len();
    let c = hand(&mut g, 0, "Chaotic Transformation");
    act(&mut g, Action::Cast(c));
    for _ in 0..3 {
        assert!(!object_targets(&g).contains(&ajani));
        words_one(&mut g, None);
    }
    assert_eq!(object_targets(&g), [ajani]);
    words(&mut g, &[Some(ajani), None]);
    resolve(&mut g);
    assert_eq!(zone(&g, ajani), Zone::Exile);
    assert_eq!(
        g.players[2].library.len(),
        library,
        "all of it revealed and shuffled in again"
    );
}

// ---- Don & Leo, Problem Solvers ----

/// Seat 0 with Don & Leo, at its end step's targets.
fn end_step(set_up: impl FnOnce(&mut Game) -> Vec<ObjId>) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = game_n(4);
    let don = put(&mut g, 0, "Don & Leo, Problem Solvers");
    let cards = set_up(&mut g);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!((g.step, g.active), (Step::End, 0));
    (g, don, cards)
}

#[test]
fn don_and_leo_return_both_under_their_owners_control() {
    let (mut g, _, cards) = end_step(|g| {
        let ring = put(g, 2, "Sol Ring");
        g.objects[ring.0 as usize].controller = 0; // seat 2's, under your control
        vec![ring, put(g, 0, "Elvish Visionary"), put(g, 2, "Serra Angel")]
    });
    let (ring, visionary) = (cards[0], cards[1]);
    g.objects[visionary.0 as usize].counters = 2;
    assert_eq!(object_targets(&g), [ring]);
    let library = g.players[0].library.len();
    words(&mut g, &[Some(ring), Some(visionary)]);
    resolve(&mut g);
    assert_eq!([ring, visionary].map(|x| zone(&g, x)), [Zone::Battlefield; 2]);
    assert_eq!(g.objects[ring.0 as usize].controller, 2, "its owner's");
    assert_eq!(g.objects[visionary.0 as usize].counters, 0, "a new object");
    assert_eq!(
        g.players[0].library.len(),
        library - 1,
        "it entered: a card drawn"
    );
}

#[test]
fn don_and_leo_only_the_creature_and_a_token_is_gone() {
    let (mut g, don, cards) = end_step(|g| {
        let t = token(g, 0, "Saproling");
        vec![t, put(g, 0, "Sol Ring"), put(g, 1, "Serra Angel")]
    });
    let (saproling, ring, theirs) = (cards[0], cards[1], cards[2]);
    let before = g.objects[ring.0 as usize].zcc;
    words_one(&mut g, None);
    let creatures = object_targets(&g);
    assert!(creatures.contains(&don) && creatures.contains(&saproling) && !creatures.contains(&theirs));
    words(&mut g, &[Some(saproling)]);
    resolve(&mut g);
    assert_ne!(zone(&g, saproling), Zone::Battlefield);
    assert_eq!(g.objects[ring.0 as usize].zcc, before, "the artifact was skipped");
}

// ---- The Spot, Living Portal ----

/// Seat 0 casts The Spot; its enters ability's words are answered so.
fn spot(g: &mut Game, answers: [Option<ObjId>; 2]) -> ObjId {
    let c = hand(g, 0, "The Spot, Living Portal");
    act(g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
    words(g, &answers);
    c
}

#[test]
fn the_spot_returns_both_cards_when_it_dies() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = graveyard(&mut g, 3, "Grizzly Bears");
    let bolt = graveyard(&mut g, 3, "Lightning Bolt");
    let c = spot(&mut g, [Some(angel), Some(bears)]);
    resolve(&mut g);
    assert_eq!([angel, bears].map(|x| zone(&g, x)), [Zone::Exile; 2]);
    murder(&mut g, c, first);
    assert_eq!(g.players[0].library.first(), Some(&c), "the bottom");
    assert!(g.players[2].hand.contains(&angel) && g.players[3].hand.contains(&bears));
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn the_spot_only_a_graveyard_card() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = graveyard(&mut g, 3, "Grizzly Bears");
    graveyard(&mut g, 3, "Lightning Bolt");
    graveyard(&mut g, 1, "Island");
    let c = hand(&mut g, 0, "The Spot, Living Portal");
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let first_word = object_targets(&g);
    assert!(first_word.contains(&angel) && !first_word.contains(&bears));
    assert!(!first_word.contains(&named(&g, 2, "Island")[0]), "nonland");
    words_one(&mut g, None);
    assert_eq!(
        object_targets(&g),
        [bears],
        "a nonland permanent card in any graveyard"
    );
    words(&mut g, &[Some(bears)]);
    resolve(&mut g);
    assert_eq!(
        [angel, bears].map(|x| zone(&g, x)),
        [Zone::Battlefield, Zone::Exile]
    );
}

/// It dies with its enters ability on the stack: nothing is exiled with it yet as it goes to the
/// library, so what's exiled then never comes back.
#[test]
fn the_spot_dies_before_its_enters_ability_resolves() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let c = spot(&mut g, [Some(angel), None]);
    murder(&mut g, c, first);
    assert_eq!(g.players[0].library.first(), Some(&c));
    assert_eq!(zone(&g, angel), Zone::Exile);
}

/// The ruling: a token can't be moved from the graveyard, so nothing returns. Nor does a card that
/// left the graveyard before the trigger resolved.
#[test]
fn the_spot_not_put_into_the_library_returns_nothing() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let c = spot(&mut g, [Some(angel), None]);
    resolve(&mut g);
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, target(c));
    while zone(&g, c) != Zone::Graveyard || g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    // Its dies trigger is on the stack: as if someone returned the card to its owner's hand.
    g.players[0].graveyard.retain(|&x| x != c);
    g.players[0].hand.push(c);
    let o = &mut g.objects[c.0 as usize];
    (o.zone, o.zcc) = (Zone::Hand, o.zcc + 1);
    run(&mut g, first);
    assert_eq!((zone(&g, c), zone(&g, angel)), (Zone::Hand, Zone::Exile));
}

// ---- Rise from the Wreck, Fang-Druid Summoner (lane ruxa's "no abilities") ----

#[test]
fn rise_from_the_wreck_each_word_by_itself() {
    let mut g = game_n(4);
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let mount = graveyard(&mut g, 0, "The Gitrog, Ravenous Ride");
    let copter = graveyard(&mut g, 0, "Smuggler's Copter");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rise from the Wreck");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    for a in [None, Some(mount), None, Some(bears)] {
        offered.push(object_targets(&g));
        words_one(&mut g, a);
    }
    assert_eq!(
        offered,
        [vec![angel, mount, bears], vec![mount], vec![copter], vec![bears]]
    );
    resolve(&mut g);
    assert_eq!([mount, bears].map(|x| zone(&g, x)), [Zone::Hand; 2]);
    assert_eq!([angel, copter, theirs].map(|x| zone(&g, x)), [Zone::Graveyard; 3]);
}

/// Seat 0's Fang-Druid Summoner enters and its search is taken, the library searched too or not.
/// (in the library: a Grizzly Bears and a Serra Angel; in the graveyard: Savannah Lions.)
fn druid(library: Action) -> (Game, [ObjId; 3]) {
    let mut g = game_n(4);
    let bears = top(&mut g, 0, "Grizzly Bears");
    top(&mut g, 0, "Serra Angel");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fang-Druid Summoner");
    act(&mut g, Action::Cast(c));
    resolve(&mut g);
    assert_eq!(g.pending, Pending::Decide(0), "you may");
    act(&mut g, Action::Yes);
    resolve(&mut g);
    assert_eq!(g.legal_actions(), [Action::Yes, Action::No], "the library too?");
    act(&mut g, library);
    (g, [c, bears, lions])
}

#[test]
fn fang_druid_summoner_searches_both() {
    let (mut g, [_, bears, lions]) = druid(Action::Yes);
    assert_eq!(
        g.legal_actions(),
        [Action::Pick(bears), Action::Pick(lions), Action::No]
    );
    let library = g.players[0].library.clone();
    act(&mut g, Action::Pick(lions));
    resolve(&mut g);
    assert_eq!([bears, lions].map(|x| zone(&g, x)), [Zone::Library, Zone::Hand]);
    assert_ne!(
        g.players[0].library, library,
        "shuffled, though the card came from the graveyard"
    );
    assert_eq!(g.players[0].library.len(), library.len());
}

#[test]
fn fang_druid_summoner_only_the_graveyard() {
    let (mut g, [_, bears, lions]) = druid(Action::No);
    assert_eq!(g.legal_actions(), [Action::Pick(lions), Action::No]);
    let library = g.players[0].library.clone();
    act(&mut g, Action::Pick(lions));
    resolve(&mut g);
    assert_eq!([bears, lions].map(|x| zone(&g, x)), [Zone::Library, Zone::Hand]);
    assert_eq!(g.players[0].library, library, "not searched, not shuffled");
}

// ---- A skipped word is no target: "targets only", "a single target" (Yawgmoth's Vile Offering) ----

/// Seat 0 casts Yawgmoth's Vile Offering (its card in a graveyard, its creature): it's on the stack.
/// Seat 0 needs a legendary creature. A Serra Angel is in seat 3's graveyard.
fn offering(g: &mut Game, card: bool, creature: ObjId) -> [ObjId; 2] {
    let angel = graveyard(g, 3, "Serra Angel");
    let c = hand(g, 0, "Yawgmoth's Vile Offering");
    act(g, Action::Cast(c));
    words(g, &[card.then_some(angel), Some(creature)]);
    [c, angel]
}

fn zones(g: &Game, all: &[ObjId]) -> Vec<Zone> {
    all.iter().map(|&x| zone(g, x)).collect()
}

#[test]
fn feather_sees_a_spell_that_targets_only_her() {
    let mut g = game_n(4);
    let feather = put(&mut g, 0, "Feather, Radiant Arbiter");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let [c, angel] = offering(&mut g, false, feather);
    resolve(&mut g);
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Pick(mine)) && l.contains(&Action::Pick(theirs)),
        "{:?}: {l:?}",
        g.pending
    );
    act(&mut g, Action::Pick(theirs));
    act(&mut g, Action::Yes);
    run(&mut g, first);
    // The copy destroys theirs (its first word is skipped too), then the spell Feather.
    assert_eq!(
        zones(&g, &[theirs, feather, mine, angel, c]),
        [
            Zone::Graveyard,
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Exile
        ]
    );
}

#[test]
fn zada_copies_for_each_other_creature() {
    let mut g = game_n(4);
    let zada = put(&mut g, 0, "Zada, Hedron Grinder");
    let mine = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let [_, angel] = offering(&mut g, false, zada);
    run(&mut g, first);
    assert_eq!(zones(&g, &[zada, mine[0], mine[1]]), [Zone::Graveyard; 3]);
    assert_eq!(zones(&g, &[theirs, angel]), [Zone::Battlefield, Zone::Graveyard]);
}

/// With both words used it doesn't target only Zada.
#[test]
fn zada_does_nothing_for_two_targets() {
    let mut g = game_n(4);
    let zada = put(&mut g, 0, "Zada, Hedron Grinder");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let [_, angel] = offering(&mut g, true, zada);
    run(&mut g, first);
    assert_eq!(
        zones(&g, &[zada, mine, angel]),
        [Zone::Graveyard, Zone::Battlefield, Zone::Battlefield]
    );
}

#[test]
fn radiate_copies_a_spell_with_a_skipped_word() {
    for both in [false, true] {
        let mut g = game_n(4);
        let k = put(&mut g, 0, "Katsumasa, the Animator");
        let bears = [1, 2, 3].map(|p| put(&mut g, p, "Grizzly Bears"));
        let [c, _] = offering(&mut g, both, bears[1]);
        let r = hand(&mut g, 0, "Radiate");
        let castable = g.legal_actions().contains(&Action::Cast(r));
        assert_eq!(castable, !both, "a single permanent or player");
        if castable {
            act(&mut g, Action::Cast(r));
            assert_eq!(object_targets(&g), [c]);
            act(&mut g, target(c));
            run(&mut g, first);
            assert_eq!(
                zones(&g, &[k, bears[0], bears[1], bears[2]]),
                [Zone::Graveyard; 4]
            );
        }
    }
}

#[test]
fn grip_of_chaos_reselects_the_one_target() {
    let mut changed = 0;
    for seed in 0..12 {
        let mut g = game_seeded(4, 5, seed);
        put(&mut g, 0, "Grip of Chaos");
        let k = put(&mut g, 0, "Katsumasa, the Animator");
        let bears = [1, 2, 3].map(|p| put(&mut g, p, "Grizzly Bears"));
        let [_, angel] = offering(&mut g, false, bears[1]);
        assert_eq!(g.items.len(), 2, "the spell, and Grip's trigger on it");
        run(&mut g, first);
        let all = [k, bears[0], bears[1], bears[2]];
        let dead = all.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count();
        assert_eq!(dead, 1);
        assert_eq!(zone(&g, angel), Zone::Graveyard, "its word stays skipped");
        changed += usize::from(zone(&g, bears[1]) != Zone::Graveyard);
    }
    assert!(changed > 0, "never another creature in 12 games");
}

#[test]
fn grip_of_chaos_ignores_two_targets() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grip of Chaos");
    put(&mut g, 0, "Katsumasa, the Animator");
    let bears = put(&mut g, 2, "Grizzly Bears");
    offering(&mut g, true, bears);
    assert_eq!(g.items.len(), 1);
}
