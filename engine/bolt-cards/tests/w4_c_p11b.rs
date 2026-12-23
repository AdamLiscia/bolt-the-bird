//! Push 4, engine lane P11b. Scripts in src/scripts/w4_c_p11b.rs. Helpers copied from tests/w4_c_p11.rs.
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

/// Passes until it's `q`'s priority.
fn priority_to(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

fn t(id: ObjId) -> Action {
    Action::Target(obj(id))
}

fn at(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Chooses `a` if a choice is asked (a lone legal target may be taken without asking).
fn choose(g: &mut Game, a: Action) {
    if !matches!(g.pending, Pending::Priority(_)) {
        act(g, a);
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// A Treasure token for `p`.
fn treasure(g: &mut Game, p: usize) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .unwrap();
    g.add_card(p, def, Zone::Battlefield)
}

/// A planeswalker with 3 loyalty for `p`.
fn jace(g: &mut Game, p: usize) -> ObjId {
    let id = put(g, p, "Jace, the Mind Sculptor");
    g.objects[id.0 as usize].loyalty = 3;
    id
}

/// Moves `id` between its owner's graveyard and exile, as an effect would: a new object.
fn relocate(g: &mut Game, id: ObjId, to: Zone) {
    let owner = g.obj(id).owner;
    g.exile.retain(|&c| c != id);
    g.players[owner].graveyard.retain(|&c| c != id);
    match to {
        Zone::Exile => g.exile.push(id),
        Zone::Graveyard => g.players[owner].graveyard.push(id),
        _ => unreachable!(),
    }
    g.objects[id.0 as usize].zone = to;
    g.objects[id.0 as usize].zcc += 1;
}

/// Player 0's Lightning Bolt at `target`.
fn bolt(g: &mut Game, target: Target) {
    let card = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(card));
    act(g, Action::Target(target));
    settle(g);
}

fn has_all(offered: &[ObjId], yes: &[ObjId], no: &[ObjId]) {
    for (i, x) in yes.iter().enumerate() {
        assert!(offered.contains(x), "yes[{i}] isn't offered");
    }
    for (i, x) in no.iter().enumerate() {
        assert!(!offered.contains(x), "no[{i}] is offered");
    }
}

/// The first of `answers` that's offered, else the first legal action.
fn want(answers: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        answers.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Passes until a player has to choose something.
fn to_choice(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) {
        assert!(
            !g.items.is_empty() || !g.triggered.is_empty(),
            "nothing left to choose for"
        );
        act(g, Action::PassPriority);
    }
}

/// Player 0 casts `name` and it enters; for a modal trigger, `mode` is chosen. Stops at the targets.
fn enter(g: &mut Game, name: &str, mode: Option<u8>) -> ObjId {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    to_choice(g);
    if let Some(m) = mode {
        act(g, Action::Mode(m));
    }
    card
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn walker(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = 4;
    id
}

/// Attaches the Equipment `what` to `to`.
fn arm(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

/// Player 0 attacks seat `q` with `who`; stops once the attacks are declared.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &x in who {
        let a = Action::AttackPlayer(x, q);
        act(g, if can(g, a) { a } else { Action::Attack(x) });
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn every_lane_w4_c_p11b_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P11B_SCRIPTED {
        supported(name);
    }
}

#[test]
fn damage_control_crew_repairs_a_card_of_four_or_more_or_impounds() {
    let mut g = game2();
    let dragon = graveyard(&mut g, 0, "Shivan Dragon");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Shivan Dragon");
    enter(&mut g, "Damage Control Crew", Some(0));
    has_all(&object_targets(&g), &[dragon, angel], &[bears, theirs]);
    act(&mut g, t(dragon));
    settle(&mut g);
    assert_eq!(zone(&g, dragon), Zone::Hand);
    let ring = put(&mut g, 1, "Sol Ring");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    enter(&mut g, "Damage Control Crew", Some(1));
    has_all(&object_targets(&g), &[ring, anthem], &[angel]);
    act(&mut g, t(anthem));
    settle(&mut g);
    assert_eq!(
        (zone(&g, anthem), zone(&g, ring)),
        (Zone::Exile, Zone::Battlefield)
    );
}

#[test]
fn deathmark_destroys_a_green_or_white_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let card = hand(&mut g, 0, "Deathmark");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[bears, angel], &[dragon, anthem]);
    act(&mut g, t(angel));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn devout_decree_exiles_a_red_planeswalker_and_scries() {
    let mut g = game2();
    let chandra = walker(&mut g, 1, "Chandra, Torch of Defiance");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let jace = jace(&mut g, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Devout Decree");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[chandra, dragon], &[jace, bears]);
    act(&mut g, t(chandra));
    to_choice(&mut g); // the scry
    assert_eq!(zone(&g, chandra), Zone::Exile);
    settle(&mut g);
}

#[test]
fn embrace_oblivion_sacrifices_and_destroys_a_spacecraft() {
    let mut g = game_n(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let craft = put(&mut g, 2, "Uthros Research Craft");
    let copter = put(&mut g, 2, "Smuggler's Copter");
    let anthem = put(&mut g, 0, "Glorious Anthem");
    let card = hand(&mut g, 0, "Embrace Oblivion");
    assert!(can(&g, Action::CastWith(card, ring)) && can(&g, Action::CastWith(card, bears)));
    assert!(!can(&g, Action::CastWith(card, anthem)) && !can(&g, Action::Cast(card)));
    act(&mut g, Action::CastWith(card, ring));
    has_all(&object_targets(&g), &[craft, bears], &[copter, anthem]);
    act(&mut g, t(craft));
    settle(&mut g);
    assert_eq!(
        (zone(&g, ring), zone(&g, craft)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn fateshaper_aspirant_returns_a_legend_or_shapes_a_creature() {
    let mut g = game2();
    let krang = graveyard(&mut g, 0, "Krang, Utrom Warlord");
    let hammer = graveyard(&mut g, 0, "Hammer of Purphoros");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    enter(&mut g, "Fateshaper Aspirant", Some(0));
    has_all(&object_targets(&g), &[krang, hammer], &[bears]);
    act(&mut g, t(hammer));
    settle(&mut g);
    assert_eq!(zone(&g, hammer), Zone::Hand);
    let lions = put(&mut g, 0, "Savannah Lions");
    enter(&mut g, "Fateshaper Aspirant", Some(1));
    act(&mut g, t(lions));
    settle(&mut g);
    assert_eq!(g.obj(lions).counters, 1);
    assert!(has(&g, lions, Keywords::VIGILANCE) && has(&g, lions, Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, lions, Keywords::VIGILANCE) && !has(&g, lions, Keywords::INDESTRUCTIBLE));
}

#[test]
fn four_players_flourishing_grapple_strips_a_creature_and_bites_it() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Serra Angel");
    let angel = put(&mut g, 2, "Serra Angel");
    let dragon = put(&mut g, 3, "Shivan Dragon");
    let green = put(&mut g, 1, "Llanowar Elves");
    let card = hand(&mut g, 0, "Flourishing Grapple");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[angel, dragon], &[mine, green, bears]);
    act(&mut g, t(angel));
    has_all(&object_targets(&g), &[bears, mine], &[angel, green]);
    act(&mut g, t(bears));
    settle(&mut g);
    assert_eq!((zone(&g, angel), g.obj(angel).damage), (Zone::Battlefield, 2));
    assert!(!has(&g, angel, Keywords::FLYING) && !has(&g, angel, Keywords::VIGILANCE));
    assert!(has(&g, mine, Keywords::FLYING) && has(&g, dragon, Keywords::FLYING));
    assert_eq!((g.power(angel), g.toughness(angel)), (4, 4));
    turn_of(&mut g, 4, 1);
    assert!(has(&g, angel, Keywords::FLYING), "until end of turn");
}

#[test]
fn four_players_flourishing_grapple_silences_a_planeswalker() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    let chandra = walker(&mut g, 2, "Chandra, Torch of Defiance");
    let other = jace(&mut g, 2);
    turn_of(&mut g, 5, 2);
    assert!(can(&g, Action::Loyalty(chandra, 0)));
    let card = hand(&mut g, 0, "Flourishing Grapple");
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(card));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = first(&g); // only one legal target for each word
        act(&mut g, a);
    }
    settle(&mut g);
    assert_eq!(g.pending, Pending::Priority(2));
    assert_eq!(g.obj(chandra).loyalty, 2, "dealt 2");
    assert!((0..4).all(|n| !can(&g, Action::Loyalty(chandra, n))));
    assert!(can(&g, Action::Loyalty(other, 0)));
}

#[test]
fn gallant_strike_destroys_toughness_four_or_cycles() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Gallant Strike");
    let second = hand(&mut g, 0, "Gallant Strike");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[dragon, angel], &[bears]);
    act(&mut g, t(dragon));
    settle(&mut g);
    assert_eq!(zone(&g, dragon), Zone::Graveyard);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(second, 0));
    settle(&mut g);
    assert_eq!((zone(&g, second), g.players[0].hand.len()), (Zone::Graveyard, n));
}

