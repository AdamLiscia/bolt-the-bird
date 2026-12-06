//! Mac lane JN: Jinnie Fay, Jetmir's Second's token replacement (one choice per token-creation
//! event, applied after the other replacements) and New Blood (tap a Vampire you name; gain
//! control; the creature becomes a Vampire, the text change approximated). Engine pieces in
//! game/lp_jn.rs.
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

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn token_def(g: &Game, name: &str) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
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

fn until_decision(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::Decide(_)));
}

/// `p`'s tokens named `name`.
fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == name)
        .collect()
}

/// Casts Big Score ("Draw two cards and create two Treasure tokens.", discarding a Plains) for
/// player 0 and passes until something is asked or it has resolved.
fn big_score(g: &mut Game) -> ObjId {
    let spell = hand(g, 0, "Big Score");
    let discard = hand(g, 0, "Plains");
    act(g, Action::CastWith(spell, discard));
    advance(g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.items.is_empty()
    });
    spell
}

/// Jinnie Fay's question for `n` tokens of player 0.
fn assert_jinnie_asks(g: &Game, n: usize) -> Vec<ObjId> {
    assert_eq!(g.pending, Pending::Decide(0), "Jinnie Fay's controller decides");
    let Decision::LpJnTokensInstead { player, tokens, .. } = decision(g) else {
        panic!("not Jinnie Fay's question: {:?}", g.decision)
    };
    assert_eq!(player, 0);
    assert_eq!(tokens.len(), n, "that many");
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)],
        "keep, Cats or Dogs"
    );
    tokens
}

#[test]
fn every_lane_lp_jn_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_JN_SCRIPTED {
        supported(name);
    }
}

// ---- Jinnie Fay, Jetmir's Second ----

#[test]
fn jinnie_fay_treasures_become_cats_on_request() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    big_score(&mut g);
    let made = assert_jinnie_asks(&g, 2);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    assert!(tokens(&g, 0, "Treasure").is_empty(), "instead of the Treasures");
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 2);
    for c in cats {
        assert!(made.contains(&c));
        assert_eq!((g.power(c), g.toughness(c)), (2, 2));
        assert!(g.keywords(c).has(Keywords::HASTE));
        assert_eq!(g.colors_of(c), [false, false, false, false, true], "green");
        assert!(g.types_of(c).creature && !g.types_of(c).artifact);
    }
}

#[test]
fn jinnie_fay_treasures_become_dogs_on_request() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    big_score(&mut g);
    assert_jinnie_asks(&g, 2);
    act(&mut g, Action::Mode(2));
    resolve_all(&mut g, &[]);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let dogs = tokens(&g, 0, "Dog");
    assert_eq!(dogs.len(), 2);
    for d in dogs {
        assert_eq!((g.power(d), g.toughness(d)), (3, 1));
        assert!(g.keywords(d).has(Keywords::VIGILANCE));
        assert_eq!(g.colors_of(d), [false, false, false, false, true], "green");
    }
}

#[test]
fn jinnie_fay_may_keep_the_original_tokens() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    big_score(&mut g);
    assert_jinnie_asks(&g, 2);
    act(&mut g, Action::Mode(0));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2, "the Treasures, as made");
    assert!(tokens(&g, 0, "Cat").is_empty() && tokens(&g, 0, "Dog").is_empty());
}

#[test]
fn jinnie_fay_an_event_making_three_makes_three() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    let siege = hand(&mut g, 0, "Siege-Gang Commander");
    act(&mut g, Action::Cast(siege));
    until_decision(&mut g);
    assert_jinnie_asks(&g, 3);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Cat").len(), 3, "three Cats");
    assert!(tokens(&g, 0, "Goblin").is_empty());
}

#[test]
fn jinnie_fay_two_separate_events_ask_twice() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    big_score(&mut g);
    assert_jinnie_asks(&g, 2);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    big_score(&mut g);
    assert_jinnie_asks(&g, 2);
    act(&mut g, Action::Mode(2));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Cat").len(), 2);
    assert_eq!(tokens(&g, 0, "Dog").len(), 2);
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn jinnie_fay_comes_after_doubling_season_so_the_count_is_doubled_first() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    put(&mut g, 0, "Doubling Season");
    big_score(&mut g);
    assert_jinnie_asks(&g, 4);
    act(&mut g, Action::Mode(1));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Cat").len(), 4, "twice two, then replaced");
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn jinnie_fay_does_not_touch_an_opponents_tokens() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    let victim = put(&mut g, 1, "Sol Ring");
    let beast_within = hand(&mut g, 0, "Beast Within");
    act(&mut g, Action::Cast(beast_within));
    act(&mut g, Action::Target(obj(victim)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 1, "Beast").len(), 1, "the opponent's Beast, unasked");
    assert!(tokens(&g, 1, "Cat").is_empty() && tokens(&g, 1, "Dog").is_empty());
}

