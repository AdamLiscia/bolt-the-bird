//! Push 4, engine lane P11. Scripts in src/scripts/w4_c_p11.rs. Helpers copied from tests/w3_s18.rs.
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

#[test]
fn every_lane_w4_c_p11_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P11_SCRIPTED {
        supported(name);
    }
}

#[test]
fn goblin_cratermaker_destroys_a_colorless_nonland_permanent() {
    let mut g = game2();
    let morph = hand(&mut g, 0, "Rattleclaw Mystic");
    act(&mut g, Action::CastAlternative(morph)); // face down
    settle(&mut g);
    assert!(g.obj(morph).face_down);
    let goblin = put(&mut g, 0, "Goblin Cratermaker");
    let ring = put(&mut g, 1, "Sol Ring");
    let stolen = put(&mut g, 1, "Mind Stone");
    g.objects[stolen.0 as usize].controller = 0;
    let sifter = put(&mut g, 1, "Sifter of Skulls");
    let token = treasure(&mut g, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let citadel = put(&mut g, 1, "Darksteel Citadel");
    let hammer = put(&mut g, 1, "Hammer of Purphoros");
    act(&mut g, Action::Activate(goblin, 1));
    has_all(
        &object_targets(&g),
        &[ring, stolen, sifter, token, morph],
        &[bears, citadel, hammer, goblin],
    );
    act(&mut g, t(ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(goblin).zone, Zone::Graveyard, "the cost");
    // The other mode.
    let goblin = put(&mut g, 0, "Goblin Cratermaker");
    act(&mut g, Action::Activate(goblin, 0));
    has_all(&object_targets(&g), &[bears, sifter, morph], &[token, citadel]);
    act(&mut g, t(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn goblin_cratermaker_does_nothing_to_a_permanent_that_gained_a_color() {
    let mut g = game2();
    let goblin = put(&mut g, 0, "Goblin Cratermaker");
    let sifter = put(&mut g, 1, "Sifter of Skulls");
    let tam = put(&mut g, 1, "Tam, Mindful First-Year");
    act(&mut g, Action::Activate(goblin, 1));
    choose(&mut g, t(sifter));
    priority_to(&mut g, 1);
    act(&mut g, Action::Activate(tam, 0)); // becomes all colors
    choose(&mut g, t(sifter));
    settle(&mut g);
    assert!(g.colors_of(sifter).iter().all(|&c| c));
    assert_eq!(g.obj(sifter).zone, Zone::Battlefield);
}

#[test]
fn ishgard_returns_artifact_and_enchantment_cards_then_is_played_from_exile() {
    let mut g = game2();
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let hammer = graveyard(&mut g, 0, "Hammer of Purphoros");
    let land = graveyard(&mut g, 0, "Great Furnace");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let ishgard = hand(&mut g, 0, "Ishgard, the Holy See // Faith & Grief");
    act(&mut g, Action::CastOmen(ishgard));
    has_all(&object_targets(&g), &[pacifism, hammer, land], &[bears, theirs]);
    assert!(can(&g, Action::No), "up to two");
    act(&mut g, t(pacifism));
    has_all(&object_targets(&g), &[hammer, land], &[pacifism]);
    act(&mut g, t(land));
    settle(&mut g);
    assert_eq!(g.obj(pacifism).zone, Zone::Hand);
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(hammer).zone, Zone::Graveyard);
    assert_eq!(g.obj(ishgard).zone, Zone::Exile);
    act(&mut g, Action::PlayLand(ishgard));
    assert_eq!(g.obj(ishgard).zone, Zone::Battlefield);
    assert!(g.obj(ishgard).tapped);
}

#[test]
fn secret_tunnel_targets_two_creatures_that_share_a_type() {
    let mut g = game2();
    let tunnel = put(&mut g, 0, "Secret Tunnel");
    let llanowar = put(&mut g, 0, "Llanowar Elves");
    let visionary = put(&mut g, 0, "Elvish Visionary");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Elvish Mystic");
    act(&mut g, Action::Activate(tunnel, 0));
    has_all(&object_targets(&g), &[llanowar, visionary], &[bears, theirs]);
    act(&mut g, t(llanowar));
    choose(&mut g, t(visionary));
    settle(&mut g);
    assert!(has(&g, llanowar, Keywords::UNBLOCKABLE) && has(&g, visionary, Keywords::UNBLOCKABLE));
    assert!(!has(&g, bears, Keywords::UNBLOCKABLE));
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    assert!(!has(&g, llanowar, Keywords::UNBLOCKABLE), "this turn");
}

#[test]
fn secret_tunnel_counts_every_creature_type_and_checks_again() {
    let mut g = game2();
    let tunnel = put(&mut g, 0, "Secret Tunnel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let llanowar = put(&mut g, 0, "Llanowar Elves");
    assert!(!can(&g, Action::Activate(tunnel, 0)), "no pair");
    let changeling = put(&mut g, 0, "Changeling Outcast");
    act(&mut g, Action::Activate(tunnel, 0));
    act(&mut g, t(bears));
    choose(&mut g, t(changeling)); // not the Elf
                                   // It stops being a Bear before the ability resolves: neither target is legal any more.
    g.objects[changeling.0 as usize].def = cid("Llanowar Elves");
    settle(&mut g);
    for c in [bears, changeling, llanowar] {
        assert!(!has(&g, c, Keywords::UNBLOCKABLE));
    }
}

#[test]
fn secret_tunnel_itself_cant_be_blocked() {
    let mut g = game2();
    let tunnel = put(&mut g, 0, "Secret Tunnel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Shivan Dragon");
    g.objects[tunnel.0 as usize].animated = Some((3, 3));
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(tunnel));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(can(
        &g,
        Action::Block {
            blocker,
            attacker: bears
        }
    ));
    assert!(!can(
        &g,
        Action::Block {
            blocker,
            attacker: tunnel
        }
    ));
}

#[test]
fn archenemys_charm_returns_creature_and_planeswalker_cards() {
    let mut g = game2();
    let charm = hand(&mut g, 0, "Archenemy's Charm");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::CastModal(charm, 1)), "one or two");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let jace = graveyard(&mut g, 0, "Jace, the Mind Sculptor");
    act(&mut g, Action::CastModal(charm, 1));
    has_all(&object_targets(&g), &[bears, jace], &[ring, theirs]);
    assert!(!can(&g, Action::No));
    act(&mut g, t(jace));
    assert_eq!(object_targets(&g), [bears]);
    assert!(can(&g, Action::No));
    act(&mut g, t(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(jace).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn archenemys_charm_exiles_or_grows() {
    let mut g = game_with(2, 8);
    let walker = jace(&mut g, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let charm = hand(&mut g, 0, "Archenemy's Charm");
    act(&mut g, Action::CastModal(charm, 0));
    act(&mut g, t(walker));
    settle(&mut g);
    assert_eq!(g.obj(walker).zone, Zone::Exile);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let charm = hand(&mut g, 0, "Archenemy's Charm");
    act(&mut g, Action::CastModal(charm, 2));
    choose(&mut g, t(bears));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(has(&g, bears, Keywords::LIFELINK) && !has(&g, theirs, Keywords::LIFELINK));
}

#[test]
fn destroy_evil_needs_toughness_four_now_and_on_resolution() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let grown = put(&mut g, 1, "Grizzly Bears");
    g.objects[grown.0 as usize].counters = 2;
    let hammer = put(&mut g, 1, "Hammer of Purphoros");
    let evil = hand(&mut g, 0, "Destroy Evil");
    let gasp = hand(&mut g, 1, "Last Gasp"); // -3/-3
    act(&mut g, Action::CastModal(evil, 0));
    has_all(&object_targets(&g), &[dragon, grown], &[bears, hammer]);
    act(&mut g, t(grown));
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(gasp));
    act(&mut g, t(grown));
    settle(&mut g);
    assert_eq!(g.toughness(grown), 1);
    assert_eq!(g.obj(grown).zone, Zone::Battlefield, "no longer a legal target");
    // With nothing in response it's destroyed.
    let evil = hand(&mut g, 0, "Destroy Evil");
    act(&mut g, Action::CastModal(evil, 0));
    choose(&mut g, t(dragon));
    settle(&mut g);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
}

#[test]
fn destroy_evil_destroys_an_enchantment() {
    let mut g = game2();
    let hammer = put(&mut g, 1, "Hammer of Purphoros");
    let eidolon = put(&mut g, 1, "Eidolon of Rhetoric");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let evil = hand(&mut g, 0, "Destroy Evil");
    act(&mut g, Action::CastModal(evil, 1));
    has_all(&object_targets(&g), &[hammer, eidolon], &[bears, ring]);
    act(&mut g, t(eidolon));
    settle(&mut g);
    assert_eq!(g.obj(eidolon).zone, Zone::Graveyard);
}

#[test]
fn hanna_returns_an_aura_or_an_artifact() {
    let mut g = game2();
    let hanna = put(&mut g, 0, "Hanna, Ship's Navigator");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Pacifism");
    assert!(!can(&g, Action::Activate(hanna, 0)));
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(hanna, 0));
    has_all(&object_targets(&g), &[pacifism, ring], &[bears, theirs]);
    act(&mut g, t(pacifism));
    settle(&mut g);
    assert_eq!(g.obj(pacifism).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(g.obj(hanna).tapped);
}

#[test]
fn hidden_hideout_wants_a_counter_of_any_kind() {
    let mut g = game2();
    let hideout = hand(&mut g, 0, "Hidden Hideout");
    act(&mut g, Action::PlayLand(hideout));
    assert!(g.obj(hideout).tapped, "enters tapped");
    g.objects[hideout.0 as usize].tapped = false;
    let plain = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(hideout, 0)));
    let plus = put(&mut g, 0, "Grizzly Bears");
    let stunned = put(&mut g, 0, "Grizzly Bears");
    let flier = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let stone = put(&mut g, 0, "Mind Stone");
    g.objects[plus.0 as usize].counters = 1;
    g.objects[stunned.0 as usize].stun = 1;
    g.objects[flier.0 as usize].keyword_counters = Keywords::FLYING;
    g.objects[theirs.0 as usize].counters = 1;
    g.objects[stone.0 as usize].kind_counters = 1;
    act(&mut g, Action::Activate(hideout, 0));
    has_all(
        &object_targets(&g),
        &[plus, stunned, flier],
        &[plain, theirs, stone],
    );
    act(&mut g, t(stunned));
    settle(&mut g);
    assert!(has(&g, stunned, Keywords::LIFELINK) && !has(&g, plus, Keywords::LIFELINK));
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    assert!(!has(&g, stunned, Keywords::LIFELINK));
}

#[test]
fn hidden_hideout_does_nothing_once_the_counter_is_gone() {
    let mut g = game2();
    let hideout = put(&mut g, 0, "Hidden Hideout");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    act(&mut g, Action::Activate(hideout, 0));
    choose(&mut g, t(bears));
    g.objects[bears.0 as usize].counters = 0;
    settle(&mut g);
    assert!(!has(&g, bears, Keywords::LIFELINK));
}

/// A Hammerhead Tyrant for player 0, and opponents' permanents of mana value 0, 1, 2 and 6.
fn tyrant_table(n: usize) -> (Game, [ObjId; 4]) {
    let mut g = game_n(n);
    put(&mut g, 0, "Hammerhead Tyrant");
    let v = [
        treasure(&mut g, 1),
        put(&mut g, n - 1, "Sol Ring"),
        put(&mut g, n - 1, "Grizzly Bears"),
        put(&mut g, 1, "Shivan Dragon"),
    ];
    (g, v)
}

#[test]
fn hammerhead_tyrant_bounces_up_to_the_spells_mana_value() {
    for n in [2, 4] {
        let (mut g, [token, ring, bears, angel]) = tyrant_table(n);
        let mine = put(&mut g, 0, "Mind Stone");
        let land = put(&mut g, 1, "Darksteel Citadel");
        let spell = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(spell));
        has_all(&object_targets(&g), &[token, ring], &[bears, angel, mine, land]);
        assert!(can(&g, Action::No), "up to one");
        act(&mut g, t(ring));
        settle(&mut g);
        assert!(g.players[n - 1].hand.contains(&ring), "its owner's hand");
        assert_eq!(g.obj(spell).zone, Zone::Battlefield);
        // Mana value 2 reaches the Bears.
        let spell = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(spell));
        has_all(&object_targets(&g), &[token, bears], &[angel]);
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    }
}

