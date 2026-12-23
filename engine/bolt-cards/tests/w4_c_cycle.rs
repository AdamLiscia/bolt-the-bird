//! Push 4 core, lane cycle: cycling triggers, and which cards have a cycling ability. Scripts in
//! src/scripts/w4_c_cycle.rs, engine in bolt-core/src/game/w4c_cycle.rs. Helpers from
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![at(c)]));
}

// ----- Which cards have a cycling ability -----

/// Cards that are discarded from hand for an effect, but not to cycle them: channel (one that
/// draws, two that search or destroy), transmute, bloodrush.
const NOT_CYCLING: [&str; 5] = [
    "Boseiju, Who Endures",
    "Greater Tanuki",
    "Mnemonic Sphere",
    "Drift of Phantasms",
    "Rubblehulk",
];

#[test]
fn rooting_moloch_targets_cycling_and_typecycling_but_not_channel_or_transmute() {
    let mut g = multi(4);
    let cycling = [
        graveyard(&mut g, 0, "Tranquil Thicket"),
        graveyard(&mut g, 0, "Generous Ent"),
        graveyard(&mut g, 0, "Ash Barrens"),
    ];
    for name in NOT_CYCLING {
        graveyard(&mut g, 0, name);
    }
    graveyard(&mut g, 2, "Tranquil Thicket");
    let moloch = hand(&mut g, 0, "Rooting Moloch");
    let mut asked = false;
    cast_with(&mut g, moloch, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            asked = true;
            let mut offered = object_targets(g);
            offered.sort_by_key(|x| x.0);
            assert_eq!(offered, cycling, "only the cards with a cycling ability");
            return Action::Target(at(cycling[1]));
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(
        zone(&g, cycling[1]),
        Zone::Exile,
        "typecycling is cycling (CR 702.29e)"
    );
}

#[test]
fn abandoned_sarcophagus_leaves_channel_cards_alone() {
    let mut g = game2();
    put(&mut g, 0, "Abandoned Sarcophagus");
    let buried = graveyard(&mut g, 0, "Greater Tanuki");
    assert!(!g.legal_actions().contains(&Action::Cast(buried)));
    let tanuki = put(&mut g, 0, "Greater Tanuki");
    murder(&mut g, tanuki);
    assert_eq!(zone(&g, tanuki), Zone::Graveyard, "channel isn't cycling");
    let ent = put(&mut g, 0, "Generous Ent");
    murder(&mut g, ent);
    assert_eq!(zone(&g, ent), Zone::Exile, "it wasn't cycled");
}

/// How many cycling and typecycling abilities `text` prints, reminder text aside: "Cycling {2}",
/// "Cycling\u{2014}Pay 2 life.", "Basic landcycling {1}", "Mountaincycling {2}, forestcycling {2}". Not a
/// mention ("Whenever you cycle a card") or a grant ("Each land card in your hand has cycling {R}.").
fn printed_cycling(text: &str) -> usize {
    let mut plain = String::new();
    let mut depth = 0;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => plain.push(ch),
            _ => {}
        }
    }
    plain
        .lines()
        .flat_map(|line| line.split(", "))
        .filter(|ability| {
            let Some(cost) = ability.find(['{', '\u{2014}']) else {
                return false;
            };
            let name = ability[..cost].trim().to_lowercase();
            let word = name.strip_prefix("basic ").unwrap_or(&name);
            word.ends_with("cycling") && !word.contains(' ')
        })
        .count()
}

/// Cards whose printed cycling and `is_cycling` differ for a good reason: (name, reason).
const EXCEPTIONS: [(&str, &str); 0] = [];