#[test]
fn gravkill_exiles_a_creature_or_spacecraft() {
    let mut g = game2();
    let craft = put(&mut g, 1, "Uthros Research Craft");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let copter = put(&mut g, 1, "Smuggler's Copter");
    let card = hand(&mut g, 0, "Gravkill");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[craft, bears], &[copter]);
    act(&mut g, t(craft));
    settle(&mut g);
    assert_eq!(zone(&g, craft), Zone::Exile);
}

#[test]
fn broodheart_engine_surveils_and_returns_a_vehicle() {
    let mut g = game2();
    let engine = put(&mut g, 0, "Broodheart Engine");
    let copter = graveyard(&mut g, 0, "Smuggler's Copter");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let craft = graveyard(&mut g, 0, "Uthros Research Craft");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        (g.turn, g.step) == (5, Step::Upkeep) && !g.items.is_empty()
    });
    to_choice(&mut g);
    assert_eq!(g.pending, Pending::Decide(0), "surveil 1");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(engine, 0));
    has_all(&object_targets(&g), &[copter, bears], &[craft, theirs]);
    act(&mut g, t(copter));
    assert!(!can(&g, Action::Activate(engine, 0)));
    settle(&mut g);
    assert_eq!(
        (zone(&g, copter), zone(&g, engine)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn coeurl_taps_a_nonenchantment_creature() {
    let mut g = game2();
    let coeurl = put(&mut g, 0, "Coeurl");
    let ram = put(&mut g, 1, "Nyx-Fleece Ram");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(coeurl, 0));
    has_all(&object_targets(&g), &[bears, coeurl], &[ram]);
    act(&mut g, t(bears));
    settle(&mut g);
    assert!(g.obj(bears).tapped && g.obj(coeurl).tapped && !g.obj(ram).tapped);
}

#[test]
fn four_players_item_shopkeep_gives_an_equipped_attacker_menace() {
    let mut g = multi(4);
    put(&mut g, 0, "Item Shopkeep");
    let [bears, lions, elves, home] =
        ["Grizzly Bears", "Savannah Lions", "Llanowar Elves", "Serra Angel"].map(|n| put(&mut g, 0, n));
    for x in [bears, lions, home] {
        let sword = put(&mut g, 0, "Bonesplitter");
        arm(&mut g, sword, x);
    }
    attack(&mut g, &[bears, lions, elves], 2);
    to_choice(&mut g);
    has_all(&object_targets(&g), &[bears, lions], &[elves, home]);
    act(&mut g, t(lions));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert!(has(&g, lions, Keywords::MENACE) && !has(&g, bears, Keywords::MENACE));
}

#[test]
fn precise_redaction_counters_a_white_or_black_spell() {
    for (name, ok) in [
        ("Serra Angel", true),
        ("Shivan Dragon", false),
        ("Grizzly Bears", false),
    ] {
        let mut g = game2();
        let spell = hand(&mut g, 0, name);
        let answer = hand(&mut g, 1, "Precise Redaction");
        act(&mut g, Action::Cast(spell));
        priority_to(&mut g, 1);
        assert_eq!(can(&g, Action::Cast(answer)), ok, "{name}");
        if ok {
            act(&mut g, Action::Cast(answer));
            choose(&mut g, t(spell));
            settle(&mut g);
            assert_eq!(zone(&g, spell), Zone::Graveyard);
        }
    }
}

#[test]
fn precise_redaction_reads_the_half_being_cast() {
    // A colorless land's white Omen (CR 715.3b).
    let mut g = game2();
    graveyard(&mut g, 0, "Sol Ring");
    let spell = hand(&mut g, 0, "Ishgard, the Holy See // Faith & Grief");
    let answer = hand(&mut g, 1, "Precise Redaction");
    act(&mut g, Action::CastOmen(spell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = first(&g);
        act(&mut g, a);
    }
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(answer));
    choose(&mut g, t(spell));
    settle(&mut g);
    assert_eq!(zone(&g, spell), Zone::Graveyard);
}

#[test]
fn radiant_strike_destroys_an_artifact_or_tapped_creature() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let tapped = put(&mut g, 1, "Grizzly Bears");
    let untapped = put(&mut g, 1, "Savannah Lions");
    g.objects[tapped.0 as usize].tapped = true;
    let card = hand(&mut g, 0, "Radiant Strike");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[ring, tapped], &[untapped]);
    act(&mut g, t(tapped));
    settle(&mut g);
    assert_eq!(zone(&g, tapped), Zone::Graveyard);
    assert_eq!(life(&g), [43, 40]);
}

