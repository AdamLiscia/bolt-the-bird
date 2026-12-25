//! Push 5 core, lane meta2: the pieces in bolt-core game/w5c_meta2.rs, tested on the cards that use
//! them (src/scripts/w5_meta2.rs), plus a guard that no other card does. Helpers from
//! handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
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
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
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

fn decide_now(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(_))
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn chalice(g: &mut Game, p: usize, counters: i32) -> ObjId {
    let c = put(g, p, "Chalice of the Void");
    g.objects[c.0 as usize].kind_counters = counters;
    c
}

// ---- the cast trigger (Chalice of the Void) ----

#[test]
fn chalice_trigger_counters_even_if_the_counters_change_before_it_resolves() {
    let mut g = game2();
    let c = chalice(&mut g, 0, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    g.objects[c.0 as usize].kind_counters = 2;
    settle(&mut g);
    assert_eq!(g.players[1].life, 40, "checked as it was cast");
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn chalice_trigger_reads_x_in_the_spells_mana_value() {
    let mut g = game2();
    chalice(&mut g, 0, 3);
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 1));
    settle(&mut g);
    assert_eq!(
        (g.obj(w).zone, g.players[0].energy),
        (Zone::Graveyard, 0),
        "X = 1: mana value 3, countered"
    );

    let mut g = game2();
    chalice(&mut g, 0, 2);
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 1));
    advance(&mut g, decide_now);
    assert_eq!(g.players[0].energy, 1, "mana value 3 isn't 2: it resolves");
}

#[test]
fn chalice_trigger_at_zero_counters_counters_mana_value_zero_only() {
    let mut g = game2();
    chalice(&mut g, 1, 0);
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, first);
    assert_eq!(
        g.obj(o).zone,
        Zone::Graveyard,
        "an opponent's Chalice counters it"
    );
    let e = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e, first);
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
}

// ---- the opening-hand reveal (Devourer of Destiny) ----

fn opening(deck: usize) -> Game {
    let plains = vec![cid("Plains"); deck];
    let mut g = Game::new(set("CMD").unwrap().defs.clone(), [&plains, &plains], 7, 0);
    g.auto_pass = false;
    g
}

#[test]
fn opening_hand_reveals_are_asked_in_turn_order_around_gemstone_caverns() {
    let mut g = opening(60);
    g.add_card(1, cid("Gemstone Caverns"), Zone::Hand);
    let d1 = g.add_card(1, cid("Devourer of Destiny"), Zone::Hand);
    let d0 = g.add_card(0, cid("Devourer of Destiny"), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    let asked = |g: &Game| match &g.decision {
        Some(Decision::LpPbAsk { source, .. }) => format!("reveal {source:?}"),
        Some(Decision::GemstoneCaverns { .. }) => "caverns".to_string(),
        d => format!("{d:?}"),
    };
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(0), format!("reveal {d0:?}")),
        "the starting player first"
    );
    act(&mut g, Action::No);
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(1), format!("reveal {d1:?}"))
    );
    act(&mut g, Action::No);
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(1), "caverns".to_string())
    );
    act(&mut g, Action::No);
    assert_eq!((g.turn, g.active), (1, 0), "then the first turn");
}

#[test]
fn opening_hand_look_takes_what_is_left_of_a_short_library() {
    let mut g = opening(9);
    g.add_card(0, cid("Devourer of Destiny"), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Yes);
    advance(&mut g, decide_now);
    assert_eq!(picks(&g).len(), 2, "two cards left");
    act(&mut g, Action::No);
    assert!(g.players[0].library.is_empty(), "none kept: both exiled");
}

#[test]
fn opening_hand_reveal_triggers_at_the_non_starting_players_first_upkeep() {
    let mut g = opening(60);
    g.add_card(1, cid("Devourer of Destiny"), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Yes);
    advance(&mut g, decide_now);
    assert_eq!(
        (g.turn, g.active, g.step, g.pending),
        (2, 1, Step::Upkeep, Pending::Decide(1))
    );
}

// ---- Birthing Ritual's look ----