#[test]
fn hammerhead_tyrant_counts_x_even_if_the_spell_is_countered() {
    let (mut g, [_, _, bears, angel]) = tyrant_table(2);
    let grasp = hand(&mut g, 0, "Death Grasp"); // {X}{W}{B}
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::CastX(grasp, 4));
    act(&mut g, at(1));
    has_all(&object_targets(&g), &[bears, angel], &[]);
    act(&mut g, t(angel));
    let life = g.players[1].life;
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(counter));
    choose(&mut g, t(grasp));
    settle(&mut g);
    assert_eq!(g.obj(grasp).zone, Zone::Graveyard);
    assert_eq!(g.players[1].life, life, "countered");
    assert_eq!(g.obj(angel).zone, Zone::Hand);
}

#[test]
fn hammerhead_tyrant_uses_the_half_that_was_cast() {
    // Ardenvale Fealty is {1}{W}; Virtue of Loyalty {3}{W}{W}.
    let (mut g, [_, _, bears, angel]) = tyrant_table(2);
    let virtue = hand(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
    act(&mut g, Action::CastOmen(virtue));
    has_all(&object_targets(&g), &[bears], &[angel]);
}

#[test]
fn ruins_of_oran_rief_wants_a_colorless_creature_that_entered_this_turn() {
    let mut g = game2();
    let ruins = hand(&mut g, 0, "Ruins of Oran-Rief");
    act(&mut g, Action::PlayLand(ruins));
    assert!(g.obj(ruins).tapped, "enters tapped");
    g.objects[ruins.0 as usize].tapped = false;
    let old = put(&mut g, 0, "Sifter of Skulls");
    let stolen = put(&mut g, 1, "Sifter of Skulls");
    let turn = g.turn;
    for c in [old, stolen] {
        g.objects[c.0 as usize].entered_turn = turn - 1;
    }
    g.objects[stolen.0 as usize].controller = 0;
    g.objects[stolen.0 as usize].since_turn = turn;
    assert!(!can(&g, Action::Activate(ruins, 0)));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let morph = hand(&mut g, 0, "Rattleclaw Mystic");
    act(&mut g, Action::CastAlternative(morph));
    settle(&mut g);
    let sifter = hand(&mut g, 0, "Sifter of Skulls");
    cast_with(&mut g, sifter, first);
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    act(&mut g, Action::Activate(ruins, 0));
    has_all(&object_targets(&g), &[morph, sifter], &[old, stolen, bears, ring]);
    act(&mut g, t(morph));
    settle(&mut g);
    assert_eq!((g.power(morph), g.toughness(morph)), (3, 3));
}

#[test]
fn quandrix_command_counters_only_an_artifact_or_enchantment_spell() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let command = hand(&mut g, 0, "Quandrix Command");
    assert!(!can(&g, Action::CastModal(command, 3)), "no spell");
    // An enchantment card's Adventure half is an instant spell, not an enchantment spell.
    let virtue = hand(&mut g, 0, "Virtue of Loyalty // Ardenvale Fealty");
    act(&mut g, Action::CastOmen(virtue));
    assert!(!can(&g, Action::CastModal(command, 3)));
    settle(&mut g);
    let before = (g.power(bears), g.toughness(bears));
    let ring = hand(&mut g, 0, "Sol Ring");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(ring));
    assert!(can(&g, Action::CastModal(command, 3)));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, at(1));
    act(&mut g, Action::CastModal(command, 3));
    while !matches!(g.pending, Pending::Priority(_)) {
        assert!(!object_targets(&g).contains(&bolt));
        let a = pick(vec![obj(ring), obj(bears)])(&g);
        act(&mut g, a);
    }
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "countered");
    assert_eq!((g.power(bears), g.toughness(bears)), (before.0 + 2, before.1 + 2));
}

