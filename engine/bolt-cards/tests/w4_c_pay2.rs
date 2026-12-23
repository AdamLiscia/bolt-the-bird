//! Push 4 core, lane pay2: payments on resolution, restricted, rider and kept mana, morph with {X}.
//! Scripts in src/scripts/w4_c_pay2.rs, engine in bolt-core's game/w4c_pay2.rs. Helpers from
//! tests/w4_c_facedown.rs. That existing cards pay as before is held by tests/w4_c_mana.rs's
//! `existing_cards_pay_as_before_*`, recorded before either lane.

#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

// Parked: cards of the lane's theme that need something it doesn't have.
// Cloudform: [needs:other] an enchantment that becomes an Aura as it enters, attached to what it manifests.
// Lightform: [needs:other] the same as Cloudform.
// Ugin's Mastery: [needs:keyword-trigger] an attack trigger on the attackers' total power; its spell trigger is for colorless creature spells.
// Primordial Mist: [needs:cost] exiling a face-down permanent you control face up as a cost, then playing that card.
// Bayek of Siwa: [needs:other] a static ability for historic permanents.

mod common;

use bolt_cards::set;
use bolt_core::game::{FaceDownSlot, MAX_SEATS};
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with ten of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 10)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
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

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Player `p`'s hand size.
fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn obj_target(x: ObjId) -> Vec<Target> {
    vec![Target::Object(x)]
}

/// Adds a card to the top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` that's legal, else yes, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// The special action (its triggers are left on the stack).
fn turn_up(g: &mut Game, id: ObjId) {
    act(g, Action::Activate(id, 0));
    assert!(!g.obj(id).face_down);
}

/// Seat `p` (with priority) casts `name` face down and it resolves.
fn face_down(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::CastAlternative(c));
    settle(g);
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield, "{name}");
    c
}

/// Player 0 casts Murder on `id`.
fn murder(g: &mut Game, id: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, choose(vec![Action::Target(obj(id))]));
    assert_eq!(g.obj(id).zone, Zone::Graveyard);
}

/// The active player attacks (creature, player) and passes to the second main phase, answering with `f`.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let p = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &(a, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn face_downs(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.obj(x).face_down).collect()
}

/// Seat 0's floating mana: (ordinary, restricted or with a rider).
fn floating(g: &Game) -> (usize, usize) {
    let mine = g.w4cmana.pool.iter().filter(|u| u.player == 0).count();
    (g.players[0].pool.len(), mine)
}

/// Whether seat 0 could cast a new `name` from its hand; the card is taken away again.
fn castable(g: &Game, name: &str) -> bool {
    let mut h = g.clone();
    let c = hand(&mut h, 0, name);
    can(&h, Action::Cast(c))
}

/// Turned up for a morph cost with this X.
fn for_x(id: ObjId, x: u8) -> Action {
    Action::ActivateX {
        id,
        n: 0,
        victim: None,
        x,
    }
}

/// A seat that isn't next to seat 0 when there are more than two.
fn far(n: usize) -> usize {
    if n > 2 {
        2
    } else {
        1
    }
}

/// `multi(n)` with no lands.
fn bare(n: usize) -> Game {
    let mut g = game_with(n, 0);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

#[test]
fn every_lane_pay2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_PAY2_SCRIPTED {
        supported(name);
        assert!(
            set("CMD").unwrap().defs[cid(name)].mana_ext.w4c_pay2.card,
            "{name} doesn't turn the lane's hooks on"
        );
    }
}

#[test]
fn without_its_cards_the_lane_is_off() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sol Ring");
        hand(&mut g, 0, "Llanowar Elves");
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.w4c_pay2.on && !g.w4c_pay2.artifacts);
        assert!(g.w4cmana.pool.is_empty());
    }
}

// ---------------------------------------------------------------- restricted mana

#[test]
fn lord_of_the_forsaken_pays_life_for_graveyard_spells() {
    for n in [2, 4] {
        let mut g = bare(n);
        let lord = put(&mut g, 0, "Lord of the Forsaken");
        put(&mut g, 0, "Island");
        let think = graveyard(&mut g, 0, "Think Twice"); // flashback {2}{U}
        assert!(!can(&g, Action::CastFlashback(think)));
        act(&mut g, Action::Activate(lord, 1));
        assert_eq!((g.players[0].life, floating(&g)), (39, (0, 1)));
        assert!(!can(&g, Action::CastFlashback(think)), "two are needed");
        act(&mut g, Action::Activate(lord, 1));
        assert_eq!((g.players[0].life, floating(&g)), (38, (0, 2)));
        assert!(!g.obj(lord).tapped, "no {T} in the cost");
        assert!(!castable(&g, "Sol Ring"), "a spell from your hand");
        assert!(!castable(&g, "Think Twice"), "{{1}}{{U}} from your hand");
        let before = cards(&g, 0);
        act(&mut g, Action::CastFlashback(think));
        settle(&mut g);
        assert_eq!((floating(&g), cards(&g, 0)), ((0, 0), before + 1));
        assert_eq!(g.obj(think).zone, Zone::Exile);
    }
}

#[test]
fn lord_of_the_forsakens_mana_is_no_use_for_abilities_and_goes_with_the_step() {
    let mut g = bare(2);
    let lord = put(&mut g, 0, "Lord of the Forsaken");
    let stone = put(&mut g, 0, "Mind Stone"); // {1}, {T}, Sacrifice: draw a card
    act(&mut g, Action::Activate(lord, 1));
    assert!(!can(&g, Action::Activate(stone, 0)));
    advance(&mut g, |g| g.step == Step::BeginCombat);
    assert_eq!(floating(&g), (0, 0));
}

