//! Cards push 5, token lane TK: the tokens it grew, against their printed text, and the cards they unlock (src/scripts/w5_tk.rs). Helpers from handoff/push4/test_helpers.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

// ---- Helpers of this lane ----

const C: [bool; 5] = [false; 5];
const W: [bool; 5] = [true, false, false, false, false];

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// The blocks offered at the declare blockers step.
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

// ---- The grown tokens ----

/// Each token lane TK grew is exactly as its maker prints it, with its pool row.
#[test]
fn tk_grown_tokens_match_their_print() {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let rows: Vec<serde_json::Value> = serde_json::from_str(ext).unwrap();
    let all = include_str!("../../../assets/CMD_oracle.json");
    let base: Vec<serde_json::Value> = serde_json::from_str(all).unwrap();
    let text_of = |maker: &str| {
        let card = rows.iter().chain(base.iter()).find(|r| r["name"] == maker);
        card.unwrap_or_else(|| panic!("{maker}"))["oracle_text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    #[allow(clippy::type_complexity)]
    let prints: [(&str, &[(&str, &str)], &str, [bool; 5], (i32, i32), Keywords, bool); 3] = [
        (
            "drone_1_1_artifact_flying_blocks_fliers",
            &[
                ("Pinnacle Emissary", "create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\""),
                ("Station Monitor", "create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\""),
            ],
            "Drone",
            C,
            (1, 1),
            Keywords::FLYING,
            true,
        ),
        (
            "ox_2_4_white",
            &[
                ("Ox Drover", "target opponent creates a 2/4 white Ox creature token"),
                ("Transmogrifying Wand", "Its controller creates a 2/4 white Ox creature token."),
            ],
            "Ox",
            W,
            (2, 4),
            Keywords::NONE,
            false,
        ),
        (
            "spirit_2_2_white_flying",
            &[("Phantom Interference", "Create a 2/2 white Spirit creature token with flying.")],
            "Spirit",
            W,
            (2, 2),
            Keywords::FLYING,
            false,
        ),
    ];
    for (k, makers, name, colors, pt, keywords, artifact) in prints {
        for (maker, words) in makers {
            assert!(text_of(maker).contains(words), "{maker}: {words}");
        }
        assert!(rows.iter().any(|r| r["token"] == k), "{k} has its row");
        let d = &set.defs[grown(k)];
        assert!(d.token, "{k}");
        assert_eq!(
            (d.name.as_str(), d.subtypes.join(" ")),
            (name, name.to_string()),
            "{k}"
        );
        assert_eq!(d.colors, colors, "{k}");
        assert_eq!((d.power, d.toughness), pt, "{k}");
        assert_eq!(d.keywords, keywords, "{k}");
        let t = d.types;
        assert!(t.creature && !t.legendary && t.artifact == artifact, "{k}");
        assert!(!t.enchantment && !t.land && !t.planeswalker, "{k}");
        assert!(d.triggers.is_empty() && d.activated.is_empty(), "{k}");
        assert!(d.statics.is_empty() && d.spell.is_none() && !d.cant_block, "{k}");
        let only_fliers = k == "drone_1_1_artifact_flying_blocks_fliers";
        assert_eq!(d.lp_pb.w5c_small.block_only_fliers, only_fliers, "{k}");
    }
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert!(keys.len() <= bolt_cards::scripts::MAX_GROWN_TOKENS);
}

/// Checks a Drone token: a 1/1 colorless Drone artifact creature with flying.
fn assert_drone(g: &Game, d: ObjId) {
    assert_eq!(g.obj(d).def, grown("drone_1_1_artifact_flying_blocks_fliers"));
    assert!(g.is_token(d));
    assert!(g.types_of(d).artifact && g.types_of(d).creature);
    assert_eq!(g.colors_of(d), C);
    assert_eq!((g.power(d), g.toughness(d)), (1, 1));
    assert!(g.keywords(d).has(Keywords::FLYING));
}

// ---- The cards ----

#[test]
fn pinnacle_emissary_makes_a_drone_per_artifact_spell_that_blocks_only_fliers() {
    supported("Pinnacle Emissary");
    let mut g = game2();
    put(&mut g, 0, "Pinnacle Emissary");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(tokens(&g, 0, "Drone").is_empty(), "not an artifact spell");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let drones = tokens(&g, 0, "Drone");
    assert_eq!(drones.len(), 1);
    let d = drones[0];
    assert_drone(&g, d);
    let thopter = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, thopter, first);
    assert_eq!(tokens(&g, 0, "Drone").len(), 2, "an artifact creature spell too");
    // The Drone blocks the flier, never the ground creature.
    let bear = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    turn_of(&mut g, 4, 1);
    attack_with(&mut g, &[bear, angel], 0, first);
    let offered = blocks_offered(&mut g);
    assert!(offered.contains(&(d, angel)), "{offered:?}");
    assert!(!offered.contains(&(d, bear)), "{offered:?}");
}

#[test]
fn pinnacle_emissary_has_warp() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Pinnacle Emissary");
    assert!(g.legal_actions().contains(&Action::CastAlternative(e)));
    act(&mut g, Action::CastAlternative(e));
    settle(&mut g);
    assert_eq!(zone(&g, e), Zone::Battlefield);
    advance(&mut g, |g| g.obj(e).zone == Zone::Exile || g.turn > 3);
    assert_eq!(zone(&g, e), Zone::Exile, "exiled at the end step");
}

