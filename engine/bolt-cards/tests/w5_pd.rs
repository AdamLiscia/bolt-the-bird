//! Cards push 5, lane PD: Commander precon cards (src/scripts/w5_pd.rs). Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

/// Answers with the first of `want` that's legal now (else the first legal action).
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Picks a card when one is offered (a search), else the first legal action.
fn pick_any(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn commander(g: &Game, p: usize) -> ObjId {
    (0..g.objects.len() as u32)
        .map(ObjId)
        .find(|&x| g.is_commander(x) && g.obj(x).owner == p)
        .expect("a commander")
}

/// Casts `card` at the targets, then resolves everything with the first legal answers.
fn cast_at(g: &mut Game, card: ObjId, targets: &[Target]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g);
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

// ---- Batch 1 ----

#[test]
fn fertilid_enters_with_two_counters_and_a_target_player_fetches_a_basic() {
    supported("Fertilid");
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Fertilid");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    let (before, library) = (lands(&g, 2), g.players[2].library.len());
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, pick_any);
    assert_eq!(g.obj(c).counters, 1, "a counter removed as the cost");
    assert_eq!(lands(&g, 2), before + 1, "the non-adjacent seat's land");
    assert_eq!(g.players[2].library.len(), library - 1);
    let new = g
        .permanents(2)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count();
    assert_eq!(new, 1, "onto the battlefield tapped");
    for p in [0, 1, 3] {
        assert_eq!(lands(&g, p), 25, "seat {p} unchanged");
    }
    g.objects[c.0 as usize].counters = 0;
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no counter to remove"
    );
}

#[test]
fn wickerbough_elder_spends_its_minus_counter_on_an_artifact() {
    supported("Wickerbough Elder");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Wickerbough Elder");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, -1, "a -1/-1 counter");
    assert_eq!(pt(&g, c), (3, 3));
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(pt(&g, c), (4, 4), "the counter is gone");
    put(&mut g, 1, "Pacifism");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no -1/-1 counter left"
    );
}

#[test]
fn wolfbriar_elemental_makes_a_wolf_per_kick() {
    supported("Wolfbriar Elemental");
    // Few lands: every kick count is checked for payment, so a big mana base is slow.
    let small = || {
        let mut g = game_with(2, 1);
        for _ in 0..3 {
            put(&mut g, 0, "Forest");
        }
        g
    };
    let mut g = small();
    let c = hand(&mut g, 0, "Wolfbriar Elemental");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 2);
    assert_eq!(pt(&g, wolves[0]), (2, 2));
    let colors = g.def_of(wolves[0]).colors;
    assert_eq!(colors, [false, false, false, false, true], "green");
    let mut g = small();
    let c = hand(&mut g, 0, "Wolfbriar Elemental");
    act(&mut g, Action::CastX(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Wolf").is_empty(), "not kicked: no Wolf");
}

#[test]
fn helitrooper_gives_another_attacker_flying_and_cheapens_its_equip() {
    supported("Helitrooper");
    let mut g = game2();
    let h = put(&mut g, 0, "Helitrooper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    // Equip {1}: free onto Helitrooper, {1} onto another creature.
    let b = put(&mut g, 0, "Bonesplitter");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    act(&mut g, Action::Target(obj(h)));
    settle(&mut g);
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(h));
    assert_eq!(untapped_lands(&g, 0), before, "{{2}} less: nothing to pay");
    let b2 = put(&mut g, 0, "Bonesplitter");
    act(&mut g, Action::Activate(b2, 0));
    act(&mut g, Action::Target(obj(home)));
    settle(&mut g);
    assert_eq!(
        untapped_lands(&g, 0),
        before - 1,
        "full price on another creature"
    );
    let mut offered = vec![];
    attack_with(&mut g, &[h, bears], 1, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
            offered = object_targets(g);
        }
        pick(vec![obj(bears)])(g)
    });
    assert!(offered.contains(&bears));
    assert!(!offered.contains(&h), "another");
    assert!(!offered.contains(&home), "attacking");
    assert!(kw(&g, bears, Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!kw(&g, bears, Keywords::FLYING), "until end of turn");
}

#[test]
fn barret_makes_rebels_for_equipment_and_suits_one_up_at_combat() {
    supported("Barret, Avalanche Leader");
    let mut g = game2();
    let barret = put(&mut g, 0, "Barret, Avalanche Leader");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, b, first);
    let rebels = tokens(&g, 0, "Rebel");
    assert_eq!(rebels.len(), 1);
    let rebel = rebels[0];
    assert_eq!(pt(&g, rebel), (2, 2));
    assert_eq!(g.def_of(rebel).colors, [false, false, false, true, false], "red");
    put(&mut g, 1, "Bonesplitter");
    assert_eq!(tokens(&g, 0, "Rebel").len(), 1, "only your Equipment");
    // Beginning of combat.
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&rebel) && offered.contains(&barret),
        "Barret is a Rebel too"
    );
    assert!(!offered.contains(&bears), "a Rebel");
    run(&mut g, pick(vec![obj(rebel), obj(b)]));
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(rebel));
    assert_eq!(pt(&g, rebel), (4, 2));
}