/// `is_cycling` tells cycling from channel and the like by what the ability does and a few names, so
/// a new card could slip past it: every supported card is held against its rules text here.
#[test]
fn is_cycling_agrees_with_the_text_of_every_supported_card() {
    for (text, n) in [
        ("Cycling {2} ({2}, Discard this card: Draw a card.)", 1),
        (
            "Cycling\u{2014}Pay 2 life. (Pay 2 life, Discard this card: Draw a card.)",
            1,
        ),
        ("Flying\nBasic landcycling {1}{G}", 1),
        ("Mountaincycling {2}, forestcycling {2}", 2),
        ("Each land card in your hand has cycling {R}.\nCycling {2}", 1),
        ("Cycling abilities you activate cost {2} less to activate.", 0),
        ("Whenever you cycle a card, you may pay {1}.", 0),
        ("Channel \u{2014} {U}, Discard this card: Draw a card.", 0),
    ] {
        assert_eq!(printed_cycling(text), n, "{text}");
    }
    let counted = |d: &bolt_core::CardDef| {
        d.activated
            .iter()
            .filter(|a| bolt_core::W3cDAbilityCost::is_cycling(d, a))
            .count()
    };
    let mut wrong = vec![];
    let mut with_cycling = 0;
    for code in ["FDN", "TDM", "BLC", "CMD"] {
        let set = set(code).unwrap();
        for (k, o) in set.oracle.iter().enumerate() {
            let number = set.card_number(k);
            if !set.is_supported(number) || EXCEPTIONS.iter().any(|e| e.0 == o.name) {
                continue;
            }
            let text = |t: Option<&String>| t.map_or(0, |t| printed_cycling(t));
            let d = &set.defs[number];
            // The other half of an Omen or split card is part of the same card; a back face has its
            // own abilities.
            let front = text(o.oracle_text.as_ref())
                + o.omen.as_ref().map_or(0, |f| text(f.oracle_text.as_ref()))
                + o.split.as_ref().map_or(0, |f| text(f.oracle_text.as_ref()));
            let back = o.back.as_ref().map_or(0, |f| text(f.oracle_text.as_ref()));
            with_cycling += usize::from(front + back > 0);
            let faces = [
                ("", front, counted(d)),
                (" (back)", back, d.back.as_deref().map_or(0, counted)),
            ];
            for (face, printed, found) in faces {
                if printed != found {
                    wrong.push(format!(
                        "{code} {}{face}: {printed} printed, is_cycling finds {found}",
                        o.name
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "is_cycling is wrong for {} faces:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(with_cycling > 100, "only {with_cycling} cards with cycling read");
}

// ----- Cycling triggers -----

/// Activates `card`'s cycling ability (its only one from hand).
fn cycle(g: &mut Game, card: ObjId) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) if x == card))
        .expect("cycling");
    act(g, a);
    assert_ne!(zone(g, card), Zone::Hand, "discarded as the cost");
}

/// Passes to seat `q`, with nothing on the stack.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 10 && matches!(g.pending, Pending::Priority(_)));
        act(g, Action::PassPriority);
    }
}

/// Says yes to everything, at `target`.
fn yes_at(target: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Yes, Action::Target(target)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Says no to everything, at `target`.
fn no_at(target: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(target), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn token_count(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.is_token(x)).count()
}

#[test]
fn every_lane_card_is_supported() {
    for name in [
        "Astral Drift",
        "Lightning Rift",
        "Valiant Rescuer",
        "Savai Thundermane",
        "Yidaro, Wandering Monster",
        "Herald of the Forgotten",
        "Zenith Flare",
    ] {
        supported(name);
    }
}

#[test]
fn astral_drift_cycled_flickers_a_creature_before_the_draw() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let drift = hand(&mut g, 0, "Astral Drift");
    let held = g.players[0].hand.len();
    cycle(&mut g, drift);
    // The trigger resolves first, above the cycling ability (CR 702.29c).
    let mut drawn_when_asked = None;
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            drawn_when_asked = Some(g.players[0].hand.len());
        }
        yes_at(at(bears))(g)
    });
    assert_eq!(drawn_when_asked, Some(held - 1), "not drawn yet");
    assert_eq!(g.players[0].hand.len(), held);
    assert_eq!(zone(&g, bears), Zone::Exile);
    advance(&mut g, |g| {
        g.step == Step::End && zone(g, bears) == Zone::Battlefield
    });
    assert_eq!((g.turn, g.obj(bears).controller), (3, 2), "its owner's again");
}