#[test]
fn station_monitor_makes_a_drone_on_the_second_spell_only() {
    supported("Station Monitor");
    let mut g = game2();
    put(&mut g, 0, "Station Monitor");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert!(tokens(&g, 0, "Drone").is_empty(), "the first spell");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let drones = tokens(&g, 0, "Drone");
    assert_eq!(drones.len(), 1, "the second spell");
    assert_drone(&g, drones[0]);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(tokens(&g, 0, "Drone").len(), 1, "not the third");
}

#[test]
fn phantom_interference_makes_a_white_flying_spirit_and_or_taxes_a_spell() {
    supported("Phantom Interference");
    // + {3}: the Spirit.
    let mut g = game2();
    let c = hand(&mut g, 0, "Phantom Interference");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    let s = spirits[0];
    assert_eq!(g.obj(s).def, grown("spirit_2_2_white_flying"));
    assert_eq!(g.colors_of(s), W);
    assert_eq!((g.power(s), g.toughness(s)), (2, 2));
    assert!(g.keywords(s).has(Keywords::FLYING));
    assert!(g.types_of(s).creature && !g.types_of(s).artifact);
    // Both: the Spirit, and a spell countered unless its controller pays {2} (declined).
    let mut g = game2();
    let shock = hand(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Phantom Interference");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::CastModal(c, 2));
    act(&mut g, Action::Target(obj(shock)));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.players[1].life, 40, "countered");
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    // + {1} alone: paid, so the spell resolves and no Spirit.
    let mut g = game2();
    let shock = hand(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Phantom Interference");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::CastModal(c, 1));
    act(&mut g, Action::Target(obj(shock)));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.players[1].life, 38, "paid");
    assert!(tokens(&g, 0, "Spirit").is_empty());
}