#[test]
fn drown_in_dreams_draws_or_mills_and_both_with_a_commander() {
    supported("Drown in Dreams");
    let mut g = game_with(4, 10);
    let x2 = |g: &Game| choose(vec![Action::Amount(2), Action::Target(Target::Player(2))])(g);
    let c = hand(&mut g, 0, "Drown in Dreams");
    let h = g.players[2].hand.len();
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, x2);
    assert_eq!(g.players[2].hand.len(), h + 2, "the non-adjacent seat draws X");
    let c = hand(&mut g, 0, "Drown in Dreams");
    let gy = g.players[2].graveyard.len();
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, x2);
    assert_eq!(g.players[2].graveyard.len(), gy + 4, "mills twice X");
    for p in [1, 3] {
        assert!(g.players[p].graveyard.is_empty(), "seat {p} untouched");
    }
    let c = hand(&mut g, 0, "Drown in Dreams");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 2)),
        "both modes need a commander"
    );
    let cmd = commander(&g, 0);
    act(&mut g, Action::Cast(cmd));
    settle(&mut g);
    let (h, gy) = (g.players[2].hand.len(), g.players[2].graveyard.len());
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, x2);
    assert_eq!(
        (g.players[2].hand.len(), g.players[2].graveyard.len()),
        (h + 2, gy + 4),
        "both, the same player for both"
    );
}

#[test]
fn restore_takes_a_land_from_any_graveyard() {
    supported("Restore");
    let mut g = game2();
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let wilds = graveyard(&mut g, 1, "Evolving Wilds");
    let c = hand(&mut g, 0, "Restore");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&wilds));
    assert!(!offered.contains(&bears), "a land card");
    act(&mut g, Action::Target(obj(wilds)));
    settle(&mut g);
    assert_eq!(g.obj(wilds).zone, Zone::Battlefield);
    assert_eq!(g.obj(wilds).controller, 0, "under your control");
}

#[test]
fn gleaming_overseer_amasses_and_shields_zombie_tokens() {
    supported("Gleaming Overseer");
    let mut g = game2();
    let reaver = put(&mut g, 0, "Lazotep Reaver");
    let c = hand(&mut g, 0, "Gleaming Overseer");
    cast_with(&mut g, c, first);
    let army = tokens(&g, 0, "Zombie Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.obj(army[0]).counters, 1);
    for k in [Keywords::HEXPROOF, Keywords::MENACE] {
        assert!(kw(&g, army[0], k), "a Zombie token");
        assert!(!kw(&g, reaver, k), "not a token");
        assert!(!kw(&g, c, k), "itself");
    }
}

#[test]
fn aethersquall_ancient_banks_energy_and_clears_the_board() {
    supported("Aethersquall Ancient");
    let mut g = game2();
    let a = put(&mut g, 0, "Aethersquall Ancient");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.players[0].energy = 0;
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].energy, 0, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].energy, 3);
    g.players[0].energy = 7;
    assert!(
        !g.legal_actions().contains(&Action::Activate(a, 0)),
        "eight {{E}}"
    );
    g.players[0].energy = 8;
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Battlefield, "other creatures");
}

#[test]
fn sun_droplet_stores_damage_and_pays_it_back_a_life_at_a_time() {
    supported("Sun Droplet");
    let mut g = game2();
    let s = put(&mut g, 0, "Sun Droplet");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, &[Target::Player(0)]);
    assert_eq!(g.obj(s).kind_counters, 3, "that many charge counters");
    assert_eq!(life(&g), [37, 40]);
    // Each upkeep, the opponent's too.
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.active, 1);
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 2);
    assert_eq!(life(&g), [38, 40]);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.active, 0);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 2, "declined");
    assert_eq!(life(&g), [38, 40]);
}

// ---- Round 2 ----

/// Discards (or picks) the first of `want` offered, else the first legal action.
fn discard_first(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Discard(x), Action::Pick(x)])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn bone_miser_rewards_each_kind_of_discard() {
    supported("Bone Miser");
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Bone Miser");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let div = hand(&mut g, 0, "Divination");
    let loot = hand(&mut g, 0, "Faithless Looting");
    let library = g.players[0].library.len();
    cast_with(&mut g, loot, discard_first(vec![bears, div]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(div).zone, Zone::Graveyard);
    let zombies = tokens(&g, 0, "Zombie");
    assert_eq!(zombies.len(), 1, "a creature card");
    assert_eq!(pt(&g, zombies[0]), (2, 2));
    assert_eq!(
        g.def_of(zombies[0]).colors,
        [false, false, true, false, false],
        "black"
    );
    assert_eq!(
        g.players[0].library.len(),
        library - 3,
        "two looted, one for the sorcery"
    );
    let (a, b) = (hand(&mut g, 0, "Forest"), hand(&mut g, 0, "Swamp"));
    let loot = hand(&mut g, 0, "Faithless Looting");
    let pool = g.players[0].pool.len();
    let library = g.players[0].library.len();
    cast_with(&mut g, loot, discard_first(vec![a, b]));
    assert_eq!(g.players[0].pool.len(), pool + 4, "{{B}}{{B}} per land card");
    assert_eq!(g.players[0].library.len(), library - 2, "no draw for lands");
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn burning_vengeance_burns_for_graveyard_casts_only() {
    supported("Burning Vengeance");
    let mut g = game_n(4);
    put(&mut g, 0, "Burning Vengeance");
    let t = hand(&mut g, 0, "Think Twice");
    cast_with(&mut g, t, first);
    assert_eq!(life(&g), [40, 40, 40, 40], "cast from hand");
    act(&mut g, Action::CastFlashback(t));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [40, 40, 38, 40], "the non-adjacent seat");
}

#[test]
fn palace_siege_khans_regrows_and_dragons_drains_each_opponent() {
    supported("Palace Siege");
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Palace Siege");
    act(&mut g, Action::Cast(c));
    run(&mut g, choose(vec![Action::Mode(1)]));
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), [40, 40, 40, 40], "your upkeep only");
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), [42, 38, 38, 38], "each opponent loses 2, you gain 2");

    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Palace Siege");
    act(&mut g, Action::Cast(c));
    run(&mut g, choose(vec![Action::Mode(0)]));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(bears).zone, Zone::Hand, "Khans: back to hand");
    assert_eq!(life(&g), [40, 40], "no drain with Khans");
}

