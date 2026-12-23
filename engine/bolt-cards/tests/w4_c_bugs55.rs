//! Lane bugs55: an Aura found by a search enters attached to what its controller chooses (CR 303.4f,
//! 303.4g); a creature that lost its abilities has no attack trigger; "This ability triggers only once
//! each turn" is counted as it triggers. Engine in bolt-core/src/game/w4c_bugs55.rs. Table helpers
//! copied from w4_c_bugs8.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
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

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

/// `name` on the battlefield under `p`'s control, attached to `on`.
fn enchant(g: &mut Game, p: usize, name: &str, on: ObjId) -> ObjId {
    let a = hand(g, p, name);
    let z = g.obj(on).zcc;
    assert!(g.put_aura_attached(a, on, z, p), "{name} attaches");
    a
}

fn attached(g: &Game, aura: ObjId, to: ObjId) -> bool {
    g.obj(aura).zone == Zone::Battlefield && g.obj(aura).attached_to == Some((to, g.obj(to).zcc))
}

/// How a test answers: its targets, its other choices (each taken whenever it's offered; else Yes,
/// else No, else the first), and what a returning Aura is attached to.
#[derive(Default)]
struct Plan {
    targets: Vec<ObjId>,
    prefer: Vec<Action>,
    host: Vec<Action>,
}

/// A returning Aura's question: who was asked, the Aura, and what was offered.
type Asked = (usize, ObjId, Vec<Action>);

/// Resolves everything by `plan`; returns the questions about returning Auras.
fn resolve(g: &mut Game, plan: &Plan) -> Vec<Asked> {
    let mut asked: Vec<Asked> = Vec::new();
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::ChooseTarget(_) => plan
                .targets
                .iter()
                .map(|&t| Action::Target(obj(t)))
                .chain([Action::No, Action::PassPriority])
                .find(|a| l.contains(a))
                .unwrap_or(l[0]),
            Pending::Decide(p) => match g.decision {
                Some(
                    Decision::AuraEntersAttachedTo { aura, .. }
                    | Decision::ExiledAuraEntersAttachedTo { aura, .. }
                    | Decision::GraveyardAuraEntersAttachedTo { aura, .. },
                ) => {
                    asked.push((p, aura, l.clone()));
                    let host = plan.host.iter().copied().find(|a| l.contains(a));
                    host.unwrap_or_else(|| panic!("no wanted host in {l:?}"))
                }
                _ => plan
                    .prefer
                    .iter()
                    .copied()
                    .chain([Action::Yes, Action::No])
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0]),
            },
            Pending::Divide(_) => l[0],
            _ if g.items.is_empty() && g.triggered.is_empty() => return asked,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn cast(g: &mut Game, card: ObjId, plan: &Plan) -> Vec<Asked> {
    act(g, Action::Cast(card));
    resolve(g, plan)
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name} is scripted");
}

// ---------------------------------------------------------------- 1. Auras found by a search

/// Seat 0 activates Planar Bridge ("Search your library for a permanent card, put it onto the
/// battlefield, then shuffle") and finds `card`.
fn bridge(g: &mut Game, card: ObjId, host: &[Action]) -> Vec<Asked> {
    supported("Planar Bridge");
    let b = put(g, 0, "Planar Bridge");
    act(g, Action::Activate(b, 0));
    let plan = Plan {
        prefer: vec![Action::Pick(card)],
        host: host.to_vec(),
        ..Plan::default()
    };
    resolve(g, &plan)
}