#[test]
fn birthing_look_cap_is_one_plus_the_sacrificed_mana_value_among_the_top_seven() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    let thopter = put(&mut g, 0, "Ornithopter");
    let hoof = put(&mut g, 0, "Craterhoof Behemoth");
    let deep = top(&mut g, 0, "Llanowar Elves");
    for _ in 0..5 {
        top(&mut g, 0, "Plains");
    }
    let bears = top(&mut g, 0, "Grizzly Bears");
    let elves = top(&mut g, 0, "Elvish Mystic");
    advance(&mut g, decide_now);
    assert_eq!(picks(&g), vec![thopter, hoof]);
    act(&mut g, Action::Pick(thopter));
    assert_eq!(
        picks(&g),
        vec![elves],
        "mana value 1 or less, and only the top seven"
    );
    act(&mut g, Action::No);
    assert_eq!(
        g.players[0].library.last(),
        Some(&deep),
        "the seven went to the bottom"
    );
    assert_eq!(g.obj(bears).zone, Zone::Library);
}

#[test]
fn birthing_look_with_nothing_to_put_asks_once() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    let hoof = put(&mut g, 0, "Craterhoof Behemoth");
    advance(&mut g, decide_now);
    act(&mut g, Action::Pick(hoof));
    assert!(!decide_now(&g), "no creature card among them: no second question");
    assert_eq!(g.obj(hoof).zone, Zone::Graveyard);
}

// ---- the Pick (Overlord of the Balemurk) ----

#[test]
fn non_avatar_pick_excludes_changelings_and_avatars() {
    let mut g = game2();
    let entity = graveyard(&mut g, 0, "Mirror Entity");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ugin = graveyard(&mut g, 0, "Ugin, the Ineffable");
    let o = hand(&mut g, 0, "Overlord of the Balemurk");
    act(&mut g, Action::Cast(o));
    advance(&mut g, decide_now);
    assert!(g.types_of(o).creature, "cast for its mana cost");
    assert_eq!(picks(&g), vec![bears, ugin], "not the changeling {entity:?}");
}

// ---- Wrath of the Skies' destroy ----

#[test]
fn energy_paid_wrath_destroys_on_every_side_and_spares_lands_and_planeswalkers() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let far = put(&mut g, 2, "Grizzly Bears");
    let ugin = put(&mut g, 3, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 6));
    advance(&mut g, decide_now);
    act(&mut g, Action::Mode(6));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(far).zone, Zone::Graveyard, "a non-adjacent opponent's too");
    assert_eq!(g.obj(ugin).zone, Zone::Battlefield, "not a planeswalker");
    assert_eq!(g.players[0].energy, 0);
}

// ---- review fixes: mana value, determinize, pregame ----

const FABLE: &str = "Fable of the Mirror-Breaker // Reflection of Kiki-Jiki";

/// A transformed Fable (Reflection of Kiki-Jiki: its front face's mana value 3, CR 712.8e).
fn flipped_fable(g: &mut Game, p: usize) -> ObjId {
    let f = put(g, p, FABLE);
    g.objects[f.0 as usize].transformed = true;
    assert!(g.types_of(f).creature, "the back face, a creature");
    f
}

#[test]
fn transformed_permanent_survives_a_wrath_paid_below_its_front_mana_value() {
    let mut g = game2();
    let f = flipped_fable(&mut g, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 2));
    advance(&mut g, decide_now);
    act(&mut g, Action::Mode(2));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "mana value 2");
    assert_eq!(g.obj(f).zone, Zone::Battlefield, "mana value 3, not 0");
}

#[test]
fn prismatic_ending_at_converge_one_cant_exile_a_flipped_fable() {
    let mut g = game2();
    let f = flipped_fable(&mut g, 1);
    let pe = hand(&mut g, 0, "Prismatic Ending");
    let l = g.legal_actions();
    let a = if l.contains(&Action::CastX(pe, 0)) {
        Action::CastX(pe, 0)
    } else {
        Action::Cast(pe)
    };
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Object(f)]));
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
}