#[test]
fn godo_fetches_equipment_and_untaps_samurai_for_another_combat() {
    supported("Godo, Bandit Warlord");
    let mut g = game_with(2, 2);
    let gear = g.add_card(0, cid("Bonesplitter"), Zone::Library);
    let c = hand(&mut g, 0, "Godo, Bandit Warlord");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Yes, Action::Pick(gear)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(gear).zone, Zone::Battlefield, "searched out");

    let mut g = game2();
    let godo = put(&mut g, 0, "Godo, Bandit Warlord");
    let samurai = put(&mut g, 0, "Selfless Samurai");
    let bears = put(&mut g, 0, "Grizzly Bears");
    for x in [samurai, bears] {
        g.objects[x.0 as usize].tapped = true;
    }
    attack_with(&mut g, &[godo], 1, first);
    assert!(
        !g.obj(godo).tapped && !g.obj(samurai).tapped,
        "it and the Samurai untap"
    );
    assert!(g.obj(bears).tapped, "not a Samurai");
    // The additional combat; a second attack doesn't trigger again.
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(godo));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert!(g.obj(godo).tapped, "first time each turn only");
}

// ---- Round 3 ----

#[test]
fn coralhelm_commander_levels_into_a_flying_merfolk_lord() {
    supported("Coralhelm Commander");
    let mut g = game2();
    let c = put(&mut g, 0, "Coralhelm Commander");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let theirs = put(&mut g, 1, "Silvergill Adept");
    assert_eq!(pt(&g, c), (2, 2));
    assert!(!kw(&g, c, Keywords::FLYING), "no flying below level 2");
    for _ in 0..2 {
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
    }
    assert_eq!(g.obj(c).kind_counters, 2);
    assert_eq!(pt(&g, c), (3, 3));
    assert!(kw(&g, c, Keywords::FLYING));
    assert_eq!(pt(&g, looter), (1, 1), "no lord yet");
    for _ in 0..2 {
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
    }
    assert_eq!(pt(&g, c), (4, 4), "itself isn't pumped");
    assert!(kw(&g, c, Keywords::FLYING));
    assert_eq!(pt(&g, looter), (2, 2), "other Merfolk you control");
    assert_eq!(pt(&g, theirs), (2, 1), "not an opponent's");
}

#[test]
fn bellowing_aegisaur_grows_the_others_when_hurt() {
    supported("Bellowing Aegisaur");
    let mut g = game2();
    let a = put(&mut g, 0, "Bellowing Aegisaur");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, &[obj(a)]);
    assert_eq!(g.obj(mine).counters, 1);
    assert_eq!(g.obj(a).counters, 0, "each other creature");
    assert_eq!(g.obj(theirs).counters, 0, "you control");
}

#[test]
fn vault_75_exiles_the_big_and_grows_the_rest() {
    supported("Vault 75: Middle School");
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vault 75: Middle School");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(angel).zone, Zone::Exile, "power 4");
    assert_eq!(g.obj(dragon).zone, Zone::Exile, "anyone's");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(bears).counters, 1, "chapter II");
    assert_eq!(g.obj(theirs).counters, 0, "creatures you control");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(bears).counters, 2, "chapter III");
}

#[test]
fn otepec_huntmaster_discounts_dinosaurs_and_hastes_one() {
    supported("Otepec Huntmaster");
    let mut g = game2();
    let o = put(&mut g, 0, "Otepec Huntmaster");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = untapped_lands(&g, 0);
    let dino = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, dino, first);
    assert_eq!(before - untapped_lands(&g, 0), 5, "{{1}} less than six");
    act(&mut g, Action::Activate(o, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&dino));
    assert!(!offered.contains(&bears), "a Dinosaur");
    act(&mut g, Action::Target(obj(dino)));
    settle(&mut g);
    assert!(kw(&g, dino, Keywords::HASTE));
    let d2 = hand(&mut g, 0, "Grizzly Bears");
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, d2, first);
    assert_eq!(before - untapped_lands(&g, 0), 2, "not a Dinosaur: full price");
}