#[test]
fn a_found_aura_enters_attached_to_what_its_controller_chooses() {
    // CR 303.4f: "... that player chooses what it will enchant as the Aura enters the battlefield."
    for n in [2, 4] {
        for pick in [0, 1] {
            let mut g = multi(n);
            let bears = [
                put(&mut g, 0, "Grizzly Bears"),
                put(&mut g, n - 1, "Grizzly Bears"),
            ];
            let aura = library(&mut g, 0, "Pacifism");
            let asked = bridge(&mut g, aura, &[Action::Pick(bears[pick])]);
            assert_eq!(asked.len(), 1, "{n} seats");
            let (who, what, offered) = &asked[0];
            assert_eq!((*who, *what), (0, aura));
            assert_eq!(offered.len(), 2, "every creature and nothing else: {offered:?}");
            assert!(bears.iter().all(|&b| offered.contains(&Action::Pick(b))));
            assert!(attached(&g, aura, bears[pick]));
            assert_eq!(g.obj(aura).controller, 0);
        }
    }
}

#[test]
fn a_found_aura_with_nothing_to_enchant_stays_in_the_library() {
    // CR 303.4g: "... the Aura remains in its current zone ..."
    for n in [2, 4] {
        let mut g = multi(n);
        let aura = library(&mut g, 0, "Pacifism");
        let cards = g.players[0].library.len();
        assert_eq!(bridge(&mut g, aura, &[]), []);
        assert_eq!(g.obj(aura).zone, Zone::Library, "{n} seats");
        assert_eq!(g.players[0].library.len(), cards);
        assert!(g.players[0].graveyard.is_empty());
        assert_eq!(g.pending, Pending::Priority(0), "the game goes on");
    }
}

#[test]
fn a_found_curse_enchants_the_chosen_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let aura = library(&mut g, 0, "Curse of Opulence");
        let asked = bridge(&mut g, aura, &[Action::ChoosePlayer(n - 1)]);
        assert_eq!(asked[0].2.len(), n, "every player");
        assert_eq!(g.obj(aura).zone, Zone::Battlefield);
        assert_eq!(g.obj(aura).enchanted_player, Some(n - 1));
    }
}

#[test]
fn a_found_animate_dead_returns_the_chosen_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = graveyard(&mut g, n - 1, "Grizzly Bears");
        let elf = graveyard(&mut g, 0, "Elvish Visionary");
        let aura = library(&mut g, 0, "Animate Dead");
        let asked = bridge(&mut g, aura, &[Action::Pick(bear)]);
        assert_eq!(asked[0].2.len(), 2, "{n} seats: {asked:?}");
        assert_eq!((g.obj(bear).zone, g.obj(bear).controller), (Zone::Battlefield, 0));
        assert!(attached(&g, aura, bear));
        assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    }
}

#[test]
fn academy_rector_finds_an_aura() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rector = put(&mut g, 0, "Academy Rector");
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let aura = library(&mut g, 0, "Pacifism");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let plan = Plan {
            targets: vec![rector],
            prefer: vec![Action::Pick(aura)],
            host: vec![Action::Pick(bear)],
        };
        assert_eq!(cast(&mut g, bolt, &plan).len(), 1, "{n} seats");
        assert_eq!(g.obj(rector).zone, Zone::Exile);
        assert!(attached(&g, aura, bear));
    }
}

#[test]
fn zur_finds_an_aura_as_he_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let zur = put(&mut g, 0, "Zur the Enchanter");
        let aura = library(&mut g, 0, "Ethereal Armor");
        attack(&mut g, zur, n - 1);
        let plan = Plan {
            prefer: vec![Action::Pick(aura)],
            host: vec![Action::Pick(zur)],
            ..Plan::default()
        };
        assert_eq!(resolve(&mut g, &plan).len(), 1, "{n} seats");
        assert!(attached(&g, aura, zur));
        assert_eq!(g.power(zur), 2, "1 and the one enchantment");
    }
}

#[test]
fn other_found_cards_enter_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        let ring = library(&mut g, 0, "Sol Ring");
        assert_eq!(bridge(&mut g, ring, &[]), []);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        // Opposition Agent: "exile each card they find", an Aura too.
        let mut g = multi(n);
        put(&mut g, n - 1, "Opposition Agent");
        let aura = library(&mut g, 0, "Pacifism");
        assert_eq!(bridge(&mut g, aura, &[]), []);
        assert_eq!(g.obj(aura).zone, Zone::Exile, "{n} seats");
    }
}