#[test]
fn quandrix_command_bounces_and_shuffles_that_players_cards() {
    let mut g = game_n(4);
    let walker = jace(&mut g, 1);
    let names = ["Grizzly Bears", "Sol Ring", "Pacifism", "Lightning Bolt"];
    let theirs = names.map(|c| graveyard(&mut g, 2, c));
    let others = [0, 1, 3].map(|p| graveyard(&mut g, p, "Grizzly Bears"));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let command = hand(&mut g, 0, "Quandrix Command");
    act(&mut g, Action::CastModal(command, 2));
    has_all(&object_targets(&g), &[walker, bears], &[]);
    act(&mut g, t(walker));
    act(&mut g, at(2));
    has_all(&object_targets(&g), &theirs, &others);
    assert!(can(&g, Action::No), "up to three");
    for (i, &c) in theirs[..3].iter().enumerate() {
        has_all(&object_targets(&g), &theirs[i..], &theirs[..i]);
        act(&mut g, t(c));
    }
    settle(&mut g);
    assert_eq!(g.obj(walker).zone, Zone::Hand);
    assert!(theirs[..3].iter().all(|&c| g.players[2].library.contains(&c)));
    assert_eq!(g.players[2].graveyard, [theirs[3]]);
    assert!(others.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
}

#[test]
fn quandrix_command_still_shuffles_with_no_card_chosen() {
    let mut g = game_n(4);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let command = hand(&mut g, 0, "Quandrix Command");
    act(&mut g, Action::CastModal(command, 5));
    act(&mut g, t(bears));
    let before: Vec<Vec<ObjId>> = (0..4).map(|p| g.players[p].library.clone()).collect();
    act(&mut g, at(2));
    settle(&mut g);
    assert_eq!((g.obj(bears).counters, g.obj(mine).counters), (2, 0));
    let changed: Vec<bool> = (0..4).map(|p| g.players[p].library != before[p]).collect();
    assert_eq!(changed, [false, false, true, false]);
}

#[test]
fn reconstruct_history_returns_one_card_for_each_type() {
    let mut g = game2();
    let hammer = graveyard(&mut g, 0, "Hammer of Purphoros"); // artifact and enchantment
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let gasp = graveyard(&mut g, 0, "Last Gasp");
    let fodder = graveyard(&mut g, 0, "Dragon Fodder");
    let growth = graveyard(&mut g, 0, "Rampant Growth");
    let jace = graveyard(&mut g, 0, "Jace, the Mind Sculptor");
    let karn = graveyard(&mut g, 0, "Karn, the Great Creator");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    // A creature card whose other face is a planeswalker is no planeswalker card.
    let nissa = graveyard(&mut g, 0, "Nissa, Vastwood Seer // Nissa, Sage Animist");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let history = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(history));
    let all = [
        hammer, ring, stone, pacifism, bolt, gasp, fodder, growth, jace, karn,
    ];
    has_all(&object_targets(&g), &all, &[bears, nissa, theirs]);
    act(&mut g, t(hammer));
    has_all(&object_targets(&g), &all[1..], &[hammer]);
    act(&mut g, t(ring)); // so the Hammer is the enchantment
    has_all(&object_targets(&g), &all[4..], &[stone, pacifism]);
    act(&mut g, t(bolt));
    has_all(&object_targets(&g), &all[6..], &[gasp]);
    act(&mut g, t(fodder));
    has_all(&object_targets(&g), &[jace, karn], &[growth]);
    act(&mut g, t(jace));
    settle(&mut g);
    for c in [hammer, ring, bolt, fodder, jace] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
    }
    for c in [stone, pacifism, gasp, growth, karn, bears, nissa] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(history).zone, Zone::Exile);
}