#[test]
fn lord_of_the_forsaken_sacrifices_another_creature_to_mill_any_player() {
    for n in [2, 4] {
        let mut g = bare(n);
        let lord = put(&mut g, 0, "Lord of the Forsaken");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::ActivateWith(lord, 0, bears)), "{{B}}");
        put(&mut g, 0, "Swamp");
        assert!(!can(&g, Action::ActivateWith(lord, 0, lord)), "another creature");
        let q = far(n);
        let library = g.players[q].library.len();
        act(&mut g, Action::ActivateWith(lord, 0, bears));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(g.players[q].library.len(), library - 3);
        assert_eq!(g.players[q].graveyard.len(), 3);
    }
}

#[test]
fn galazeth_makes_artifacts_tap_for_instants_and_sorceries() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = bare(n);
        let memnite = put(&mut g, 0, "Memnite");
        let theirs = put(&mut g, q, "Memnite");
        let tap = |id| Action::Activate(id, bolt_core::W4C_PAY2_ARTIFACT_MANA);
        assert!(!can(&g, tap(memnite)), "without Galazeth");
        let galazeth = put(&mut g, 0, "Galazeth Prismari");
        assert!(!can(&g, tap(galazeth)), "not an artifact");
        assert!(!can(&g, tap(theirs)), "an opponent's");
        assert!(!castable(&g, "Lightning Bolt"));
        act(&mut g, tap(memnite));
        assert!(g.obj(memnite).tapped && !can(&g, tap(memnite)));
        assert_eq!(floating(&g), (0, 1));
        assert_eq!(g.pending, Pending::Priority(0), "a mana ability");
        assert!(!castable(&g, "Llanowar Elves") && !castable(&g, "Sol Ring"));
        assert!(castable(&g, "Opt") && castable(&g, "Faithless Looting"));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!((g.players[q].life, floating(&g)), (37, (0, 0)));
    }
}

#[test]
fn galazeths_grant_needs_an_untapped_artifact_that_isnt_summoning_sick() {
    let mut g = bare(2);
    put(&mut g, 0, "Galazeth Prismari");
    let ring = put(&mut g, 0, "Sol Ring");
    let memnite = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(memnite));
    settle(&mut g);
    let tap = |id| Action::Activate(id, bolt_core::W4C_PAY2_ARTIFACT_MANA);
    assert!(!can(&g, tap(memnite)), "it came this turn");
    // Its own {T}: Add {C}{C} is still there.
    assert!(can(&g, tap(ring)) && castable(&g, "Mind Stone"));
    act(&mut g, tap(ring));
    assert!(!castable(&g, "Mind Stone"));
}

#[test]
fn galazeth_enters_with_a_treasure() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Galazeth Prismari");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1);
    assert!(can(&g, Action::Activate(t[0], bolt_core::W4C_PAY2_ARTIFACT_MANA)));
}

/// Narset under seat 0's control with this much loyalty.
fn narset(g: &mut Game, loyalty: i32) -> ObjId {
    let x = put(g, 0, "Narset of the Ancient Way");
    g.objects[x.0 as usize].loyalty = loyalty;
    x
}

#[test]
fn narset_adds_a_chosen_color_for_noncreature_spells() {
    for n in [2, 4] {
        let mut g = bare(n);
        let x = narset(&mut g, 4);
        act(&mut g, Action::Loyalty(x, 0));
        while matches!(g.pending, Pending::Priority(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(
            g.legal_actions(),
            vec![Action::Mode(0), Action::Mode(1), Action::Mode(3)],
            "{{U}}, {{R}}, or {{W}}"
        );
        act(&mut g, Action::Mode(3));
        assert_eq!((g.players[0].life, floating(&g)), (42, (0, 1)));
        assert_eq!(g.obj(x).loyalty, 5);
        assert!(castable(&g, "Lightning Bolt") && castable(&g, "Sol Ring"));
        assert!(!castable(&g, "Opt"), "red was chosen");
        let mut h = bare(n);
        put(&mut h, 0, "Forest");
        let y = narset(&mut h, 4);
        act(&mut h, Action::Loyalty(y, 0));
        run(&mut h, first);
        assert!(!castable(&h, "Grizzly Bears"), "a creature spell");
    }
}

#[test]
fn narset_discards_for_damage() {
    for n in [2, 4] {
        for (card, damage) in [("Colossal Dreadmaw", Some(6)), ("Forest", None)] {
            let mut g = bare(n);
            let x = narset(&mut g, 4);
            let angel = put(&mut g, far(n), "Colossal Dreadmaw");
            let c = hand(&mut g, 0, card);
            act(&mut g, Action::Loyalty(x, 1));
            let mut asked = 0;
            run(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Discard(c)) {
                    assert!(l.contains(&Action::No), "you may");
                    return Action::Discard(c);
                }
                asked += 1;
                assert!(!l.iter().any(|a| matches!(a, Action::Target(Target::Player(_)))));
                Action::Target(Target::Object(angel))
            });
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert_eq!((g.obj(x).loyalty, asked), (2, damage.map_or(0, |_| 1)), "{card}");
            assert_eq!(g.obj(angel).zone == Zone::Graveyard, damage.is_some(), "{card}");
        }
    }
}