#[test]
fn every_lane_w5_pd_card_is_supported() {
    // Parked, one line per card (what's missing in bolt-core):
    // Study Hall: [needs:other] "When you spend this mana to cast your commander" (LpPbSpend has no commander case), then scry X = its command-zone casts.
    // Assault Suit: [needs:other][needs:multiplayer] equipped "can't attack you or planeswalkers you control" and "can't be sacrificed"; each opponent's upkeep "you may have that player gain control of equipped creature until end of turn. If you do, untap it".
    // Marshal's Anthem: [needs:count] "return up to X target creature cards", X the times it was kicked, on an enters trigger (no recipe ties a trigger's up-to-X slots to the kick count).
    // Abundance: [needs:other] draw replacement: choose land or nonland, reveal until one, the rest on the bottom in any order.
    // Millikin: [needs:cost] "Mill a card" as part of a mana ability's cost.
    // Extractor Demon: [needs:other] "Whenever another creature leaves the battlefield" (anyone's; only another-permanent, your-creature and token variants exist).
    // Enduring Scalelord: [needs:other] "one or more +1/+1 counters are put on another creature you control" (PlusCountersOnYourCreature has no object to leave out the source; CountersOnAnotherNonHydraYouControl leaves out Hydras).
    // Oblivion Sower: [needs:other][needs:choice] cast trigger: target opponent exiles their top four, then you may put any number of land cards that player owns from among them onto the battlefield under your control.
    // Sidar Kondo of Jamuraa: [needs:keyword-trigger][needs:other] flanking; "creatures your opponents control without flying or reach can't block creatures with power 2 or less".
    // Oversimplify: [needs:count] each player's Fractal gets counters equal to the total power of the creatures THEY controlled that were exiled (ThisWayTotal is one number for the whole resolution).
    // Master Warcraft: [needs:other] "you choose which creatures attack" and "which creatures block and how".
    // Murkfiend Liege: [needs:other] "other green / other blue creatures you control" (LpPaYourCreaturesOfColor includes the source) and untapping only green and/or blue creatures during each other player's untap step.
    // Fresh Meat: [needs:count] creatures put into YOUR graveyard from the battlefield this turn, tokens included (CreaturesPutIntoGraveyard is nontoken only; CreaturesDied counts by controller).
    // Kessig Cagebreakers: [needs:choice][needs:multiplayer] N Wolves tapped and attacking, each attacking a player of your choice (CR 508.4); W3cH Tokens' attacking picks the defender.
    // Bane of the Living: [needs:cost] a morph cost with {X} (turning face up needs cost.x == 0), and "-X/-X" from that X.
    // Izzet Chemister: [needs:zone-cast] "cast any number of cards exiled with this creature without paying their mana costs".
    // Geode Golem: [needs:zone-cast] "you may cast your commander from the command zone without paying its mana cost".
    // Jace, Architect of Thought: [needs:other] +1 until your next turn per-attacker -1/-0 trigger; -2 piles (one to hand, the other to the library bottom); -8 each player's library search and free casts.
    // Ruins of Oran-Rief: [needs:other] "target colorless creature that entered this turn" (no colorless target filter).
    // Summon: Yojimbo: [needs:other] II, III "until your next turn, creatures can't attack you unless their controller pays {2}" (Ghostly Prison exists only as a static); I's "artifact, enchantment, or tapped creature" target.
    // Espers to Magicite: [needs:copy] reflexive copy token of a creature card exiled this way, "except it's an artifact and it loses all other card types".
    // Strago and Relm: [needs:zone-cast] target opponent exiles until an instant, sorcery or creature card; you may cast it free; a creature gains haste and an end-step sacrifice.
    // Observed Stasis: [needs:other] Aura enters: remove enchanted creature from combat, then draw a card for each tapped creature its controller controls.
    // Manaform Hellkite: [needs:token=X/X red Dragon Illusion creature token with flying and haste] X the mana spent on the noncreature spell; exiled at the next end step.
    // River Kelpie: [needs:other] "this creature or another permanent enters from a graveyard" and "a player casts a spell from a graveyard" triggers.
    // Arixmethes, Slumbering Isle: [needs:counters] slumber counters: enters tapped with five, a land and not a creature while it has one; "may remove one" on each spell you cast.
    // Portent: [needs:other] look at and reorder the top three of TARGET PLAYER's library, may have them shuffle; the delayed draw exists.
    // Slipstream Eel: [needs:other][needs:multiplayer] "can't attack unless defending player controls an Island".
    // Cleansing Beam: [needs:other] radiance: also each other creature that shares a color with the target.
    // Malfegor: [needs:count] each opponent sacrifices a creature for each card discarded this way (no counted sacrifice effect).
    // Conundrum Sphinx: [needs:other] each player chooses a card name, then reveals their top card.
    // Thunderstaff: [needs:other] "as long as this artifact is untapped, if a creature would deal combat damage to you, prevent 1 of that damage".
    // Rubinia Soulsinger: [needs:other] "you may choose not to untap" and control "for as long as you control Rubinia and Rubinia remains tapped".
    // Bitter Feud: [needs:choice][needs:multiplayer] choose two players as it enters; double damage between them and their permanents.
    // Wren's Run Packmaster: [needs:keyword-trigger] champion an Elf.
    // Blood Tyrant: [needs:other] "Whenever a player loses the game" trigger; counters for each 1 life lost this way.
    // Aeon Chronicler: [needs:zone-cast] suspend X (X can't be 0) and "a time counter is removed while it's exiled" trigger.
    // Gamekeeper: [needs:other] dies: may exile it, then reveal until a creature card, onto the battlefield, the rest to the graveyard.
    // Read the Runes: [needs:choice] for each card drawn, discard a card unless you sacrifice a permanent.
    // Curse of Vengeance: [needs:other][needs:multiplayer] enchant player; "enchanted player casts" spite counters; "enchanted player loses the game" trigger.
    // Brutal Hordechief: [needs:multiplayer][needs:other] per-attacker "defending player loses 1 life"; "you choose how those creatures block".
    // Divergent Transformations: [needs:cost][needs:other] undaunted on a spell; each exiled creature's controller reveals until a creature card; two creature targets can overlap.
    // Grab the Reins: [needs:other] "Sacrifice a creature. Deals damage equal to that creature's power to any target" as an effect (with entwine).
    // Charging Cinderhorn: [needs:counters][needs:multiplayer] each player's end step if no creatures attacked: a fury counter, then damage to that player.
    // Order // Chaos: [needs:other] Chaos's "Creatures can't block this turn" (only the without-flying version exists).
    // Prismatic Geoscope: [needs:other] domain: X mana in any combination of colors.
    // Akroan Horse: [needs:choice][needs:multiplayer] "an opponent gains control of it" (which opponent); then its upkeep tokens for each of its opponents.
    // Oath of Druids: [needs:other][needs:multiplayer] each upkeep, target opponent with more creatures; reveal until a creature card.
    // Reverse the Sands: [needs:other] redistribute life totals.
    // Blazing Archon: [needs:other] "Creatures can't attack you" (only enchanted / named / fliers variants).
    // Harbinger of the Tides: [needs:cost] cast as though it had flash for {2} more.
    // Mairsil, the Pretender: [needs:other] cage counters and the activated abilities of caged cards.
    // Polymorphist's Jest: [needs:other] each creature target player controls loses all abilities and becomes a 1/1 blue Frog until end of turn.
    // Boneyard Scourge: [needs:other] "Whenever a Dragon you control dies while this card is in your graveyard" (only any-creature version), returning it to the battlefield.
    // Niv-Mizzet, Dracogenius: [needs:other] "Whenever Niv-Mizzet deals damage to a player" (DealsDamageToOpponent misses you).
    // Monastery Siege: [needs:cost] Dragons: opponents' spells that target you or your permanents cost {2} more; Khans' draw-step loot.
    // Orator of Ojutai: [needs:cost] optional Dragon reveal as it's cast, remembered for the enters draw.
    // Crosis, the Purger: [needs:choice] pay {2}{B}, choose a color, that player discards all cards of that color.
    // Spellbound Dragon: [needs:count] +X/+0, X the discarded card's mana value, after a loot.
    // Taj-Nar Swordsmith: [needs:cost] "you may pay {X}" on the enters trigger, then an Equipment with mana value X or less.
    // Leonin Shikari: [needs:other] equip at instant speed on any turn (only instant_equip_your_turn).
    // Kheru Mind-Eater: [needs:zone-cast] that player exiles a card face down; you may look at and play cards exiled with it.
    // Bloodhusk Ritualist: [needs:count] target opponent discards a card for each kick (no discard count from the source's kicks).
    // Righteous Authority: [needs:other] +1/+1 for each card in enchanted creature's controller's hand; that player's extra draw.
    // Tuvasa the Sunlit: [needs:other] "your first enchantment spell each turn" trigger.
    // Myth Unbound: [needs:cost] commander cost reduction per command-zone cast; "commander put into the command zone" trigger.
    // Kruphix's Insight: [needs:other] reveal six, up to three enchantment cards to hand, the rest to the graveyard.
    // Borderland Explorer: [needs:choice][needs:multiplayer] each player may discard, then each who did may search for a basic land.
    // Gyrus, Waker of Corpses: [needs:copy] enters with counters equal to mana spent; attacking exiled-card token copy exiled at end of combat.
    // Isolated Watchtower: [needs:other] scry 1, reveal top, basic land onto the battlefield; "opponent controls at least two more lands" activation limit.
    // Yuriko, the Tiger's Shadow: [needs:cost] commander ninjutsu; Ninja hit reveal, each opponent loses the card's mana value.
    // Lightform: [needs:other] becomes an Aura, manifest the top card and attach to it.
    // Cloudform: [needs:other] becomes an Aura, manifest the top card and attach to it.
    // Treasure Hunt: [needs:other] reveal until a nonland card, all revealed cards to hand.
    // Predict: [needs:other] choose a card name, target player mills one.
    // Yennett, Cryptic Sovereign: [needs:zone-cast] free cast of the revealed top card if its mana value is odd, else draw.
    // Dream Cache: [needs:choice] two cards from hand both on top or both on the bottom.
    // Duskmantle Seer: [needs:other] each player reveals their top card, loses its mana value in life, puts it in hand.
    // Skull Storm: [needs:other] each opponent who can't sacrifice a creature loses half their life (commander copies exist).
    // Thousand Winds: [needs:other] return all OTHER TAPPED creatures to hand (no tapped test in lane mass).
    // Rayami, First of the Fallen: [needs:counters] blood-counter exile replacement and keyword sharing.
    // Thought Sponge: [needs:count] counters equal to the greatest number of cards one opponent drew this turn.
    // Vesuvan Shapeshifter: [needs:copy] copy as it enters or is turned face up, with a turn-face-down upkeep trigger.
    // Silumgar Assassin: [needs:other] megamorph; "creatures with greater power can't block it".
    // Skyfire Phoenix: [needs:zone-cast] "When you cast your commander" from the graveyard.
    // Curse of Fool's Wisdom: [needs:other][needs:multiplayer] enchant player; "Whenever enchanted player draws a card"; madness.
    // Nightshade Assassin: [needs:madness][needs:count] reveal X black cards.
    // Gorgon Recluse: [needs:madness][needs:other] blocks or becomes blocked by a nonblack creature: destroy at end of combat.
    // Mass Diminish: [needs:other][needs:multiplayer] until your next turn base 1/1 for target player's creatures.
    // Heart-Piercer Manticore: [needs:copy] embalm; reflexive damage equal to the sacrificed creature's power.
    // Emmara Tandris: [needs:other] prevent all damage to creature tokens you control.
    // Coward // Killer: [needs:other] time travel; Killer's "each other creature that shares a creature type with it".
    // The War Doctor: [needs:other] phase-out / cards-exiled-from-anywhere counter trigger; exile-instead rider.
    // Clockspinning: [needs:choice] choose a counter kind on a permanent or suspended card, remove or add one.
    // The Girl in the Fireplace: [needs:token=1/1 white Human Noble creature token with vanishing 3 and "Prevent all damage that would be dealt to this token."][needs:token=2/2 white Horse creature token with "Doctors you control have horsemanship."] time travel.
    // Idris, Soul of the TARDIS: [needs:other] imprint gaining the exiled artifact's activated and triggered abilities.
    // Rotating Fireplace: [needs:other] time travel.
    // Enterprising Scallywag: [needs:other] "if you descended this turn" (no descend record).
    // Azure Fleet Admiral: [needs:other] "can't be blocked by creatures the monarch controls".
    // Departed Deckhand: [needs:other] sacrifice when targeted by a spell; "can't be blocked except by Spirits".
    // Arm-Mounted Anchor: [needs:cost][needs:branch] conditional equip discount; "discard two cards unless you discard a Pirate card".
    // Malcolm, Keen-Eyed Navigator: [needs:count][needs:multiplayer] a Treasure for each opponent dealt damage by your Pirates.
    // Merchant Raiders: [needs:other] tap up to one target creature; it doesn't untap while you control this creature.
    // Oathsworn Vampire: [needs:zone-cast] cast from your graveyard if you gained life this turn.
    // Voldaren Estate: [needs:cost] Vampire-only mana; Blood token ability costs {1} less per Vampire.
    // March of the Canonized: [needs:token=1/1 white Vampire creature token with lifelink][needs:token=4/3 white and black Vampire Demon creature token with flying] devotion to white and black.
    // Sorin, Lord of Innistrad: [needs:token=1/1 black Vampire creature token with lifelink] +1/+0 emblem; -6 return each card put into a graveyard this way.
    // Master of Dark Rites: [needs:cost] {B}{B}{B} spendable only on Vampire, Cleric and/or Demon spells.
    // Redemption Choir: [needs:other] coven (three or more different powers) on an enters-or-attacks reanimation.
    // Deeproot Historian: [needs:zone-cast] Merfolk and Druid cards in your graveyard have retrace.
    // Xolatoyac, the Smiling Flood: [needs:counters] flood counters making a land an Island; untap each permanent with a counter.
    // Merfolk Cave-Diver: [needs:other] "Whenever a creature you control explores".
    // Singer of Swift Rivers: [needs:cost] cast Merfolk spells as though they had flash; shield counter on another target creature.
    // Temple Altisaur: [needs:other] prevent all but 1 of damage to another Dinosaur you control.
    // From the Rubble: [needs:other] chosen type; return target creature card with a finality counter (no reanimate-with-finality).
    // Marauding Raptor: [needs:branch] deals 2 damage to each other creature that enters; +2/+0 if a Dinosaur was dealt damage this way.
    // Bronzebeak Foragers: [needs:multiplayer][needs:other] one exile target per opponent until it leaves; {X}{W} to graveyard by mana value X.
    // Deathgorge Scavenger: [needs:branch] exile a graveyard card: life if a creature card, +1/+1 if not.
    // Savage Stomp: [needs:cost] {2} less if it targets a Dinosaur you control.
    // Wrathful Raptors: [needs:other] "Whenever a Dinosaur you control is dealt damage, it deals that much damage to any target that isn't a Dinosaur".
    // Shifting Ceratops: [needs:choice] "your choice of reach, trample, or haste" on an activated ability's resolution.
    // Duskana, the Rage Mother: [needs:count] creatures with base power and toughness 2/2.
    // Mastery of the Unseen: [needs:other] "Whenever a permanent you control is turned face up"; manifest as an activated ability.
    // Boltbender: [needs:other] disguise; choose new targets for any number of other spells and abilities.
    // Veiled Ascension: [needs:other] cloak; face-down creatures enter with a flying counter.
    // Experiment Twelve: [needs:other] disguise; "this or another creature you control is turned face up".
    // Showstopping Surprise: [needs:other] turn target face-down creature face up, then damage equal to its power to each other creature.
    // Hidden Dragonslayer: [needs:other] megamorph.
    // Innocuous Researcher: [needs:multiplayer][needs:count] parley; optional land untap with a can't-cast rider.
    // Follow the Bodies: [needs:copy] gravestorm.
    // Serene Sleuth: [needs:count] investigate for each goaded creature you control, then ungoad them.
    // Tezzeret, Betrayer of Flesh: [needs:cost] first artifact ability each turn costs {2} less; discard-unless-artifact; -2 animation.
    // Tangletrove Kelp: [needs:other] other Clues become 6/6 Plant creatures each combat.
    // Armed with Proof: [needs:other] Clues you control are Equipment with "+2/+0" and equip {2}.
    // Case of the Shifting Visage: [needs:copy] solved: copy each nonlegendary creature spell you cast.
    // Charnel Serenade: [needs:zone-cast] suspend; exile itself with three time counters after resolving.
    // Watcher of Hours: [needs:zone-cast] suspend; "remove a time counter while it's exiled" trigger.
    // Ephara's Dispersal: [needs:cost] {2} less if it targets an attacking creature (only IfTargetsTapped).
    // Sierra, Nuka's Biggest Fan: [needs:multiplayer] "one or more creatures deal combat damage to a player" once per player; Food sacrifice pump by quest counters.
    // Vault 11: Voter's Dilemma: [needs:choice][needs:multiplayer] secret creature votes.
    // Mysterious Stranger: [needs:random][needs:copy] one target per graveyard, random copy cast free.
    // Battle of Hoover Dam: [needs:other] NCR return with a finality counter (no reanimate-with-finality).
    // V.A.T.S.: [needs:other] any number of target creatures with equal toughness.
    // Butch DeLoria, Tunnel Snake: [needs:count][needs:counters] +1/+1 per other Rogue and/or Snake; menace counter and Rogue type.
    // Alpha Deathclaw: [needs:other] fixed "Monstrosity 4" (only MonstrosityX).
    // Rampaging Yao Guai: [needs:other] any number of artifact/enchantment targets with total mana value X or less.
    // Watchful Radstag: [needs:copy] "Whenever this creature evolves, create a token that's a copy of it".
    for name in [
        "Fertilid",
        "Wickerbough Elder",
        "Wolfbriar Elemental",
        "Helitrooper",
        "Barret, Avalanche Leader",
        "Drown in Dreams",
        "Restore",
        "Gleaming Overseer",
        "Aethersquall Ancient",
        "Sun Droplet",
        "Bone Miser",
        "Burning Vengeance",
        "Palace Siege",
        "Godo, Bandit Warlord",
        "Coralhelm Commander",
        "Bellowing Aegisaur",
        "Vault 75: Middle School",
        "Otepec Huntmaster",
        "Great Whale",
        "Null Elemental Blast",
        "Starnheim Courser",
        "Aegis Angel",
        "Fleeting Spirit",
        "Putrid Imp",
        "Oona's Prowler",
        "Surrak, the Hunt Caller",
        "Cemetery Recruitment",
        "Dire Tactics",
        "Shroofus Sproutsire",
        "Trickster Mage",
    ] {
        supported(name);
    }
}