#[test]
fn reconstruct_history_can_leave_any_type_out() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let jace = graveyard(&mut g, 0, "Jace, the Mind Sculptor");
    let history = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(history));
    act(&mut g, t(jace));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(jace).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    // Nothing at all: it's still cast and exiled.
    let mut g = game2();
    let history = hand(&mut g, 0, "Reconstruct History");
    act(&mut g, Action::Cast(history));
    settle(&mut g);
    assert_eq!(g.obj(history).zone, Zone::Exile);
}

#[test]
fn vats_destroys_creatures_with_equal_toughness() {
    let mut g = game2();
    let elves: Vec<ObjId> = (0..15).map(|i| put(&mut g, i % 2, "Llanowar Elves")).collect();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let shrunk = put(&mut g, 1, "Grizzly Bears");
    g.objects[shrunk.0 as usize].counters = -1; // 1/1
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let vats = hand(&mut g, 0, "V.A.T.S.");
    act(&mut g, Action::Cast(vats));
    has_all(&object_targets(&g), &[elves[0], bears, shrunk], &[]);
    act(&mut g, t(elves[0]));
    has_all(&object_targets(&g), &elves[1..], &[bears, elves[0]]);
    act(&mut g, t(shrunk));
    for &m in &elves[1..14] {
        act(&mut g, t(m));
    }
    assert_eq!(object_targets(&g), [elves[14]]);
    act(&mut g, Action::No); // any number
                             // Split second.
    priority_to(&mut g, 1);
    assert!(!can(&g, Action::Cast(bolt)));
    settle(&mut g);
    assert!(elves[..14].iter().all(|&m| g.obj(m).zone == Zone::Graveyard));
    assert_eq!(g.obj(shrunk).zone, Zone::Graveyard);
    assert_eq!(g.obj(elves[14]).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

/// `attacker` attacks seat `q` alone, unblocked; stops at the second main phase.
fn hit(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let at_seat = Action::AttackPlayer(attacker, q);
    let a = if can(g, at_seat) {
        at_seat
    } else {
        Action::Attack(attacker)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(g.active)
    });
}

#[test]
fn hope_of_ghirapur_locks_the_player_it_hit() {
    let mut g = multi(4);
    let hope = put(&mut g, 0, "Hope of Ghirapur");
    let sac = Action::Activate(hope, 0);
    assert!(!can(&g, sac), "nobody was dealt damage");
    let life = g.players[2].life;
    hit(&mut g, hope, 2);
    assert_eq!(g.players[2].life, life - 1);
    let bolts: Vec<ObjId> = (1..4).map(|p| hand(&mut g, p, "Lightning Bolt")).collect();
    let fealty = hand(&mut g, 2, "Virtue of Loyalty // Ardenvale Fealty");
    act(&mut g, sac);
    if !matches!(g.pending, Pending::Priority(_)) {
        assert!(can(&g, at(2)));
        assert!([0, 1, 3].iter().all(|&q| !can(&g, at(q))));
        act(&mut g, at(2));
    }
    assert_eq!(g.obj(hope).zone, Zone::Graveyard, "the cost");
    // In response it can still be cast.
    priority_to(&mut g, 2);
    assert!(can(&g, Action::Cast(bolts[1])) && can(&g, Action::CastOmen(fealty)));
    settle(&mut g);
    for q in [1, 2, 3] {
        priority_to(&mut g, q);
        assert_eq!(can(&g, Action::Cast(bolts[q - 1])), q != 2, "seat {q}");
        assert!(
            !can(&g, Action::CastOmen(fealty)),
            "nor an Adventure's instant half"
        );
    }
    // Still on their own turn: creature spells only.
    let turn = g.turn;
    turn_of(&mut g, turn + 2, 2);
    let (bears, ring) = (hand(&mut g, 2, "Grizzly Bears"), hand(&mut g, 2, "Sol Ring"));
    let morph = hand(&mut g, 2, "Rattleclaw Mystic");
    assert!(can(&g, Action::Cast(bears)) && can(&g, Action::CastAlternative(morph)));
    assert!(!can(&g, Action::Cast(bolts[1])) && !can(&g, Action::Cast(ring)));
    // Until seat 0's next turn.
    turn_of(&mut g, turn + 4, 0);
    priority_to(&mut g, 2);
    assert!(can(&g, Action::Cast(bolts[1])));
}

#[test]
fn hope_of_ghirapur_forgets_the_hit_when_the_turn_ends() {
    let mut g = game2();
    let hope = put(&mut g, 0, "Hope of Ghirapur");
    hit(&mut g, hope, 1);
    assert!(can(&g, Action::Activate(hope, 0)));
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Activate(hope, 0)));
}