#[test]
fn rescue_skiff_returns_an_enchantment() {
    let mut g = game2();
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    enter(&mut g, "Rescue Skiff", None);
    has_all(&object_targets(&g), &[anthem, bears], &[ring, theirs]);
    act(&mut g, t(anthem));
    settle(&mut g);
    assert_eq!(zone(&g, anthem), Zone::Battlefield);
}

#[test]
fn four_players_rescue_skiff_attaches_an_aura_as_its_controller_chooses() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Serra Angel");
    let ring = put(&mut g, 2, "Sol Ring");
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    enter(&mut g, "Rescue Skiff", None);
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, t(pacifism));
        to_choice(&mut g);
    }
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(zone(&g, pacifism), Zone::Graveyard, "not yet");
    assert!(can(&g, Action::Pick(mine)) && can(&g, Action::Pick(theirs)));
    assert!(!can(&g, Action::Pick(ring)));
    act(&mut g, Action::Pick(theirs));
    settle(&mut g);
    assert_eq!(zone(&g, pacifism), Zone::Battlefield);
    assert_eq!(g.obj(pacifism).attached_to.map(|(x, _)| x), Some(theirs));
}

#[test]
fn rescue_skiff_leaves_an_aura_with_nothing_to_enchant() {
    let mut g = game2();
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    enter_all(&mut g, pacifism);
    assert_eq!(zone(&g, pacifism), Zone::Graveyard);
}