// ---- Park harvest ----

#[test]
fn great_whale_untaps_seven_lands() {
    supported("Great Whale");
    let mut g = game2();
    let before = untapped_lands(&g, 0);
    let c = hand(&mut g, 0, "Great Whale");
    cast_with(&mut g, c, first);
    assert_eq!(named(&g, 0, "Great Whale").len(), 1);
    assert_eq!(untapped_lands(&g, 0), before, "the seven paid lands untap");
}

#[test]
fn null_elemental_blast_hits_only_multicolored_things() {
    supported("Null Elemental Blast");
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let gold = put(&mut g, 1, "Bello, Bard of the Brambles");
    let mono = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Null Elemental Blast");
    act(&mut g, Action::CastModal(c, 1));
    let offered = object_targets(&g);
    assert!(offered.contains(&gold) && !offered.contains(&mono));
    act(&mut g, Action::Target(obj(gold)));
    settle(&mut g);
    assert_eq!(g.obj(gold).zone, Zone::Graveyard);
    // The counter mode: the commander (red and green) on the stack.
    put(&mut g, 0, "Sol Ring");
    let cmd = commander(&g, 0);
    act(&mut g, Action::Cast(cmd));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Null Elemental Blast");
    act(&mut g, Action::CastModal(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&cmd) && !offered.contains(&bears));
    act(&mut g, Action::Target(obj(cmd)));
    settle(&mut g);
    assert_ne!(g.obj(cmd).zone, Zone::Battlefield, "countered");
}