#[test]
fn hope_of_ghirapur_stops_free_casts_too() {
    // Bloodbraid Elf's cascade into a noncreature card: nothing to cast.
    let mut g = game2();
    let hope = put(&mut g, 0, "Hope of Ghirapur");
    hit(&mut g, hope, 1);
    act(&mut g, Action::Activate(hope, 0));
    choose(&mut g, at(1));
    settle(&mut g);
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    let elf = hand(&mut g, 1, "Bloodbraid Elf");
    let bolt = g.add_card(1, cid("Lightning Bolt"), Zone::Library);
    let life = g.players[0].life;
    act(&mut g, Action::Cast(elf));
    settle(&mut g);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert_eq!(g.obj(bolt).zone, Zone::Library, "put on the bottom, not cast");
    assert_eq!(g.players[0].life, life);
}

#[test]
fn sorceresss_schemes_returns_an_exiled_card_with_flashback() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let [mine, not_mine, plain, hidden] = [
        (0, "Sevinne's Reclamation"),
        (1, "Sevinne's Reclamation"),
        (0, "Dragon Fodder"),
        (0, "Sevinne's Reclamation"),
    ]
    .map(|(p, c)| g.add_card(p, cid(c), Zone::Exile));
    let zcc = g.obj(hidden).zcc;
    g.face_down_exiled.push((hidden, zcc));
    let schemes = hand(&mut g, 0, "Sorceress's Schemes");
    act(&mut g, Action::Cast(schemes));
    has_all(
        &object_targets(&g),
        &[bolt, mine],
        &[bears, theirs, not_mine, plain, hidden],
    );
    act(&mut g, t(mine));
    let red = g.players[0].pool.len();
    settle(&mut g);
    assert!(g.players[0].hand.contains(&mine));
    assert_eq!(g.players[0].pool.len(), red + 1, "{{R}}");
    // Flashback: it can't return itself, which is being cast; another one can return it later.
    act(&mut g, Action::CastFlashback(schemes));
    if !matches!(g.pending, Pending::Priority(_)) {
        has_all(&object_targets(&g), &[bolt], &[schemes]);
        act(&mut g, t(bolt));
    }
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(schemes).zone, Zone::Exile);
    let second = hand(&mut g, 0, "Sorceress's Schemes");
    act(&mut g, Action::Cast(second));
    choose(&mut g, t(schemes));
    settle(&mut g);
    assert_eq!(g.obj(schemes).zone, Zone::Hand);
}