#[test]
fn narset_may_keep_her_card() {
    let mut g = bare(2);
    let x = narset(&mut g, 4);
    put(&mut g, 1, "Grizzly Bears");
    hand(&mut g, 0, "Colossal Dreadmaw");
    let before = cards(&g, 0);
    act(&mut g, Action::Loyalty(x, 1));
    run(&mut g, no_or_first);
    assert_eq!(cards(&g, 0), before + 1);
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

#[test]
fn narsets_emblem_shoots_for_each_noncreature_spell() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let x = narset(&mut g, 6);
        act(&mut g, Action::Loyalty(x, 2));
        settle(&mut g);
        assert_ne!(g.obj(x).zone, Zone::Battlefield);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].life, 40, "a creature spell");
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(ring));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].life, 38);
    }
}

// ---------------------------------------------------------------- mana with a rider

#[test]
fn biophagus_mana_gives_a_creature_a_counter() {
    for n in [2, 4] {
        let mut g = bare(n);
        let b = put(&mut g, 0, "Biophagus");
        act(&mut g, Action::Activate(b, 0));
        assert!(g.obj(b).tapped);
        assert_eq!(floating(&g), (0, 1));
        let elves = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(elves));
        settle(&mut g);
        assert_eq!((g.obj(elves).counters, pt(&g, elves)), (1, (2, 2)));
        // Another creature, paid for otherwise.
        put(&mut g, 0, "Forest");
        let mystic = hand(&mut g, 0, "Elvish Mystic");
        act(&mut g, Action::Cast(mystic));
        settle(&mut g);
        assert_eq!(g.obj(mystic).counters, 0);
    }
}

#[test]
fn biophagus_mana_pays_for_anything_and_two_give_two_counters() {
    let mut g = bare(2);
    let b = put(&mut g, 0, "Biophagus");
    act(&mut g, Action::Activate(b, 0));
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!((g.obj(ring).zone, g.obj(ring).counters), (Zone::Battlefield, 0));
    let mut g = bare(2);
    for _ in 0..2 {
        let b = put(&mut g, 0, "Biophagus");
        act(&mut g, Action::Activate(b, 0));
    }
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 2, "one for each Biophagus' mana");
}

// ---------------------------------------------------------------- mana that stays

#[test]
fn photon_adds_the_damage_in_one_color_until_end_of_turn() {
    for n in [2, 4] {
        let mut g = bare(n);
        let photon = put(&mut g, 0, "Photon, Mighty Marvel");
        let mut asked = 0;
        attack(&mut g, &[(photon, far(n))], |g| {
            asked += 1;
            assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
            Action::Mode(4)
        });
        assert_eq!((asked, g.step, g.players[far(n)].life), (1, Step::Main2, 38));
        assert_eq!(floating(&g), (2, 0));
        assert!(castable(&g, "Grizzly Bears") && !castable(&g, "Divination"));
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(floating(&g), (2, 0));
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(floating(&g), (0, 0));
    }
}

#[test]
fn tanuki_adds_green_for_its_own_power() {
    for n in [2, 4] {
        let mut g = bare(n);
        let t = put(&mut g, 0, "Tanuki Transplanter");
        attack(&mut g, &[(t, far(n))], first);
        assert_eq!(floating(&g), (2, 0));
        assert!(castable(&g, "Grizzly Bears"));
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(floating(&g), (0, 0));
    }
}

#[test]
fn tanuki_adds_green_for_the_equipped_creatures_power() {
    for n in [2, 4] {
        let mut g = bare(n);
        for _ in 0..3 {
            put(&mut g, 0, "Plains");
        }
        let t = put(&mut g, 0, "Tanuki Transplanter");
        let big = put(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Activate(t, 0));
        run(&mut g, pick(vec![Target::Object(big)]));
        assert!(!g.types_of(t).creature, "attached, it isn't a creature");
        attack(&mut g, &[(big, far(n))], first);
        assert_eq!(floating(&g), (6, 0), "the creature's power, once");
        assert_eq!(g.players[far(n)].life, 34);
    }
}

#[test]
fn branch_of_vitu_ghazi_is_cast_face_down_and_turns_into_a_land() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let mut plains = Vec::new();
        for _ in 0..2 {
            plains.push(put(&mut g, 0, "Plains"));
        }
        let c = hand(&mut g, 0, "Branch of Vitu-Ghazi");
        assert!(can(&g, Action::PlayLand(c)));
        assert!(!can(&g, Action::CastAlternative(c)), "{{3}}");
        for _ in 0..4 {
            put(&mut g, 0, "Plains");
        }
        act(&mut g, Action::CastAlternative(c));
        assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Stack);
        settle(&mut g);
        assert!(g.obj(c).face_down && g.types_of(c).creature && !g.types_of(c).land);
        assert_eq!((pt(&g, c), g.players[0].lands_played), ((2, 2), 0));
        act(&mut g, Action::Activate(c, 0));
        assert!(!g.obj(c).face_down && g.types_of(c).land && !g.types_of(c).creature);
        run(&mut g, |g| {
            assert_eq!(g.legal_actions().len(), 5);
            Action::Mode(1)
        });
        assert_eq!(floating(&g), (2, 0));
        assert!(castable(&g, "Think Twice"));
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(floating(&g), (2, 0));
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(floating(&g), (0, 0));
    }
}

#[test]
fn branch_of_vitu_ghazi_isnt_cast_at_instant_speed() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Branch of Vitu-Ghazi");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::CastAlternative(c)));
}

// ---------------------------------------------------------------- payments on resolution