/// Seat 0's `c` attacks `q`, alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    advance_to_attacks(g);
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
}

// ---------------------------------------------------------------- 2. attack triggers that were lost

#[test]
fn a_creature_that_lost_its_abilities_has_no_attack_trigger() {
    for n in [2, 4] {
        for lost in [None, Some("Kenrith's Transformation"), Some("Darksteel Mutation")] {
            let mut g = multi(n);
            let titan = put(&mut g, 0, "Grave Titan");
            if let Some(aura) = lost {
                supported(aura);
                enchant(&mut g, 0, aura, titan);
            }
            let before = zombies(&g);
            attack(&mut g, titan, n - 1);
            resolve(&mut g, &Plan::default());
            let made = zombies(&g) - before;
            assert_eq!(made, if lost.is_some() { 0 } else { 2 }, "{n} seats, {lost:?}");
        }
    }
}

#[test]
fn an_attack_trigger_is_back_once_the_abilities_are() {
    for n in [2, 4] {
        let mut g = multi(n);
        let titan = put(&mut g, 0, "Grave Titan");
        let aura = enchant(&mut g, 0, "Kenrith's Transformation", titan);
        let trophy = hand(&mut g, 0, "Disenchant");
        supported("Disenchant");
        let plan = Plan {
            targets: vec![aura],
            ..Plan::default()
        };
        cast(&mut g, trophy, &plan);
        assert_eq!(g.obj(aura).zone, Zone::Graveyard);
        let before = zombies(&g);
        attack(&mut g, titan, n - 1);
        resolve(&mut g, &Plan::default());
        assert_eq!(zombies(&g) - before, 2, "{n} seats");
    }
}

fn zombies(g: &Game) -> usize {
    g.permanents(0).filter(|&x| g.def_of(x).name == "Zombie").count()
}

// ---------------------------------------------------------------- 3. "triggers only once each turn"

fn count(g: &Game, name: &str) -> usize {
    g.permanents(0).filter(|&x| g.def_of(x).name == name).count()
}

/// Seat 0 casts Opt ("Scry 1") and it alone resolves: what it triggered waits on the stack.
fn opt_resolves(g: &mut Game) {
    let opt = hand(g, 0, "Opt");
    act(g, Action::Cast(opt));
    let mut guard = 0;
    while g.obj(opt).zone != Zone::Graveyard || !matches!(g.pending, Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn a_second_event_the_same_turn_doesnt_trigger_it() {
    // Saheeli: "Whenever you scry or surveil, create a 1/1 ... Thopter ... This ability triggers only
    // once each turn." The same words are in CR 702.179d.
    supported("Saheeli, Consul of Oversight");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Saheeli, Consul of Oversight");
        opt_resolves(&mut g);
        assert_eq!(g.items.len(), 1, "{n} seats: it triggered");
        opt_resolves(&mut g);
        assert_eq!(g.items.len(), 1, "it didn't trigger again");
        resolve(&mut g, &Plan::default());
        assert_eq!(count(&g, "Thopter"), 1);
        opt_resolves(&mut g);
        assert!(g.items.is_empty(), "nor later that turn");
        g.start_turn(4, 1);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        opt_resolves(&mut g);
        assert_eq!(g.items.len(), 1, "each turn, an opponent's too");
        resolve(&mut g, &Plan::default());
        assert_eq!(count(&g, "Thopter"), 2);
    }
}

#[test]
fn countering_the_one_trigger_leaves_none() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saheeli = put(&mut g, 0, "Saheeli, Consul of Oversight");
        opt_resolves(&mut g);
        opt_resolves(&mut g);
        let stifle = hand(&mut g, 0, "Stifle");
        let plan = Plan {
            targets: vec![saheeli],
            ..Plan::default()
        };
        cast(&mut g, stifle, &plan);
        assert_eq!(
            count(&g, "Thopter"),
            0,
            "{n} seats: the second Opt triggered nothing"
        );
        opt_resolves(&mut g);
        assert!(g.items.is_empty(), "it has triggered this turn");
    }
}