#[test]
fn starnheim_courser_discounts_artifacts_and_enchantments() {
    supported("Starnheim Courser");
    let mut g = game2();
    put(&mut g, 0, "Starnheim Courser");
    let before = untapped_lands(&g, 0);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(untapped_lands(&g, 0), before - 2, "creatures pay full price");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before - 2, "{{1}} less: free");
}

#[test]
fn aegis_angel_keeps_another_permanent_indestructible_while_you_control_it() {
    supported("Aegis Angel");
    let mut g = game_with(2, 8);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Aegis Angel");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        if offered.is_empty() && matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        pick(vec![obj(bears)])(g)
    });
    assert!(!offered.contains(&c), "another");
    let m = hand(&mut g, 0, "Murder");
    cast_at(&mut g, m, &[obj(bears)]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "indestructible");
    let m = hand(&mut g, 0, "Murder");
    cast_at(&mut g, m, &[obj(c)]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let m = hand(&mut g, 0, "Murder");
    cast_at(&mut g, m, &[obj(bears)]);
    assert_eq!(
        g.obj(bears).zone,
        Zone::Graveyard,
        "only while you control the Angel"
    );
}

#[test]
fn fleeting_spirit_exiles_three_for_first_strike_and_blinks_for_a_discard() {
    supported("Fleeting Spirit");
    let mut g = game2();
    let s = put(&mut g, 0, "Fleeting Spirit");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    let gy = g.players[0].graveyard[0];
    act(&mut g, Action::ActivateWith(s, 0, gy));
    settle(&mut g);
    assert!(kw(&g, s, Keywords::FIRST_STRIKE));
    assert!(g.players[0].graveyard.is_empty(), "three exiled");
    let c = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(s, 1, c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "discarded");
    assert!(named(&g, 0, "Fleeting Spirit").is_empty(), "exiled");
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Fleeting Spirit").len(), 1, "back at the end step");
}