/// Seat 0 with Mortarion and Lord of the Forsaken, having paid `life` life, at Mortarion's question
/// (or past the end step).
fn mortarion(n: usize, life: i32, lands: usize) -> Game {
    let mut g = bare(n);
    put(&mut g, 0, "Mortarion, Daemon Primarch");
    for _ in 0..lands {
        put(&mut g, 0, "Swamp");
    }
    let lord = put(&mut g, 0, "Lord of the Forsaken");
    for _ in 0..life {
        act(&mut g, Action::Activate(lord, 1));
    }
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)) || g.turn == 4);
    g
}

#[test]
fn mortarion_pays_up_to_the_life_lost() {
    for n in [2, 4] {
        let mut g = mortarion(n, 3, 5);
        assert_eq!((g.step, g.pending), (Step::End, Pending::Decide(0)));
        assert_eq!(g.legal_actions(), (0..=3).map(Action::Amount).collect::<Vec<_>>());
        let (mut h, mut none) = (g.clone(), g.clone());
        act(&mut g, Action::Amount(3));
        let made = tokens(&g, 0, "Astartes Warrior");
        assert_eq!(made.len(), 3);
        assert_eq!(pt(&g, made[0]), (2, 2));
        assert!(g.keywords(made[0]).has(Keywords::MENACE));
        let swamps = |g: &Game| named(g, 0, "Swamp").iter().filter(|&&x| g.obj(x).tapped).count();
        assert_eq!(swamps(&g), 3);
        act(&mut h, Action::Amount(1));
        assert_eq!((tokens(&h, 0, "Astartes Warrior").len(), swamps(&h)), (1, 1));
        act(&mut none, Action::Amount(0));
        assert_eq!(
            (tokens(&none, 0, "Astartes Warrior").len(), swamps(&none)),
            (0, 0)
        );
    }
}

#[test]
fn mortarion_pays_no_more_than_the_mana_and_asks_nothing_without_life_lost() {
    let g = mortarion(4, 5, 2);
    assert_eq!(g.legal_actions(), (0..=2).map(Action::Amount).collect::<Vec<_>>());
    assert_eq!(mortarion(4, 0, 5).turn, 4, "no life lost");
    assert_eq!(mortarion(2, 2, 0).turn, 4, "no mana");
}

// ---------------------------------------------------------------- morph with {X}

#[test]
fn bane_of_the_living_shrinks_every_creature_by_the_x_paid() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = game_with(n, 0);
        for _ in 0..7 {
            put(&mut g, 0, "Swamp");
        }
        let bane = face_down(&mut g, 0, "Bane of the Living");
        let (bears, big) = (
            put(&mut g, q, "Grizzly Bears"),
            put(&mut g, q, "Colossal Dreadmaw"),
        );
        // Four Swamps are left: {X}{B}{B} with X up to 2.
        assert!(!can(&g, Action::Activate(bane, 0)));
        let offered: Vec<Action> = (0..=3).map(|x| for_x(bane, x)).filter(|&a| can(&g, a)).collect();
        assert_eq!(offered, vec![for_x(bane, 0), for_x(bane, 1), for_x(bane, 2)]);
        let mut h = g.clone();
        act(&mut g, for_x(bane, 2));
        assert!(!g.obj(bane).face_down);
        assert_eq!(pt(&g, bane), (4, 3), "the trigger is on the stack");
        settle(&mut g);
        assert_eq!(pt(&g, bane), (2, 1));
        assert_eq!((g.obj(bears).zone, pt(&g, big)), (Zone::Graveyard, (4, 4)));
        advance(&mut g, |g| g.turn == 4);
        assert_eq!((pt(&g, bane), pt(&g, big)), ((4, 3), (6, 6)));
        act(&mut h, for_x(bane, 0));
        settle(&mut h);
        assert_eq!((pt(&h, bane), pt(&h, bears)), ((4, 3), (2, 2)));
    }
}

#[test]
fn a_manifested_bane_turns_up_for_either_cost() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scroll of Fate");
    let bane = hand(&mut g, 0, "Bane of the Living");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, choose(vec![Action::Pick(bane)]));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let morph = |x| Action::ActivateX {
        id: bane,
        n: 1,
        victim: None,
        x,
    };
    assert!(
        can(&g, for_x(bane, 0)) && !can(&g, for_x(bane, 1)),
        "{{2}}{{B}}{{B}}"
    );
    assert!(can(&g, morph(0)) && can(&g, morph(2)));
    let mut h = g.clone();
    act(&mut g, for_x(bane, 0));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (2, 2), "X is 0 (CR 107.3)");
    act(&mut h, morph(2));
    settle(&mut h);
    assert_eq!(h.obj(bears).zone, Zone::Graveyard);
}

/// `bare(n)` with `k` of a land for seat 0. The hands go to the bottom of the libraries, so nobody
/// discards at the end of a turn.
fn with_lands(n: usize, k: usize, land: &str) -> Game {
    let mut g = bare(n);
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    for _ in 0..k {
        put(&mut g, 0, land);
    }
    g
}

fn untapped(g: &Game, p: usize, name: &str) -> usize {
    named(g, p, name).iter().filter(|&&x| !g.obj(x).tapped).count()
}

/// Passes (first answers, no attacks) until seat `p` has a decision to make.
fn until_asked(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::Decide(p));
}

fn x_for(id: ObjId, n: usize, x: u8) -> Action {
    Action::ActivateX {
        id,
        n,
        victim: None,
        x,
    }
}

// ---------------------------------------------------------------- red mana that stays