#[test]
fn astral_drift_on_the_battlefield_sees_your_other_cards_only() {
    let mut g = multi(4);
    put(&mut g, 0, "Astral Drift");
    let bears = put(&mut g, 2, "Grizzly Bears");
    // You may decline.
    let card = hand(&mut g, 0, "Tranquil Thicket");
    cycle(&mut g, card);
    run(&mut g, no_at(at(bears)));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    // Another player's cycling isn't yours.
    let theirs = hand(&mut g, 1, "Tranquil Thicket");
    priority_to(&mut g, 1);
    cycle(&mut g, theirs);
    assert!(g.triggered.is_empty() && g.items.len() == 1);
    run(&mut g, yes_at(at(bears)));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    // Typecycling is cycling (CR 702.29e).
    let ent = hand(&mut g, 0, "Generous Ent");
    cycle(&mut g, ent);
    run(&mut g, yes_at(at(bears)));
    assert_eq!(zone(&g, bears), Zone::Exile);
}

#[test]
fn lightning_rift_sees_any_player_cycle_and_its_controller_pays() {
    let mut g = multi(4);
    put(&mut g, 0, "Lightning Rift");
    let theirs = hand(&mut g, 2, "Tranquil Thicket");
    priority_to(&mut g, 2);
    cycle(&mut g, theirs);
    let (lands, before) = (tapped_lands(&g, 0), life(&g));
    run(&mut g, yes_at(Target::Player(3)));
    assert_eq!(tapped_lands(&g, 0), lands + 1);
    let mut want = before.clone();
    want[3] -= 2;
    assert_eq!(life(&g), want);
    // Yours too; unpaid, nothing happens.
    let mine = hand(&mut g, 0, "Tranquil Thicket");
    cycle(&mut g, mine);
    let lands = tapped_lands(&g, 0);
    run(&mut g, no_at(Target::Player(3)));
    assert_eq!((life(&g), tapped_lands(&g, 0)), (want.clone(), lands));
    // Channel isn't cycling.
    let sphere = hand(&mut g, 0, "Mnemonic Sphere");
    cycle(&mut g, sphere);
    assert!(g.triggered.is_empty() && g.items.len() == 1);
    run(&mut g, yes_at(Target::Player(3)));
    assert_eq!(life(&g), want);
}

#[test]
fn valiant_rescuer_makes_one_soldier_each_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Valiant Rescuer");
    let theirs = hand(&mut g, 1, "Tranquil Thicket");
    priority_to(&mut g, 1);
    cycle(&mut g, theirs);
    settle(&mut g);
    assert_eq!(token_count(&g, 0), 0, "another player's cycling");
    for want in [1, 1] {
        let card = hand(&mut g, 0, "Tranquil Thicket");
        cycle(&mut g, card);
        settle(&mut g);
        assert_eq!(token_count(&g, 0), want, "only the first time");
    }
    // Each turn, another player's included.
    turn_of(&mut g, 4, 1);
    let card = hand(&mut g, 0, "Valiant Rescuer");
    priority_to(&mut g, 0);
    cycle(&mut g, card);
    settle(&mut g);
    assert_eq!(token_count(&g, 0), 2);
    let made = g.permanents(0).find(|&x| g.is_token(x)).unwrap();
    assert_eq!(pt(&g, made), (1, 1));
    assert!(g.has_subtype(made, "Human") && g.has_subtype(made, "Soldier"));
}