#[test]
fn putrid_imp_flies_for_a_discard_and_grows_but_cant_block_at_threshold() {
    supported("Putrid Imp");
    let mut g = game2();
    let imp = put(&mut g, 0, "Putrid Imp");
    assert_eq!(pt(&g, imp), (1, 1));
    assert!(!kw(&g, imp, Keywords::CANT_BLOCK));
    let c = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(imp, 0, c));
    settle(&mut g);
    assert!(kw(&g, imp, Keywords::FLYING));
    for _ in 0..6 {
        graveyard(&mut g, 0, "Plains");
    }
    assert_eq!(pt(&g, imp), (2, 2), "seven cards");
    assert!(kw(&g, imp, Keywords::CANT_BLOCK));
}

#[test]
fn oonas_prowler_can_be_shrunk_by_any_player() {
    supported("Oona's Prowler");
    let mut g = game_n(4);
    let p = put(&mut g, 0, "Oona's Prowler");
    let c = hand(&mut g, 2, "Plains");
    let mut guard = 0;
    while g.pending != Pending::Priority(2) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::ActivateWith(p, 0, c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "seat 2 discarded its own card");
    assert_eq!(pt(&g, p), (1, 1));
}

#[test]
fn surrak_hastes_a_creature_when_your_power_totals_eight() {
    supported("Surrak, the Hunt Caller");
    let to_combat = |g: &mut Game, want: ObjId| {
        let mut guard = 0;
        while g.step != Step::DeclareAttackers && !matches!(g.pending, Pending::DeclareAttackers(_)) {
            guard += 1;
            assert!(guard < 200, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::ChooseTarget(_) | Pending::Decide(_) => pick(vec![obj(want)])(g),
                _ => Action::PassPriority,
            };
            act(g, a);
        }
    };
    for (others, hasty) in [(1, true), (0, false)] {
        let mut g = game2();
        put(&mut g, 0, "Surrak, the Hunt Caller");
        for _ in 0..others {
            put(&mut g, 0, "Grizzly Bears");
        }
        let fresh = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, fresh, first);
        to_combat(&mut g, fresh);
        assert_eq!(kw(&g, fresh, Keywords::HASTE), hasty, "{others} Bears");
    }
}