#[test]
fn leyline_tyrant_keeps_red_mana_only() {
    use bolt_core::{Color, ManaSource};
    for n in [2, 4] {
        let mut g = bare(n);
        put(&mut g, 0, "Leyline Tyrant");
        let float = |g: &mut Game| {
            for p in [0, far(n)] {
                for c in [Color::Red, Color::Red, Color::Green] {
                    g.players[p].pool.push(ManaSource::of(&[c]));
                }
            }
        };
        float(&mut g);
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(floating(&g), (2, 0));
        assert_eq!(g.players[far(n)].pool.len(), 0, "an opponent's");
        advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
        assert_eq!(floating(&g), (2, 0), "in the next turn too");
        assert!(castable(&g, "Lightning Bolt"));
        let mut without = bare(n);
        float(&mut without);
        advance(&mut without, |g| g.step == Step::BeginCombat);
        assert_eq!(floating(&without), (0, 0), "without the Tyrant");
    }
}

#[test]
fn leyline_tyrant_dies_and_shoots_for_the_red_mana_paid() {
    for n in [2, 4] {
        for (paid, lost) in [(3, 3), (0, 0)] {
            let q = far(n);
            let mut g = with_lands(n, 3, "Swamp");
            let tyrant = put(&mut g, 0, "Leyline Tyrant");
            let m = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(m));
            for _ in 0..4 {
                put(&mut g, 0, "Mountain");
            }
            let mut asked = false;
            run(&mut g, |g| {
                let l = g.legal_actions();
                if matches!(l[0], Action::Amount(_)) {
                    asked = true;
                    assert_eq!(l, (0..=4).map(Action::Amount).collect::<Vec<_>>());
                    return Action::Amount(paid);
                }
                if g.obj(tyrant).zone == Zone::Battlefield {
                    return Action::Target(obj(tyrant));
                }
                Action::Target(Target::Player(q))
            });
            assert!(asked);
            assert_eq!(untapped(&g, 0, "Mountain"), 4 - paid as usize);
            assert_eq!(g.players[q].life, 40 - lost);
        }
    }
}

// ---------------------------------------------------------------- mana in the next first main phase

#[test]
fn plasm_capture_counters_and_adds_the_mana_value_in_the_next_first_main_phase() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = game_n(n);
        turn_of(&mut g, 3 + q as u32, q);
        let c = hand(&mut g, q, "Colossal Dreadmaw");
        let plasm = hand(&mut g, 0, "Plasm Capture");
        act(&mut g, Action::Cast(c));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(plasm));
        run(&mut g, pick(obj_target(c)));
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        advance(&mut g, |g| g.turn == 3 + n as u32 && g.step == Step::Draw);
        assert_eq!(floating(&g), (0, 0));
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(floating(&g), (6, 0));
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(floating(&g), (0, 0), "once, and it isn't kept");
    }
}

#[test]
fn plasm_capture_in_your_own_main_phase_waits_a_turn_and_counts_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mind Spring"); // {X}{U}{U}
    let plasm = hand(&mut g, 0, "Plasm Capture");
    act(&mut g, Action::CastX(c, 3));
    act(&mut g, Action::Cast(plasm));
    run(&mut g, pick(obj_target(c)));
    assert_eq!((g.obj(c).zone, floating(&g)), (Zone::Graveyard, (0, 0)));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(floating(&g), (0, 0), "not the first main phase");
    turn_of(&mut g, 5, 0);
    assert_eq!(floating(&g), (5, 0));
}

// ---------------------------------------------------------------- costs with {X}

#[test]
fn elementalists_palette_makes_mana_for_costs_with_x() {
    for n in [2, 4] {
        let mut g = with_lands(n, 4, "Island");
        let palette = put(&mut g, 0, "Elementalist's Palette");
        let spring = hand(&mut g, 0, "Mind Spring");
        act(&mut g, Action::CastX(spring, 1));
        settle(&mut g);
        assert_eq!(g.obj(palette).kind_counters, 2);
        put(&mut g, 0, "Island"); // two or three are untapped, with the Palette's {T} or without
        g.objects[palette.0 as usize].tapped = false;
        act(&mut g, Action::Activate(palette, 0));
        assert_eq!(floating(&g), (0, 2));
        assert!(!castable(&g, "Hedron Archive"), "{{4}} has no {{X}}");
        let again = hand(&mut g, 0, "Mind Spring");
        let xs: Vec<u8> = (0..9).filter(|&x| can(&g, Action::CastX(again, x))).collect();
        assert!(xs.contains(&2), "{xs:?}");
        let before = cards(&g, 0);
        act(&mut g, Action::CastX(again, 2));
        settle(&mut g);
        assert_eq!((floating(&g), cards(&g, 0)), ((0, 0), before - 1 + 2));
        assert_eq!(g.obj(palette).kind_counters, 4);
        // A spell without {X} adds none.
        let mut h = with_lands(n, 1, "Island");
        let p = put(&mut h, 0, "Elementalist's Palette");
        let opt = hand(&mut h, 0, "Opt");
        act(&mut h, Action::Cast(opt));
        settle(&mut h);
        assert_eq!(h.obj(p).kind_counters, 0);
    }
}

// ---------------------------------------------------------------- Forger's Foundry

/// Seat 0 with a Foundry and six Islands casts Mind Spring with this X, one {U} of it the Foundry's.
fn forged(n: usize, x: u8) -> (Game, ObjId, ObjId) {
    let mut g = with_lands(n, 6, "Island");
    let foundry = put(&mut g, 0, "Forger's Foundry");
    act(&mut g, Action::Activate(foundry, 0));
    assert_eq!(floating(&g), (0, 1));
    let c = hand(&mut g, 0, "Mind Spring");
    act(&mut g, Action::CastX(c, x));
    assert_eq!(floating(&g), (0, 0));
    (g, foundry, c)
}