#[test]
fn sorceresss_schemes_does_nothing_if_the_exiled_card_left() {
    let mut g = game2();
    let mine = g.add_card(0, cid("Sevinne's Reclamation"), Zone::Exile);
    let schemes = hand(&mut g, 0, "Sorceress's Schemes");
    act(&mut g, Action::Cast(schemes));
    choose(&mut g, t(mine));
    relocate(&mut g, mine, Zone::Graveyard);
    let pool = g.players[0].pool.len();
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), pool, "no {{R}}");
}

#[test]
fn needle_drop_wants_something_dealt_damage_this_turn() {
    let mut g = game_with(4, 8);
    let drop = hand(&mut g, 0, "Needle Drop");
    let mut kinds = Vec::new();
    for _ in 0..2 {
        let p = kinds.len() + 1; // a Jace each (the legend rule)
        kinds.push((put(&mut g, p, "Shivan Dragon"), jace(&mut g, p)));
    }
    let [(dragon, walker), (dragon2, walker2)] = kinds[..] else {
        unreachable!()
    };
    assert!(!can(&g, Action::Cast(drop)), "nothing was dealt damage");
    g.objects[walker.0 as usize].loyalty = 5;
    for target in [obj(dragon), obj(walker), Target::Player(2)] {
        bolt(&mut g, target);
    }
    act(&mut g, Action::Cast(drop));
    has_all(&object_targets(&g), &[dragon, walker], &[dragon2, walker2]);
    assert!(can(&g, at(2)) && [0, 1, 3].iter().all(|&q| !can(&g, at(q))));
    let (life, cards) = (g.players[2].life, g.players[0].hand.len());
    act(&mut g, at(2));
    settle(&mut g);
    assert_eq!(g.players[2].life, life - 1);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    // The other two kinds.
    for target in [dragon, walker] {
        let drop = hand(&mut g, 0, "Needle Drop");
        act(&mut g, Action::Cast(drop));
        act(&mut g, t(target));
        settle(&mut g);
    }
    assert_eq!((g.obj(dragon).damage, g.obj(walker).loyalty), (4, 1));
    // Next turn nothing qualifies.
    let drop = hand(&mut g, 0, "Needle Drop");
    let next = g.turn + 1;
    turn_of(&mut g, next, 1);
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(drop)));
}