#[test]
fn valiant_rescuer_doesnt_see_itself_or_a_later_card() {
    let mut g = game2();
    let own = hand(&mut g, 0, "Valiant Rescuer");
    cycle(&mut g, own);
    settle(&mut g);
    assert_eq!(token_count(&g, 0), 0);
    // It arrives after this turn's first: the next one isn't the first time.
    put(&mut g, 0, "Valiant Rescuer");
    let card = hand(&mut g, 0, "Tranquil Thicket");
    cycle(&mut g, card);
    settle(&mut g);
    assert_eq!(token_count(&g, 0), 0);
}

#[test]
fn savai_thundermane_targets_once_you_have_paid() {
    let mut g = game2();
    put(&mut g, 0, "Savai Thundermane");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    let card = hand(&mut g, 0, "Tranquil Thicket");
    cycle(&mut g, card);
    run(&mut g, no_at(at(bears)));
    assert_eq!((zone(&g, bears), life(&g)), (Zone::Battlefield, before.clone()));
    let card = hand(&mut g, 0, "Tranquil Thicket");
    cycle(&mut g, card);
    let mut order = vec![];
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            order.push("pay");
        } else if matches!(g.pending, Pending::ChooseTarget(_)) {
            order.push("target");
        }
        yes_at(at(bears))(g)
    });
    assert_eq!(order, ["pay", "target"]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(life(&g), [before[0] + 2, before[1]]);
}

#[test]
fn yidaro_enters_on_your_fourth_cycling_of_that_name() {
    let mut g = multi(4);
    let name = "Yidaro, Wandering Monster";
    // Another player's doesn't count for you.
    let theirs = hand(&mut g, 1, name);
    priority_to(&mut g, 1);
    cycle(&mut g, theirs);
    settle(&mut g);
    for n in 1..=4 {
        let y = hand(&mut g, 0, name);
        cycle(&mut g, y);
        settle(&mut g);
        if n < 4 {
            // Shuffled in, and the draw comes after that.
            assert!(
                matches!(zone(&g, y), Zone::Library | Zone::Hand),
                "{n}: {:?}",
                zone(&g, y)
            );
        } else {
            assert_eq!((zone(&g, y), g.obj(y).controller), (Zone::Battlefield, 0));
        }
    }
}

/// Passes until only the cycling ability just activated is left of it: its trigger has resolved.
fn resolve_trigger(g: &mut Game) {
    assert_eq!(g.items.len(), 2, "the cycling ability and its trigger");
    while g.items.len() > 1 {
        act(g, Action::PassPriority);
    }
}

#[test]
fn yidaro_exiled_instead_still_shuffles_until_the_fourth_time() {
    let mut g = multi(4);
    put(&mut g, 2, "Rest in Peace");
    for n in 1..=4 {
        let y = hand(&mut g, 0, "Yidaro, Wandering Monster");
        cycle(&mut g, y);
        assert_eq!(zone(&g, y), Zone::Exile);
        let before = g.players[0].library.clone();
        resolve_trigger(&mut g);
        assert_eq!(zone(&g, y), Zone::Exile, "{n}: it stays there");
        let shuffled = g.players[0].library != before;
        assert_eq!(shuffled, n < 4, "{n}: the fourth time says \"instead\"");
        settle(&mut g);
    }
}

#[test]
fn an_older_yidaro_trigger_leaves_the_new_card_alone() {
    let mut g = multi(4);
    let y = hand(&mut g, 0, "Yidaro, Wandering Monster");
    cycle(&mut g, y);
    // In response it goes back to hand and is cycled again.
    let back = hand(&mut g, 0, "Auroral Procession");
    act(&mut g, Action::Cast(back));
    act(&mut g, Action::Target(at(y)));
    while zone(&g, y) != Zone::Hand {
        act(&mut g, Action::PassPriority);
    }
    cycle(&mut g, y);
    assert_eq!(g.items.len(), 4);
    // The second trigger is gone, as if countered by Stifle.
    let second = g.items.pop().expect("a trigger");
    assert_eq!(second.source, y);
    settle(&mut g);
    assert_eq!(zone(&g, y), Zone::Graveyard, "a new object (CR 400.7)");
}