#[test]
fn forgers_foundry_exiles_small_spells_and_casts_them_free() {
    for n in [2, 4] {
        let (mut g, foundry, c) = forged(n, 1);
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
            assert_eq!(cards(g, 0), 1, "asked once the card is drawn");
            Action::Yes
        });
        assert_eq!((asked, g.obj(c).zone), (1, Zone::Exile));
        assert_eq!(g.pending, Pending::Priority(0));
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Activate(foundry, 1));
        assert_eq!(untapped(&g, 0, "Island"), 1);
        while !matches!(g.pending, Pending::FreeCast(_)) {
            act(&mut g, Action::PassPriority);
        }
        let free = g.legal_actions();
        assert!(
            free.iter()
                .any(|&a| a == Action::Cast(c) || a == Action::CastX(c, 0)),
            "{free:?}"
        );
    }
}

#[test]
fn forgers_foundry_leaves_the_spell_or_asks_nothing() {
    let (mut g, _, c) = forged(2, 1);
    run(&mut g, |_| Action::No);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    // Mana value 4: no trigger at all.
    let (mut g, _, c) = forged(4, 2);
    assert_eq!(g.items.len(), 1);
    run(&mut g, |g| panic!("{:?}", g.decision));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

// ---------------------------------------------------------------- payments on resolution, again

#[test]
fn shadow_throws_a_permanent_for_its_mana_value() {
    for n in [2, 4] {
        let q = far(n);
        for sacrifice in [true, false] {
            let mut g = with_lands(n, 1, "Swamp");
            let shadow = put(&mut g, 0, "Shadow, Mysterious Assassin");
            let archive = put(&mut g, 0, "Hedron Archive");
            let before = cards(&g, 0);
            attack(&mut g, &[(shadow, q)], |g| {
                assert_eq!(g.legal_actions(), vec![Action::Pick(archive), Action::No]);
                if sacrifice {
                    Action::Pick(archive)
                } else {
                    Action::No
                }
            });
            let lost = if sacrifice { 4 } else { 0 };
            for p in 1..n {
                assert_eq!(g.players[p].life, 40 - lost - if p == q { 3 } else { 0 });
            }
            assert_eq!(g.players[0].life, 40);
            assert_eq!(cards(&g, 0), before + if sacrifice { 2 } else { 0 });
            assert_eq!(g.obj(archive).zone == Zone::Graveyard, sacrifice);
        }
    }
}

#[test]
fn shadow_with_nothing_to_sacrifice_does_nothing() {
    let mut g = with_lands(4, 1, "Swamp");
    let shadow = put(&mut g, 0, "Shadow, Mysterious Assassin");
    let before = cards(&g, 0);
    attack(&mut g, &[(shadow, 2)], |g| panic!("{:?}", g.decision));
    assert_eq!((cards(&g, 0), g.players[1].life), (before, 40));
}

#[test]
fn tivash_pays_the_life_gained_for_a_demon() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = bare(n);
            let tivash = put(&mut g, 0, "Tivash, Gloom Summoner");
            attack(&mut g, &[(tivash, far(n))], first); // lifelink, 4
            assert_eq!(g.players[0].life, 44);
            until_asked(&mut g, 0);
            assert_eq!(g.step, Step::End);
            act(&mut g, if yes { Action::Yes } else { Action::No });
            let demons = tokens(&g, 0, "Demon");
            assert_eq!(
                (demons.len(), g.players[0].life),
                if yes { (1, 40) } else { (0, 44) }
            );
            if yes {
                assert_eq!(pt(&g, demons[0]), (4, 4));
                assert!(g.keywords(demons[0]).has(Keywords::FLYING));
            }
        }
        let mut g = bare(n);
        put(&mut g, 0, "Tivash, Gloom Summoner");
        advance(&mut g, |g| {
            assert!(!matches!(g.pending, Pending::Decide(_)), "no life gained");
            g.turn == 4
        });
    }
}

#[test]
fn phyrexian_processor_makes_minions_of_the_life_paid() {
    for n in [2, 4] {
        for x in [7, 0] {
            let mut g = with_lands(n, 8, "Plains");
            let c = hand(&mut g, 0, "Phyrexian Processor");
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                assert_eq!(g.obj(c).zone, Zone::Battlefield, "as it enters");
                assert_eq!(
                    g.legal_actions(),
                    (0..=40).map(Action::Amount).collect::<Vec<_>>()
                );
                Action::Amount(x)
            });
            assert_eq!(g.pending, Pending::Priority(0));
            assert_eq!(g.players[0].life, 40 - i32::from(x));
            act(&mut g, Action::Activate(c, 0));
            run(&mut g, |g| panic!("{:?}", g.decision));
            let made = tokens(&g, 0, "Phyrexian Minion");
            if x == 0 {
                assert!(made.is_empty(), "a 0/0 dies");
            } else {
                assert_eq!((made.len(), pt(&g, made[0])), (1, (7, 7)));
                assert!(g.colors_of(made[0])[2]);
            }
        }
    }
}

// ---------------------------------------------------------------- cumulative upkeep