#[test]
fn birthing_ritual_reads_a_transformed_sacrifices_front_mana_value() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    let f = flipped_fable(&mut g, 0);
    let hoof = top(&mut g, 0, "Craterhoof Behemoth");
    let elder = top(&mut g, 0, "Sakura-Tribe Elder");
    let bears = top(&mut g, 0, "Grizzly Bears");
    advance(&mut g, decide_now);
    act(&mut g, Action::Pick(f));
    let offered = picks(&g);
    assert!(
        offered.contains(&bears) && offered.contains(&elder),
        "up to 4: {offered:?}"
    );
    assert!(!offered.contains(&hoof));
}

#[test]
fn a_revealed_card_keeps_its_identity_in_search_and_its_trigger_runs() {
    let mut g = opening(60);
    let d = g.add_card(1, cid("Devourer of Destiny"), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Yes);
    for seed in 0..8 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.def_of(d).name, "Devourer of Destiny", "seed {seed}");
    }
    g.determinize(0, 3);
    advance(&mut g, decide_now);
    assert_eq!((g.turn, g.active, g.step), (2, 1, Step::Upkeep));
    assert_eq!(picks(&g).len(), 4, "the Devourer's look at four");
}

#[test]
fn birthing_rituals_looked_cards_keep_their_identity_for_the_looker() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    put(&mut g, 0, "Llanowar Elves");
    let bears = top(&mut g, 0, "Grizzly Bears");
    advance(&mut g, decide_now);
    for seed in 0..8 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.def_of(bears).name, "Grizzly Bears", "seed {seed}");
    }
}

#[test]
fn opening_hand_reveals_at_four_seats_go_in_turn_order_around_caverns() {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..4).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..4).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    let d0 = g.add_card(0, cid("Devourer of Destiny"), Zone::Hand);
    g.add_card(2, cid("Gemstone Caverns"), Zone::Hand);
    let d3 = g.add_card(3, cid("Devourer of Destiny"), Zone::Hand);
    while matches!(g.pending, Pending::Mulligan(_)) {
        act(&mut g, Action::Keep);
    }
    let asked = |g: &Game| match &g.decision {
        Some(Decision::LpPbAsk { source, .. }) => format!("reveal {source:?}"),
        Some(Decision::GemstoneCaverns { .. }) => "caverns".to_string(),
        d => format!("{d:?}"),
    };
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(0), format!("reveal {d0:?}"))
    );
    act(&mut g, Action::No);
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(2), "caverns".to_string()),
        "seat 2 before seat 3"
    );
    act(&mut g, Action::No);
    assert_eq!(
        (g.pending, asked(&g)),
        (Pending::Decide(3), format!("reveal {d3:?}"))
    );
    act(&mut g, Action::No);
    assert_eq!((g.turn, g.active), (1, 0));
}

#[test]
fn no_pregame_question_without_a_reveal_card() {
    let mut g = opening(60);
    g.add_card(0, cid("Chalice of the Void"), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    assert!(g.w5cm2.on, "the lane is on");
    assert!(!decide_now(&g), "no question");
    assert_eq!((g.turn, g.active), (1, 0));
}

// ---- guard ----

#[test]
fn only_w5_meta2_cards_use_the_lanes_pieces() {
    let names = bolt_cards::scripts::W5_META2_SCRIPTED;
    let mut users: Vec<String> = Vec::new();
    for d in set("CMD").unwrap().defs.iter() {
        let text = format!("{d:?}");
        let ext = |f: &bolt_core::CardDef| f.lp_pb.w5c_meta2 != bolt_core::W5cMeta2Ext::default();
        let uses = text.contains("LaneW5cMeta2(")
            || text.contains("W5cMeta2NonAvatarCreatureOrPlaneswalker")
            || ext(d)
            || d.back.as_deref().is_some_and(ext);
        if uses {
            users.push(d.name.to_string());
        }
    }
    for n in &users {
        assert!(names.contains(&n.as_str()), "{n} uses a lane meta2 piece");
    }
    users.sort();
    assert_eq!(
        users,
        vec![
            "Birthing Ritual",
            "Chalice of the Void",
            "Devourer of Destiny",
            "Enlightened Confidant",
            "Overlord of the Balemurk",
            "Phelia, Exuberant Shepherd",
            "Prismatic Ending",
            "Salt Vampire",
            "Splinter Twin",
            "Unholy Heat",
            "Wrath of the Skies",
        ],
        "every lane card uses a piece"
    );
}