#[test]
fn herald_of_the_forgotten_returns_an_aura_onto_what_you_choose() {
    let mut g = multi(4);
    let crater = graveyard(&mut g, 0, "Footfall Crater");
    let thicket = graveyard(&mut g, 0, "Tranquil Thicket");
    let land = put(&mut g, 2, "Forest");
    let herald = hand(&mut g, 0, "Herald of the Forgotten");
    let mut left = vec![thicket, crater];
    let mut asked = 0;
    cast_with(&mut g, herald, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return left.pop().map_or(Action::No, |x| Action::Target(at(x)));
        }
        if let Some(Decision::GraveyardAuraEntersAttachedTo { aura, .. }) = g.decision {
            asked += 1;
            assert_eq!((aura, &g.pending), (crater, &Pending::Decide(0)));
            let legal = g.legal_actions();
            assert!(!legal.contains(&Action::Pick(thicket)), "it enters with the Aura");
            return Action::Pick(land);
        }
        first(g)
    });
    assert_eq!(asked, 1);
    assert_eq!(zone(&g, thicket), Zone::Battlefield);
    assert_eq!(zone(&g, crater), Zone::Battlefield);
    assert_eq!(o(&g, crater).controller, 0);
    assert_eq!(o(&g, crater).attached_to, Some((land, o(&g, land).zcc)));
}

#[test]
fn two_players_lightning_rifts_resolve_in_turn_order_and_a_leavers_is_gone() {
    let mut g = multi(4);
    for p in [0, 2, 3] {
        put(&mut g, p, "Lightning Rift");
    }
    g.concede(3);
    let card = hand(&mut g, 1, "Tranquil Thicket");
    priority_to(&mut g, 1);
    cycle(&mut g, card);
    let before = life(&g)[1];
    let (mut targeted, mut paid) = (vec![], vec![]);
    run(&mut g, |g| {
        match g.pending {
            Pending::ChooseTarget(p) => targeted.push(p),
            Pending::Decide(p) => paid.push(p),
            _ => {}
        }
        yes_at(Target::Player(1))(g)
    });
    assert_eq!((targeted, paid), (vec![0, 2], vec![2, 0]), "CR 603.3b");
    assert_eq!(life(&g)[1], before - 4);
}

#[test]
fn herald_of_the_forgotten_returns_any_number_if_you_cast_it() {
    let mut g = multi(4);
    let ent = graveyard(&mut g, 0, "Generous Ent");
    let thicket = graveyard(&mut g, 0, "Tranquil Thicket");
    let drift = graveyard(&mut g, 0, "Astral Drift");
    graveyard(&mut g, 0, "Hieroglyphic Illumination");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Greater Tanuki");
    graveyard(&mut g, 2, "Tranquil Thicket");
    let herald = hand(&mut g, 0, "Herald of the Forgotten");
    let mut left = vec![thicket, ent];
    let mut seen = vec![];
    cast_with(&mut g, herald, |g| {
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return first(g);
        }
        if seen.is_empty() {
            seen = object_targets(g);
            seen.sort_by_key(|x| x.0);
        }
        left.pop().map_or(Action::No, |x| Action::Target(at(x)))
    });
    assert_eq!(
        seen,
        [ent, thicket, drift],
        "permanent cards with a cycling ability"
    );
    assert_eq!(zone(&g, ent), Zone::Battlefield);
    assert_eq!(zone(&g, thicket), Zone::Battlefield);
    assert_eq!(zone(&g, drift), Zone::Graveyard, "not chosen");
    assert_eq!(tokens(&g, 0, "Food").len(), 1, "Generous Ent entered");
}

#[test]
fn herald_of_the_forgotten_does_nothing_if_it_wasnt_cast() {
    let mut g = game2();
    let ent = graveyard(&mut g, 0, "Generous Ent");
    let herald = graveyard(&mut g, 0, "Herald of the Forgotten");
    let spell = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, spell, pick(vec![at(herald)]));
    assert_eq!(zone(&g, herald), Zone::Battlefield);
    assert_eq!(zone(&g, ent), Zone::Graveyard);
}