#[test]
fn ox_drover_gives_the_target_opponent_an_ox_and_draws_on_enter_and_attack() {
    supported("Ox Drover");
    let mut g = multi(4);
    let d = hand(&mut g, 0, "Ox Drover");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Cast(d));
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            offered = l.clone();
            Action::Target(Target::Player(2))
        } else {
            l[0]
        }
    });
    assert!(
        !offered.contains(&Action::Target(Target::Player(0))),
        "an opponent"
    );
    let oxen = tokens(&g, 2, "Ox");
    assert_eq!(oxen.len(), 1, "the non-adjacent opponent's");
    for q in [0, 1, 3] {
        assert!(tokens(&g, q, "Ox").is_empty(), "seat {q}");
    }
    let ox = oxen[0];
    assert_eq!(g.obj(ox).def, grown("ox_2_4_white"));
    assert_eq!(g.colors_of(ox), W);
    assert_eq!((g.power(ox), g.toughness(ox)), (2, 4));
    assert_eq!(g.keywords(ox), Keywords::NONE);
    assert_eq!(g.players[0].hand.len(), hand0, "cast it, then drew a card");
    assert!(g.keywords(d).has(Keywords::VIGILANCE));
    // Attacks seat 2: another Ox for seat 2 and a card; seat 2's Oxen can't block it.
    g.objects[d.0 as usize].since_turn = 0;
    let bear = put(&mut g, 2, "Grizzly Bears");
    let before = g.players[0].hand.len();
    attack_with(&mut g, &[d], 2, pick(vec![Target::Player(2)]));
    assert_eq!(tokens(&g, 2, "Ox").len(), 2);
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert!(!g.obj(d).tapped, "vigilance");
    let offered = blocks_offered(&mut g);
    assert!(offered.contains(&(bear, d)), "{offered:?}");
    for o in tokens(&g, 2, "Ox") {
        assert!(!offered.contains(&(o, d)), "an Ox can't block it");
    }
}

#[test]
fn transmogrifying_wand_destroys_and_gives_that_controller_an_ox_three_times() {
    supported("Transmogrifying Wand");
    let mut g = multi(4);
    let w = hand(&mut g, 0, "Transmogrifying Wand");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(w).kind_counters, 3);
    let bear = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let oxen = tokens(&g, 2, "Ox");
    assert_eq!(oxen.len(), 1, "its controller, the non-adjacent opponent");
    for q in [0, 1, 3] {
        assert!(tokens(&g, q, "Ox").is_empty(), "seat {q}");
    }
    assert_eq!(g.obj(oxen[0]).def, grown("ox_2_4_white"));
    assert_eq!((g.power(oxen[0]), g.toughness(oxen[0])), (2, 4));
    assert_eq!(g.colors_of(oxen[0]), W);
    assert_eq!(g.obj(w).kind_counters, 2);
    assert!(g.obj(w).tapped);
    // Only as a sorcery: not on another player's turn.
    turn_of(&mut g, 4, 1);
    assert!(!g.legal_actions().contains(&Action::Activate(w, 0)), "a sorcery");
    // Two more, then no counters left.
    turn_of(&mut g, 7, 0);
    for _ in 0..2 {
        let bear = put(&mut g, 3, "Grizzly Bears");
        assert!(g.legal_actions().contains(&Action::Activate(w, 0)));
        act(&mut g, Action::Activate(w, 0));
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        g.objects[w.0 as usize].tapped = false;
    }
    assert_eq!(tokens(&g, 3, "Ox").len(), 2);
    assert_eq!(g.obj(w).kind_counters, 0);
    put(&mut g, 3, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(w, 0)),
        "no charge counter"
    );
}

const FABLE: &str = "Fable of the Mirror-Breaker // Reflection of Kiki-Jiki";