#[test]
fn an_additional_time_acts_too() {
    // CR 603.2d: "... determine how many times it should trigger, then that ability triggers that many
    // times."
    supported("Roaming Throne");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Saheeli, Consul of Oversight");
        let throne = put(&mut g, 0, "Roaming Throne");
        g.objects[throne.0 as usize].chosen_type = Some("Human".to_string());
        opt_resolves(&mut g);
        assert_eq!(g.items.len(), 2, "{n} seats");
        opt_resolves(&mut g);
        assert_eq!(g.items.len(), 2, "a later event adds none");
        resolve(&mut g, &Plan::default());
        assert_eq!(count(&g, "Thopter"), 2);
    }
}

#[test]
fn a_source_that_returned_is_new_and_one_that_dies_is_not() {
    supported("G'raha Tia"); // "Whenever one or more other creatures and/or artifacts you control die"
    for n in [2, 4] {
        let mut g = multi(n);
        let saheeli = put(&mut g, 0, "Saheeli, Consul of Oversight");
        opt_resolves(&mut g);
        resolve(&mut g, &Plan::default());
        let shift = hand(&mut g, 0, "Cloudshift");
        let plan = Plan {
            targets: vec![saheeli],
            ..Plan::default()
        };
        cast(&mut g, shift, &plan);
        opt_resolves(&mut g);
        resolve(&mut g, &Plan::default());
        assert_eq!(count(&g, "Thopter"), 2, "{n} seats: a new object (CR 400.7)");

        let mut g = multi(n);
        put(&mut g, 0, "G'raha Tia");
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let plan = Plan {
            targets: vec![bear],
            ..Plan::default()
        };
        let drawn = g.draws_this_turn[0];
        cast(&mut g, bolt, &plan);
        assert_eq!(g.draws_this_turn[0], drawn + 1);
        let wrath = hand(&mut g, 0, "Damnation");
        cast(&mut g, wrath, &Plan::default());
        assert_eq!(g.draws_this_turn[0], drawn + 1, "{n} seats: it triggered already");
    }
}

#[test]
fn do_this_only_once_each_turn_waits_for_the_action() {
    // CR 603.2h: "This ability triggers only if its source's controller has not yet taken the indicated
    // action that turn." Deep Gnome Terramancer: "you may search your library for a Plains card".
    supported("Deep Gnome Terramancer");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Deep Gnome Terramancer");
        library(&mut g, 0, "Plains");
        g.start_turn(4, 1);
        advance(&mut g, |g| {
            g.step == Step::Main1 && g.pending == Pending::Priority(1)
        });
        let before = count(&g, "Plains");
        let mut offered = Vec::new();
        for take in [false, true, true] {
            let growth = hand(&mut g, 1, "Rampant Growth");
            act(&mut g, Action::Cast(growth));
            let mut asked = 0;
            let mut guard = 0;
            loop {
                guard += 1;
                assert!(guard < 100, "stuck at {:?}", g.pending);
                let l = g.legal_actions();
                let a = match g.pending {
                    Pending::Decide(0) if l.contains(&Action::Yes) => {
                        asked += 1;
                        if take {
                            Action::Yes
                        } else {
                            Action::No
                        }
                    }
                    Pending::Priority(_) if g.items.is_empty() => break,
                    Pending::Priority(_) => Action::PassPriority,
                    _ => l[0],
                };
                act(&mut g, a);
            }
            offered.push(asked);
        }
        assert_eq!(offered, [1, 1, 0], "{n} seats: declined, taken, then no trigger");
        assert_eq!(count(&g, "Plains"), before + 1);
    }
}