#[test]
fn jotun_grunt_eats_two_cards_of_one_graveyard() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = with_lands(n, 0, "Plains");
        let grunt = put(&mut g, 0, "Jötun Grunt");
        graveyard(&mut g, 0, "Opt"); // alone: no pair
        let theirs = [
            graveyard(&mut g, q, "Opt"),
            graveyard(&mut g, q, "Grizzly Bears"),
            graveyard(&mut g, q, "Mind Stone"),
        ];
        until_asked(&mut g, 0);
        assert_eq!((g.turn, g.step), (3 + n as u32, Step::Upkeep));
        let mut no = g.clone();
        act(&mut no, Action::No);
        assert_eq!(no.obj(grunt).zone, Zone::Graveyard);
        assert_eq!(no.players[q].graveyard.len(), 3);
        act(&mut g, Action::Yes);
        assert_eq!(g.legal_actions(), theirs.map(Action::Pick).to_vec());
        act(&mut g, Action::Pick(theirs[0]));
        assert_eq!(
            g.legal_actions(),
            vec![Action::Pick(theirs[1]), Action::Pick(theirs[2])]
        );
        act(&mut g, Action::Pick(theirs[2]));
        assert_eq!(g.pending, Pending::Decide(q), "the owner arranges them");
        act(&mut g, first(&g.clone()));
        assert_eq!(g.obj(grunt).zone, Zone::Battlefield);
        assert_eq!(g.players[q].graveyard, vec![theirs[1]]);
        let mut bottom = g.players[q].library[..2].to_vec();
        bottom.sort();
        assert_eq!(bottom, vec![theirs[0], theirs[2]]);
        // Two age counters next time, and no pair left.
        advance(&mut g, |g| {
            assert!(!matches!(g.pending, Pending::Decide(0)), "it can't be paid");
            g.turn == 3 + 2 * n as u32 && g.step == Step::Main1
        });
        assert_eq!(g.obj(grunt).zone, Zone::Graveyard);
    }
}

// ---------------------------------------------------------------- Fugitive of the Judoon

#[test]
fn fugitive_of_the_judoon_trades_a_human_and_an_artifact_for_a_doctor() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = with_lands(n, 5, "Forest");
            let doctor = on_top(&mut g, 0, "The Tenth Doctor");
            on_top(&mut g, 0, "Forest");
            on_top(&mut g, 0, "Forest"); // the two draws
            let c = hand(&mut g, 0, "Fugitive of the Judoon");
            act(&mut g, Action::Cast(c));
            settle(&mut g);
            let human = tokens(&g, 0, "Human")[0];
            let rhino = tokens(&g, 0, "Alien Rhino")[0];
            assert_eq!((pt(&g, human), pt(&g, rhino)), ((1, 1), (4, 4)));
            turn_of(&mut g, 3 + n as u32, 0);
            let clue = tokens(&g, 0, "Clue")[0];
            until_asked(&mut g, 0);
            assert_eq!(g.turn, 3 + 2 * n as u32);
            assert_eq!(g.legal_actions(), vec![Action::Pick(human), Action::No]);
            if yes {
                act(&mut g, Action::Pick(human));
                assert_eq!(g.legal_actions(), vec![Action::Pick(clue)]);
                act(&mut g, Action::Pick(clue));
                run(&mut g, choose(vec![Action::Pick(doctor)]));
            } else {
                act(&mut g, Action::No);
            }
            assert_eq!(g.obj(doctor).zone == Zone::Battlefield, yes);
            assert_eq!(tokens(&g, 0, "Human").is_empty(), yes);
            assert_eq!(tokens(&g, 0, "Clue").is_empty(), yes);
            advance(&mut g, |g| g.step == Step::Main1);
            assert_ne!(g.obj(c).zone, Zone::Battlefield, "the Saga is done");
        }
    }
}

// ---------------------------------------------------------------- unusual activation costs

#[test]
fn clay_golem_rolls_its_monstrosity_as_a_cost() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = with_lands(n, 12, "Plains");
        let golem = put(&mut g, 0, "Clay Golem");
        let theirs = put(&mut g, q, "Sol Ring");
        act(&mut g, Action::Activate(golem, 0));
        let x = g.items[0].x;
        assert!((1..=8).contains(&x), "rolled before it resolves");
        run(&mut g, pick(obj_target(theirs)));
        assert_eq!(g.obj(golem).counters, i32::from(x));
        assert_eq!(pt(&g, golem), (4 + i32::from(x), 4 + i32::from(x)));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        act(&mut g, Action::Activate(golem, 0));
        run(&mut g, |g| panic!("{:?}", g.decision));
        assert_eq!(g.obj(golem).counters, i32::from(x), "already monstrous");
        assert!(!can(&g, Action::Activate(golem, 0)), "{{6}}");
    }
}

#[test]
fn soul_foundry_copies_the_exiled_card_for_its_mana_value() {
    for n in [2, 4] {
        let mut g = with_lands(n, 6, "Plains");
        let c = hand(&mut g, 0, "Soul Foundry");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(c));
        let mut none = g.clone();
        run(&mut g, |g| {
            assert_eq!(g.legal_actions(), vec![Action::Pick(bears), Action::No]);
            Action::Pick(bears)
        });
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        let offered: Vec<u8> = (0..=9).filter(|&x| can(&g, x_for(c, 0, x))).collect();
        assert_eq!(offered, vec![2]);
        act(&mut g, x_for(c, 0, 2));
        assert!(g.obj(c).tapped && untapped(&g, 0, "Plains") == 0);
        settle(&mut g);
        let made = named(&g, 0, "Grizzly Bears");
        assert_eq!((made.len(), pt(&g, made[0])), (1, (2, 2)));
        assert!(g.is_token(made[0]) && g.obj(bears).zone == Zone::Exile);
        run(&mut none, |_| Action::No);
        assert!(!(0..=9).any(|x| can(&none, x_for(c, 0, x))), "nothing exiled");
    }
}