#[test]
fn zenith_flare_counts_your_cycling_cards() {
    let mut g = multi(4);
    for name in ["Tranquil Thicket", "Generous Ent", "Hieroglyphic Illumination"] {
        graveyard(&mut g, 0, name);
    }
    graveyard(&mut g, 0, "Greater Tanuki");
    graveyard(&mut g, 2, "Tranquil Thicket");
    let mut want = life(&g);
    want[2] -= 3;
    want[0] += 3;
    let flare = hand(&mut g, 0, "Zenith Flare");
    cast_with(&mut g, flare, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), want);
}

#[test]
fn other_cards_cycle_the_same_with_the_lanes_hook_on() {
    let play = |lane: bool| {
        let mut g = game2();
        assert!(!g.w4c_cycle.on);
        if lane {
            graveyard(&mut g, 1, "Valiant Rescuer");
        } else {
            graveyard(&mut g, 1, "Grizzly Bears");
        }
        assert_eq!(g.w4c_cycle.on, lane);
        for name in ["Krosan Tusker", "Generous Ent", "Mnemonic Sphere"] {
            let card = hand(&mut g, 0, name);
            cycle(&mut g, card);
            run(&mut g, yes_or_first);
        }
        let zones: Vec<Zone> = g.objects.iter().map(|o| o.zone).collect();
        (zones, life(&g), g.players[0].library.clone())
    };
    assert_eq!(play(true), play(false));
}

// Waits for bugs6 with the card (src/scripts/w4_c_cycle.rs): the choice between two commanders,
// asked with `Pick` as in its Command Beacon test.
// #[test]
// fn netherborn_altar_takes_the_partner_you_choose_and_costs_three_life_a_counter() {
//     for want in 0..2 {
//         let plains = vec![cid("Plains"); 99];
//         let decks: Vec<&[usize]> = (0..4).map(|_| plains.as_slice()).collect();
//         let pair = [cid("Tana, the Bloodsower"), cid("Tymna the Weaver")];
//         let other = [cid("Ms. Bumbleflower")];
//         let cmd: Vec<&[usize]> = (0..4)
//             .map(|p| if p == 0 { &pair[..] } else { &other[..] })
//             .collect();
//         let options = CommanderOptions {
//             starting_life: 40,
//             auto_command_zone: [false; MAX_SEATS],
//         };
//         let defs = set("CMD").unwrap().defs.clone();
//         let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
//         g.auto_pass = false;
//         let altar = put(&mut g, 0, "Netherborn Altar");
//         g.start_turn(3, 0);
//         while g.step != Step::Main1 {
//             act(&mut g, Action::PassPriority);
//         }
//         let mine = [g.commanders[0].unwrap(), g.partners[0].unwrap()];
//         act(&mut g, Action::Activate(altar, 0));
//         assert_eq!(g.obj(altar).kind_counters, 1, "a cost");
//         run(&mut g, |g| {
//             let a = Action::Pick(mine[want]);
//             assert!(g.legal_actions().contains(&a));
//             a
//         });
//         assert_eq!(zone(&g, mine[want]), Zone::Hand);
//         assert_eq!(zone(&g, mine[1 - want]), Zone::Command);
//         assert_eq!(g.players[0].life, 37);
//         // The one left comes next, for two counters; then, with none there, you only lose life.
//         for (counters, life) in [(2, 31), (3, 22)] {
//             g.objects[altar.0 as usize].tapped = false;
//             act(&mut g, Action::Activate(altar, 0));
//             settle(&mut g);
//             assert_eq!(g.obj(altar).kind_counters, counters);
//             assert_eq!(zone(&g, mine[1 - want]), Zone::Hand);
//             assert_eq!(g.players[0].life, life);
//         }
//     }
// }