/// Casts Rescue Skiff for `card` and lets everything resolve with the first answers.
fn enter_all(g: &mut Game, card: ObjId) {
    let skiff = hand(g, 0, "Rescue Skiff");
    act(g, Action::Cast(skiff));
    run(g, want(vec![t(card)]));
    assert_eq!(zone(g, skiff), Zone::Battlefield);
}

#[test]
fn four_players_rescue_skiff_curses_a_player() {
    let mut g = game_n(4);
    let curse = graveyard(&mut g, 0, "Curse of Opulence");
    let skiff = hand(&mut g, 0, "Rescue Skiff");
    act(&mut g, Action::Cast(skiff));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::Decide(_)) {
            assert!((0..4).all(|q| can(g, Action::ChoosePlayer(q))));
            return Action::ChoosePlayer(2);
        }
        t(curse)
    });
    assert_eq!(zone(&g, curse), Zone::Battlefield);
    assert_eq!(g.obj(curse).enchanted_player, Some(2));
    assert_eq!(g.obj(curse).controller, 0);
}

#[test]
fn four_players_rescue_skiff_returns_animate_dead_with_a_creature_card() {
    let mut g = game_n(4);
    let animate = graveyard(&mut g, 0, "Animate Dead");
    let dragon = graveyard(&mut g, 2, "Shivan Dragon");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let skiff = hand(&mut g, 0, "Rescue Skiff");
    act(&mut g, Action::Cast(skiff));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::Decide(_)) {
            assert!(can(g, Action::Pick(dragon)) && can(g, Action::Pick(bears)));
            return Action::Pick(dragon);
        }
        t(animate)
    });
    assert_eq!(
        (zone(&g, animate), zone(&g, dragon)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(g.obj(dragon).controller, 0);
    assert_eq!(g.obj(animate).attached_to.map(|(x, _)| x), Some(dragon));
    assert_eq!(g.power(dragon), 4);
}

#[test]
fn rescue_skiff_flies_at_ten_counters() {
    let mut g = game2();
    let skiff = put(&mut g, 0, "Rescue Skiff");
    let [one, two] = ["Shivan Dragon", "Shivan Dragon"].map(|n| put(&mut g, 0, n)); // power 5
    act(&mut g, Action::ActivateWith(skiff, 0, one));
    settle(&mut g);
    assert!(!g.types_of(skiff).creature);
    act(&mut g, Action::ActivateWith(skiff, 0, two));
    settle(&mut g);
    assert_eq!(g.obj(skiff).kind_counters, 10);
    assert!(g.types_of(skiff).creature && has(&g, skiff, Keywords::FLYING));
}

#[test]
fn scrounge_for_eternity_returns_a_small_spacecraft_and_makes_a_lander() {
    let mut g = game2();
    let fodder = treasure(&mut g, 0);
    let craft = graveyard(&mut g, 0, "Uthros Research Craft");
    let angel = graveyard(&mut g, 0, "Serra Angel"); // mana value 5
    let dragon = graveyard(&mut g, 0, "Shivan Dragon"); // 6
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Scrounge for Eternity");
    act(&mut g, Action::CastWith(card, fodder));
    has_all(&object_targets(&g), &[craft, angel], &[dragon, ring]);
    act(&mut g, t(craft));
    settle(&mut g);
    assert_eq!(zone(&g, craft), Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn seedship_broodtender_mills_and_returns_a_spacecraft() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Seedship Broodtender");
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), 3);
    let craft = graveyard(&mut g, 0, "Uthros Research Craft");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let copter = graveyard(&mut g, 0, "Smuggler's Copter");
    act(&mut g, Action::Activate(card, 0)); // no {T}: summoning sick is fine
    has_all(&object_targets(&g), &[craft, bears], &[copter]);
    act(&mut g, t(craft));
    settle(&mut g);
    assert_eq!(
        (zone(&g, craft), zone(&g, card)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn four_players_silver_sable_modifies_and_gives_lifelink() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let sable = enter(&mut g, "Silver Sable, Mercenary Leader", None);
    has_all(&object_targets(&g), &[bears, theirs], &[sable]);
    act(&mut g, t(theirs));
    settle(&mut g);
    assert_eq!(g.obj(theirs).counters, 1);
    let [plain, armed, quest] =
        ["Savannah Lions", "Llanowar Elves", "Serra Angel"].map(|n| put(&mut g, 0, n));
    let sword = put(&mut g, 0, "Bonesplitter");
    arm(&mut g, sword, armed);
    g.objects[quest.0 as usize].quest = 1; // any counter modifies it
    g.objects[sable.0 as usize].since_turn = 0;
    attack(&mut g, &[sable], 2);
    to_choice(&mut g);
    has_all(
        &object_targets(&g),
        &[armed, quest],
        &[plain, theirs, bears, sable],
    );
    act(&mut g, t(quest));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert!(has(&g, quest, Keywords::LIFELINK) && !has(&g, armed, Keywords::LIFELINK));
}

#[test]
fn spider_man_may_be_tapped_to_protect_a_nonattacking_creature() {
    for take in [true, false] {
        let mut g = game2();
        let attacker = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Savannah Lions");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        attack(&mut g, &[attacker], 1);
        priority_to(&mut g, 0);
        let spider = hand(&mut g, 0, "Spider-Man, To the Rescue");
        act(&mut g, Action::Cast(spider)); // flash
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => {
                has_all(&object_targets(g), &[home, elves], &[attacker, theirs, spider]);
                t(home)
            }
            _ if take => Action::Yes,
            _ => Action::No,
        });
        assert_eq!(g.obj(spider).tapped, take);
        assert_eq!(has(&g, home, Keywords::INDESTRUCTIBLE), take);
        assert!(!has(&g, elves, Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn surgical_precision_has_both_modes() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Surgical Precision");
    let second = hand(&mut g, 0, "Surgical Precision");
    act(&mut g, Action::CastModal(card, 0));
    has_all(&object_targets(&g), &[dragon, angel], &[bears]);
    act(&mut g, t(angel));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(life(&g), [41, 40]);
    let n = g.players[0].hand.len();
    act(&mut g, Action::CastModal(second, 1));
    settle(&mut g);
    assert_eq!((g.players[0].hand.len(), life(&g)), (n, vec![43, 40]));
}

#[test]
fn unbury_returns_one_creature_card_or_two_that_share_a_type() {
    let mut g = game2();
    let llanowar = graveyard(&mut g, 0, "Llanowar Elves");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Llanowar Elves");
    let card = hand(&mut g, 0, "Unbury");
    let second = hand(&mut g, 0, "Unbury");
    assert!(!can(&g, Action::CastModal(card, 1)), "no pair");
    let fyndhorn = graveyard(&mut g, 0, "Fyndhorn Elves");
    act(&mut g, Action::CastModal(card, 1));
    has_all(&object_targets(&g), &[llanowar, fyndhorn], &[bears]);
    act(&mut g, t(fyndhorn));
    choose(&mut g, t(llanowar));
    settle(&mut g);
    assert_eq!((zone(&g, llanowar), zone(&g, fyndhorn)), (Zone::Hand, Zone::Hand));
    act(&mut g, Action::CastModal(second, 0));
    choose(&mut g, t(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn white_widow_grows_up_to_two_creatures_or_returns_a_card() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let card = graveyard(&mut g, 0, "Grizzly Bears");
    enter(&mut g, "White Widow, Free Agent", Some(0));
    assert!(can(&g, Action::No), "up to two");
    act(&mut g, t(bears));
    act(&mut g, t(theirs));
    settle(&mut g);
    assert_eq!((g.obj(bears).counters, g.obj(theirs).counters), (1, 1));
    let old = named(&g, 0, "White Widow, Free Agent")[0];
    g.objects[old.0 as usize].controller = 1; // out of the legend rule's way
    enter(&mut g, "White Widow, Free Agent", Some(1));
    has_all(&object_targets(&g), &[ring, anthem], &[card]);
    act(&mut g, t(ring));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn heartless_act_destroys_only_a_creature_without_counters() {
    let mut g = game2();
    let clean = put(&mut g, 1, "Grizzly Bears");
    let other = put(&mut g, 1, "Shivan Dragon");
    let stunned = put(&mut g, 1, "Serra Angel");
    let timed = put(&mut g, 1, "Savannah Lions");
    g.objects[stunned.0 as usize].stun = 1;
    g.objects[timed.0 as usize].time_counters = 1;
    let card = hand(&mut g, 0, "Heartless Act");
    act(&mut g, Action::CastModal(card, 0));
    has_all(&object_targets(&g), &[clean, other], &[stunned, timed]);
    act(&mut g, t(other));
    settle(&mut g);
    assert_eq!(zone(&g, other), Zone::Graveyard);
}

#[test]
fn heartless_act_removes_up_to_three_counters_of_the_casters_choice() {
    // (the counters picked: 0 is +1/+1, 2 is stun; +1/+1 left, stun left)
    let cases: [(&[u8], i32, i32); 3] = [(&[0, 0, 0], 1, 1), (&[2, 0], 3, 0), (&[], 4, 1)];
    for (picks, plus, stun) in cases {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        g.objects[angel.0 as usize].counters = 4;
        g.objects[angel.0 as usize].stun = 1;
        let card = hand(&mut g, 0, "Heartless Act");
        act(&mut g, Action::CastModal(card, 1));
        let mut left = picks.iter();
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => t(angel),
            _ => left.next().map_or(Action::No, |&k| Action::Mode(k)),
        });
        assert_eq!(
            (g.obj(angel).counters, g.obj(angel).stun),
            (plus, stun),
            "{picks:?}"
        );
    }
}

#[test]
fn rewrite_regrets_returns_a_planeswalker_and_empowers_jace() {
    let mut g = game2();
    let sculptor = graveyard(&mut g, 0, "Jace, the Mind Sculptor");
    let dragon = graveyard(&mut g, 0, "Shivan Dragon");
    let krang = graveyard(&mut g, 0, "Krang, Utrom Warlord");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Rewrite Regrets");
    act(&mut g, Action::Cast(card));
    has_all(&object_targets(&g), &[sculptor, dragon], &[krang, ring]);
    act(&mut g, t(sculptor));
    settle(&mut g);
    assert_eq!(
        (zone(&g, sculptor), g.obj(sculptor).loyalty),
        (Zone::Battlefield, 3)
    );
    let made = tokens(&g, 0, "Jace");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).loyalty, 2);
}

#[test]
fn four_players_tractor_beam_takes_a_spacecraft_and_keeps_it_tapped() {
    let mut g = game_n(4);
    let craft = put(&mut g, 2, "Uthros Research Craft");
    let angel = put(&mut g, 2, "Serra Angel");
    let ring = put(&mut g, 2, "Sol Ring");
    let copter = put(&mut g, 2, "Smuggler's Copter");
    let beam = hand(&mut g, 0, "Tractor Beam");
    act(&mut g, Action::Cast(beam));
    has_all(&object_targets(&g), &[craft, angel], &[ring, copter]);
    act(&mut g, t(craft));
    settle(&mut g);
    assert_eq!(g.obj(craft).controller, 0);
    assert!(g.obj(craft).tapped);
    turn_of(&mut g, 7, 0);
    assert!(g.obj(craft).tapped, "it doesn't untap");
    assert_eq!((zone(&g, beam), g.obj(craft).controller), (Zone::Battlefield, 0));
}

#[test]
fn tractor_beam_falls_off_a_vehicle_that_stops_being_a_creature() {
    let mut g = game2();
    let copter = put(&mut g, 1, "Smuggler's Copter");
    g.objects[copter.0 as usize].animated = Some((3, 3)); // as if crewed
    let beam = hand(&mut g, 0, "Tractor Beam");
    act(&mut g, Action::Cast(beam));
    choose(&mut g, t(copter));
    settle(&mut g);
    assert_eq!((zone(&g, beam), g.obj(copter).controller), (Zone::Battlefield, 0));
    g.objects[copter.0 as usize].animated = None;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, beam), g.obj(copter).controller), (Zone::Graveyard, 1));
}

#[test]
fn four_players_blade_of_the_swarm_buries_an_exiled_card_with_warp() {
    let mut g = game_n(4);
    let hellkite = g.add_card(2, cid("Nova Hellkite"), Zone::Exile);
    let colossus = g.add_card(0, cid("Bygone Colossus"), Zone::Exile);
    let bears = g.add_card(2, cid("Grizzly Bears"), Zone::Exile);
    let in_play = put(&mut g, 2, "Nova Hellkite");
    let dead = graveyard(&mut g, 0, "Nova Hellkite");
    enter(&mut g, "Blade of the Swarm", Some(1));
    has_all(
        &object_targets(&g),
        &[hellkite, colossus],
        &[bears, in_play, dead],
    );
    act(&mut g, t(hellkite));
    settle(&mut g);
    assert_eq!(zone(&g, hellkite), Zone::Library);
    assert_eq!(g.players[2].library.first(), Some(&hellkite), "the bottom");
    let blade = enter(&mut g, "Blade of the Swarm", Some(0));
    settle(&mut g);
    assert_eq!(g.obj(blade).counters, 2);
}