#[test]
fn jinnie_fay_covers_token_copies() {
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    let treasure = token_def(&g, "Treasure");
    let original = g.add_card(0, treasure, Zone::Battlefield);
    let harvest = hand(&mut g, 0, "Second Harvest");
    act(&mut g, Action::Cast(harvest));
    until_decision(&mut g);
    let made = assert_jinnie_asks(&g, 1);
    assert!(!made.contains(&original), "the copy, not the original");
    act(&mut g, Action::Mode(2));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Dog").len(), 1, "the copy is a Dog instead");
    assert_eq!(tokens(&g, 0, "Treasure"), vec![original], "the original stays");
}

#[test]
fn jinnie_fay_without_jinnie_nothing_is_asked() {
    let mut g = table();
    let spell = big_score(&mut g);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

// ---- New Blood ----

/// The cast actions offered for `card`.
fn casts(g: &Game, card: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Cast(c) | Action::CastWith(c, _) if *c == card))
        .collect()
}

#[test]
#[allow(non_snake_case)] // the double underscore marks the approximation in the name
fn new_blood_steals_and_adds_vampire__text_change_approximated() {
    // APPROXIMATION: the text change ("replacing all instances of one creature type with
    // Vampire") isn't implemented; the creature becomes a Vampire in addition to its other types.
    let mut g = table();
    let hexmage = put(&mut g, 0, "Vampire Hexmage");
    let cordial = put(&mut g, 0, "Cordial Vampire");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let new_blood = hand(&mut g, 0, "New Blood");
    let mut offered = casts(&g, new_blood);
    offered.sort_by_key(|a| format!("{a:?}"));
    let mut want = vec![
        Action::CastWith(new_blood, hexmage),
        Action::CastWith(new_blood, cordial),
    ];
    want.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(
        offered, want,
        "the player names the Vampire to tap; no automatic choice"
    );
    act(&mut g, Action::CastWith(new_blood, cordial));
    act(&mut g, Action::Target(obj(dragon)));
    assert!(g.obj(cordial).tapped, "tapped as the cost is paid");
    assert!(!g.obj(hexmage).tapped, "the other Vampire stays untapped");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).controller, 0, "gain control");
    assert!(g.has_subtype(dragon, "Vampire"), "a Vampire in addition");
    assert!(g.has_subtype(dragon, "Dragon"), "its other types stay");
    assert_eq!(g.obj(new_blood).zone, Zone::Graveyard);
}

#[test]
fn new_blood_needs_an_untapped_vampire() {
    let mut g = table();
    let hexmage = put(&mut g, 0, "Vampire Hexmage");
    put(&mut g, 1, "Shivan Dragon");
    let new_blood = hand(&mut g, 0, "New Blood");
    g.objects[hexmage.0 as usize].tapped = true;
    assert!(casts(&g, new_blood).is_empty(), "no untapped Vampire, no cast");
    g.objects[hexmage.0 as usize].tapped = false;
    assert_eq!(casts(&g, new_blood), vec![Action::CastWith(new_blood, hexmage)]);
}

#[test]
fn jinnie_fay_asks_after_a_fabricate_choice_makes_servos() {
    // The Servos are created while Fabricate's own decision is answered: Jinnie Fay asks next.
    let mut g = table();
    put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
    let master = hand(&mut g, 0, "Marionette Master");
    act(&mut g, Action::Cast(master));
    until_decision(&mut g);
    assert!(matches!(decision(&g), Decision::Fabricate { n: 3, .. }));
    act(&mut g, Action::No); // three Servos instead of counters
    assert_jinnie_asks(&g, 3);
    act(&mut g, Action::Mode(2));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Dog").len(), 3);
    assert!(tokens(&g, 0, "Servo").is_empty());
}