/// Seat 0 with Shelob and Swamps; its Murder has killed seat `q`'s Grizzly Bears.
fn shelobs_prey(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = with_lands(n, 7, "Swamp");
    let shelob = put(&mut g, 0, "Shelob, Dread Weaver");
    let bears = put(&mut g, far(n), "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(obj_target(bears)));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    (g, shelob, bears)
}

#[test]
fn shelob_takes_what_she_caught() {
    for n in [2, 4] {
        let (mut g, shelob, bears) = shelobs_prey(n);
        let offered: Vec<u8> = (0..=9).filter(|&x| can(&g, x_for(shelob, 1, x))).collect();
        assert_eq!(offered, vec![2], "X is its mana value");
        act(&mut g, x_for(shelob, 1, 2));
        assert_eq!(object_targets(&g), vec![bears]);
        settle_on(&mut g, bears);
        let o = g.obj(bears);
        assert_eq!((o.zone, o.controller, o.tapped), (Zone::Battlefield, 0, true));
        assert!(!can(&g, x_for(shelob, 1, 2)));
    }
}

fn settle_on(g: &mut Game, x: ObjId) {
    run(g, pick(obj_target(x)));
}

#[test]
fn shelob_eats_what_she_caught() {
    for n in [2, 4] {
        let (mut g, shelob, bears) = shelobs_prey(n);
        let before = cards(&g, 0);
        act(&mut g, Action::ActivateWith(shelob, 0, bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "a cost");
        assert!(g.players[far(n)].graveyard.contains(&bears), "its owner's");
        settle(&mut g);
        assert_eq!((g.obj(shelob).counters, cards(&g, 0)), (2, before + 1));
        assert!(!can(&g, Action::ActivateWith(shelob, 0, bears)));
    }
}

#[test]
fn shelob_leaves_your_own_creatures_and_tokens() {
    let mut g = with_lands(4, 6, "Swamp");
    put(&mut g, 0, "Shelob, Dread Weaver");
    let mine = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, mine);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.objects[theirs.0 as usize].copy_token = true;
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(theirs)));
    while !g.items.is_empty() {
        assert_eq!(g.items[0].source, m, "no trigger for a token");
        assert_eq!(g.items.len(), 1);
        act(&mut g, Action::PassPriority);
    }
}

// ---------------------------------------------------------------- morph costs that aren't mana

#[test]
fn fathom_seer_returns_two_islands_to_turn_up() {
    for n in [2, 4] {
        let mut g = with_lands(n, 3, "Plains");
        let seer = face_down(&mut g, 0, "Fathom Seer");
        let a = put(&mut g, 0, "Island");
        put(&mut g, far(n), "Island");
        assert!(!can(&g, Action::Activate(seer, 0)), "one Island of yours");
        let b = put(&mut g, 0, "Island");
        let c = put(&mut g, 0, "Island");
        g.objects[b.0 as usize].tapped = true; // it can still be returned
        let before = cards(&g, 0);
        act(&mut g, Action::Activate(seer, 0));
        assert!(g.obj(seer).face_down);
        assert_eq!(g.legal_actions(), [a, b, c].map(Action::Pick).to_vec());
        act(&mut g, Action::Pick(b));
        assert_eq!(g.legal_actions(), [a, c].map(Action::Pick).to_vec());
        act(&mut g, Action::Pick(c));
        assert!(!g.obj(seer).face_down);
        assert_eq!(cards(&g, 0), before + 2, "a special action");
        settle(&mut g);
        assert_eq!((cards(&g, 0), pt(&g, seer)), (before + 4, (1, 3)));
        assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Battlefield, Zone::Hand));
    }
}

#[test]
fn gift_of_doom_turns_up_and_attaches() {
    for n in [2, 4] {
        let mut g = with_lands(n, 3, "Swamp");
        let c = hand(&mut g, 0, "Gift of Doom");
        assert!(!can(&g, Action::Cast(c)), "{{4}}{{B}}");
        act(&mut g, Action::CastAlternative(c)); // with no creature anywhere
        settle(&mut g);
        assert!(g.obj(c).face_down && g.types_of(c).creature);
        assert!(!can(&g, Action::Activate(c, 0)), "another creature");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(n), "Colossal Dreadmaw");
        act(&mut g, Action::Activate(c, 0));
        assert_eq!(g.legal_actions(), vec![Action::Pick(bears)]);
        act(&mut g, Action::Pick(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert!(!g.obj(c).face_down);
        assert_eq!(g.legal_actions(), vec![Action::Pick(theirs), Action::No]);
        let mut no = g.clone();
        act(&mut g, Action::Pick(theirs));
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(theirs));
        let k = g.keywords(theirs);
        assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::INDESTRUCTIBLE));
        assert!(!g.types_of(c).creature);
        act(&mut no, Action::No);
        assert_eq!(no.obj(c).zone, Zone::Graveyard, "an Aura attached to nothing");
    }
}

#[test]
fn gift_of_doom_is_also_an_ordinary_aura() {
    let mut g = with_lands(4, 5, "Swamp");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gift of Doom");
    cast_with(&mut g, c, pick(obj_target(bears)));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(bears));
    assert!(g
        .keywords(bears)
        .has(Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE)));
}