#[test]
fn cemetery_recruitment_draws_for_a_zombie() {
    supported("Cemetery Recruitment");
    for (name, extra) in [("Diregraf Ghoul", 1), ("Grizzly Bears", 0)] {
        let mut g = game2();
        let back = graveyard(&mut g, 0, name);
        let c = hand(&mut g, 0, "Cemetery Recruitment");
        let n = g.players[0].hand.len();
        cast_at(&mut g, c, &[obj(back)]);
        assert_eq!(g.obj(back).zone, Zone::Hand);
        assert_eq!(g.players[0].hand.len(), n + extra, "{name}");
    }
}

#[test]
fn dire_tactics_costs_toughness_without_a_human() {
    supported("Dire Tactics");
    for (human, loss) in [(false, 2), (true, 0)] {
        let mut g = game2();
        if human {
            put(&mut g, 0, "Champion of the Parish");
        }
        let bears = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Dire Tactics");
        cast_at(&mut g, c, &[obj(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        assert_eq!(life(&g), vec![40 - loss, 40], "a Human: {human}");
    }
}

#[test]
fn shroofus_makes_saprolings_for_saproling_combat_damage() {
    supported("Shroofus Sproutsire");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Shroofus Sproutsire");
    attack_with(&mut g, &[s], 2, first);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1, "that many: 1");
}

#[test]
fn trickster_mage_may_tap_or_untap_an_artifact_creature_or_land() {
    supported("Trickster Mage");
    let mut g = game2();
    let m = put(&mut g, 0, "Trickster Mage");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(m, 0, c));
    act(&mut g, Action::Target(obj(ring)));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::May)) {
            asked = true;
            Action::Yes
        } else {
            first(g)
        }
    });
    assert!(asked && g.obj(ring).tapped && g.obj(m).tapped);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}