#[test]
fn needle_drop_draws_nothing_if_its_target_is_gone() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let shift = hand(&mut g, 1, "Cloudshift");
    let drop = hand(&mut g, 0, "Needle Drop");
    bolt(&mut g, obj(dragon));
    act(&mut g, Action::Cast(drop));
    choose(&mut g, t(dragon));
    let cards = g.players[0].hand.len();
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(shift)); // it returns as a new object
    choose(&mut g, t(dragon));
    settle(&mut g);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).damage, 0);
    assert_eq!(g.players[0].hand.len(), cards, "no draw");
}

#[test]
fn the_eldest_reborn_at_four_seats() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    // Each opponent picks: seat 1 the planeswalker, seat 2 the second creature; seat 3 has nothing.
    let (bears1, walker) = (put(&mut g, 1, "Grizzly Bears"), jace(&mut g, 1));
    let (elf2, bears2) = (put(&mut g, 2, "Llanowar Elves"), put(&mut g, 2, "Grizzly Bears"));
    let ring3 = put(&mut g, 3, "Sol Ring");
    for p in 0..4 {
        for c in ["Lightning Bolt", "Sol Ring", "Pacifism"] {
            hand(&mut g, p, c);
        }
    }
    let saga = hand(&mut g, 0, "The Eldest Reborn");
    act(&mut g, Action::Cast(saga));
    let mut askers = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = [walker, bears2];
        let a = l.iter().copied().find(|a| {
            let named = format!("{a:?}");
            want.iter().any(|w| named.contains(&format!("{w:?}")))
        });
        if a.is_some() {
            askers.push(l.len());
        }
        a.unwrap_or(l[0])
    });
    assert_eq!(askers, [2, 2], "seats 1 and 2 each chose from their own two");
    for c in [walker, bears2] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    for c in [mine, bears1, elf2, ring3] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
    // II: one card each, of the opponents.
    let turn = g.turn;
    let discards = |g: &Game| -> Vec<usize> {
        (0..4)
            .map(|p| {
                g.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| ![walker, bears2].contains(&c))
                    .count()
            })
            .collect()
    };
    turn_of(&mut g, turn + 4, 0);
    settle(&mut g);
    let before = discards(&g);
    assert!(before[1] >= 1 && before[2] >= 1 && before[3] >= 1);
    assert_eq!(g.obj(saga).zone, Zone::Battlefield);
    // III: from any graveyard, under your control.
    let ring = graveyard(&mut g, 3, "Sol Ring");
    advance(&mut g, |g| g.turn == turn + 8 && !object_targets(g).is_empty());
    has_all(&object_targets(&g), &[walker, bears2], &[ring]);
    act(&mut g, t(walker));
    settle(&mut g);
    let o = g.obj(walker);
    assert_eq!(
        (o.zone, o.controller, o.owner, o.loyalty),
        (Zone::Battlefield, 0, 1, 3)
    );
    assert_eq!(g.obj(bears2).zone, Zone::Graveyard);
    assert_eq!(g.obj(saga).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn drown_in_the_loch_counts_the_targets_controllers_graveyard() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let elf = put(&mut g, 3, "Llanowar Elves");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..5 {
        graveyard(&mut g, 1, "Sol Ring");
    }
    let loch = hand(&mut g, 0, "Drown in the Loch");
    assert!(
        !can(&g, Action::CastModal(loch, 1)),
        "seat 1's graveyard is nobody else's"
    );
    graveyard(&mut g, 2, "Sol Ring");
    assert!(!can(&g, Action::CastModal(loch, 1)), "one card, mana value 2");
    let second = graveyard(&mut g, 2, "Sol Ring");
    let theirs = put(&mut g, 2, "Shivan Dragon");
    act(&mut g, Action::CastModal(loch, 1));
    if !matches!(g.pending, Pending::Priority(_)) {
        has_all(&object_targets(&g), &[bears], &[elf, mine, theirs]);
        act(&mut g, t(bears));
    }
    // The graveyard shrinks in response.
    relocate(&mut g, second, Zone::Exile);
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    graveyard(&mut g, 2, "Sol Ring");
    let loch = hand(&mut g, 0, "Drown in the Loch");
    act(&mut g, Action::CastModal(loch, 1));
    choose(&mut g, t(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn drown_in_the_loch_counts_a_spells_x() {
    // Death Grasp ({X}{W}{B}) for X 3 has mana value 5.
    for (cards, legal) in [(4, false), (5, true)] {
        let mut g = game2();
        for _ in 0..cards {
            graveyard(&mut g, 0, "Sol Ring");
        }
        let grasp = hand(&mut g, 0, "Death Grasp");
        let loch = hand(&mut g, 1, "Drown in the Loch");
        let life = g.players[1].life;
        act(&mut g, Action::CastX(grasp, 3));
        act(&mut g, at(1));
        priority_to(&mut g, 1);
        assert_eq!(can(&g, Action::CastModal(loch, 0)), legal, "{cards} cards");
        if legal {
            act(&mut g, Action::CastModal(loch, 0));
            choose(&mut g, t(grasp));
            settle(&mut g);
            assert_eq!(g.obj(grasp).zone, Zone::Graveyard);
            assert_eq!(g.players[1].life, life, "countered");
        }
    }
}

#[test]
fn existing_cards_at_the_same_hooks_are_unchanged() {
    // A graveyard filter of the engine's own.
    let mut g = game2();
    let ruin = put(&mut g, 0, "Buried Ruin");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    graveyard(&mut g, 0, "Pacifism");
    g.add_card(0, cid("Sol Ring"), Zone::Exile);
    act(&mut g, Action::Activate(ruin, 0));
    has_all(&object_targets(&g), &[ring, stone], &[]);
    assert_eq!(object_targets(&g).len(), 2);
    // A "whenever you cast" trigger, damage and combat damage, with no card that asks about them.
    let mut g = game2();
    put(&mut g, 0, "Talrand, Sky Summoner");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, at(1));
    settle(&mut g);
    let drakes = g
        .battlefield
        .iter()
        .filter(|&&x| g.def_of(x).name == "Drake")
        .count();
    assert_eq!(drakes, 1);
    hit(&mut g, bears, 1);
    let st = &g.w4c_p11;
    assert!(st.hits.is_empty() && st.damaged.is_empty() && st.locks.is_empty());
}