/// The Goblin Shaman is as Fable prints it: a 2/2 red Goblin Shaman whose only ability is "Whenever
/// this token attacks, create a Treasure token."
#[test]
fn goblin_shaman_token_matches_its_print() {
    let set = set("CMD").unwrap();
    let ext = include_str!("../../../assets/CMD_oracle_ext.json");
    let rows: Vec<serde_json::Value> = serde_json::from_str(ext).unwrap();
    let k = "goblin_shaman_2_2_red_treasure";
    let fable = rows.iter().find(|r| r["name"] == FABLE).expect("Fable");
    let words = "Create a 2/2 red Goblin Shaman creature token with \"Whenever this token attacks, create a Treasure token.\"";
    assert!(fable["oracle_text"].as_str().unwrap().contains(words));
    assert!(rows.iter().any(|r| r["token"] == k), "{k} has its row");
    let d = &set.defs[grown(k)];
    assert!(d.token);
    assert_eq!(
        (d.name.as_str(), d.subtypes.join(" ")),
        ("Goblin Shaman", "Goblin Shaman".to_string())
    );
    assert_eq!(d.colors, [false, false, false, true, false]);
    assert_eq!((d.power, d.toughness), (2, 2));
    assert_eq!(d.keywords, Keywords::NONE);
    let t = d.types;
    assert!(t.creature && !t.legendary && !t.artifact && !t.enchantment);
    assert!(d.activated.is_empty() && d.statics.is_empty() && d.spell.is_none());
    assert_eq!(d.triggers.len(), 1);
    assert_eq!(d.triggers[0].when, bolt_core::When::Attacks);
    match d.triggers[0].ability.effects.as_slice() {
        [bolt_core::Effect::CreateToken {
            who: bolt_core::Who::You,
            def,
            n: 1,
        }] => {
            assert_eq!(set.defs[*def].name, "Treasure");
            assert!(set.defs[*def].token);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn fable_makes_a_treasure_goblin_rummages_then_becomes_reflection_of_kiki_jiki() {
    supported(FABLE);
    let mut g = game2();
    let f = hand(&mut g, 0, FABLE);
    cast_with(&mut g, f, first);
    // I: the Goblin Shaman, whose attacks make Treasures.
    let gobs = tokens(&g, 0, "Goblin Shaman");
    assert_eq!(gobs.len(), 1);
    let gob = gobs[0];
    assert_eq!(g.obj(gob).def, grown("goblin_shaman_2_2_red_treasure"));
    assert_eq!(g.colors_of(gob), [false, false, false, true, false]);
    assert_eq!((g.power(gob), g.toughness(gob)), (2, 2));
    assert!(tokens(&g, 0, "Treasure").is_empty());
    g.objects[gob.0 as usize].since_turn = 0;
    attack_with(&mut g, &[gob], 1, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "a Treasure as it attacks");
    // II (your next turn): you may discard up to two, then draw that many.
    advance(&mut g, |g| g.turn == 5);
    let div = hand(&mut g, 0, "Divination");
    let opt = hand(&mut g, 0, "Opt");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(
        matches!(g.decision, Some(Decision::DiscardUpToDraw { .. })),
        "{:?}",
        g.decision
    );
    assert_eq!(g.step, Step::Main1);
    assert!(g.legal_actions().contains(&Action::No), "may (none)");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Discard(div));
    act(&mut g, Action::Discard(opt));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards, "drew two");
    assert!(!g.obj(f).transformed);
    // III: exiled and returned transformed, a 2/2 red Goblin Shaman enchantment creature.
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, f), Zone::Battlefield);
    assert!(g.obj(f).transformed);
    assert_eq!(g.def_of(f).name, "Reflection of Kiki-Jiki");
    assert!(g.types_of(f).creature && g.types_of(f).enchantment);
    assert_eq!((g.power(f), g.toughness(f)), (2, 2));
    assert!(
        !g.legal_actions().contains(&Action::Activate(f, 0)),
        "it just came back"
    );
    // {1}, {T}: a hasty copy of another nonlegendary creature you control, gone at the end step.
    let bear = put(&mut g, 0, "Grizzly Bears");
    let rag = put(&mut g, 0, "Ragavan, Nimble Pilferer");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 9, 0);
    assert!(g.legal_actions().contains(&Action::Activate(f, 0)));
    act(&mut g, Action::Activate(f, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear), "{offered:?}");
    assert!(!offered.contains(&f), "another");
    assert!(!offered.contains(&rag), "nonlegendary");
    assert!(!offered.contains(&theirs), "you control");
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert!(g.obj(f).tapped);
    let copies: Vec<ObjId> = named(&g, 0, "Grizzly Bears")
        .into_iter()
        .filter(|&x| g.is_token(x))
        .collect();
    assert_eq!(copies.len(), 1);
    let copy = copies[0];
    assert!(g.keywords(copy).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn == 10);
    assert_ne!(zone(&g, copy), Zone::Battlefield, "sacrificed at the end step");
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

#[test]
fn every_lane_w5_tk_card_is_supported() {
    // Token lane TK (round 4): parks.
    // Desculpting Blast: [needs:other] no "if it was attacking" check on the returned permanent (drone_1_1_artifact_flying_blocks_fliers grown).
    for name in bolt_cards::scripts::W5_TK_SCRIPTED {
        supported(name);
    }
}
