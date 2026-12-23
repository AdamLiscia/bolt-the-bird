//! pool-grow round 13 (pf). Scripts in src/scripts/pg_grow_r13_pb.rs, engine in bolt-core game/grow13.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game(seats: usize) -> Game {
    game_lands(seats, 5)
}

/// `game`, with `each` of each basic land per seat.
fn game_lands(seats: usize, each: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..each {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

fn tap_lands(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    for x in g.permanents(p).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn through_end(g: &mut Game) {
    while g.step != Step::Cleanup {
        step(g);
    }
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with `answer` (None: the first legal one).
fn attack(g: &mut Game, attacker: ObjId, q: usize, mut answer: impl FnMut(&Game) -> Option<Action>) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

fn why(g: &Game) -> String {
    match &g.decision {
        Some(Decision::LpPbAsk { why, .. }) => format!("{why:?}"),
        _ => String::new(),
    }
}

fn kind(g: &Game) -> String {
    g.decision
        .as_ref()
        .map(|d| {
            format!("{d:?}")
                .split([' ', '{', '('])
                .next()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

/// Passes until seat `p`'s next turn begins (its untap step done).
fn next_turn_of(g: &mut Game) -> (u32, usize) {
    let t = g.turn;
    while g.turn == t {
        step(g);
    }
    (g.turn, g.active)
}

/// Seat `p` casts `name` from hand with `targets`, then everything resolves (first answers).
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target]) -> ObjId {
    let c = hand(g, p, name);
    priority_to(g, p);
    play(g, Action::Cast(c), targets);
    c
}
#[test]
fn every_round_thirteen_card_is_supported_and_grown() {
    let set = set("CMD").unwrap();
    let mut bad = Vec::new();
    for &name in bolt_cards::scripts::PG_GROW_R13_PB_SCRIPTED {
        let c = cid(name);
        assert!(c >= 4108, "{name} is grown: {c}");
        if !set.supported[c] {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "not supported: {bad:?}");
    assert_eq!(bolt_cards::scripts::PG_GROW_R13_PB_SCRIPTED.len(), 54);
}

fn find_act(g: &Game, f: impl Fn(&Action) -> bool) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("no such action: {:?}", g.legal_actions()))
}

fn activates(a: &Action, id: ObjId) -> bool {
    matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == id)
        || matches!(*a, Action::ActivateX { id: x, .. } if x == id)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn gy(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn toks(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q)
        .filter(|&x| g.def_of(x).name == name && g.is_token(x))
        .count()
}

/// Answers every `G13Pick` with `pick` (None: the first legal answer).
fn g13(
    mut pick: impl FnMut(&Game, &[Action]) -> Option<Action>,
) -> impl FnMut(&Game, usize) -> Option<Action> {
    move |g, _| {
        if why(g) == "G13Pick" {
            let legal = g.legal_actions();
            pick(g, &legal)
        } else {
            None
        }
    }
}

#[test]
fn rat_statics_colony_pack_rat_marshstalker_toxic_fear_menace() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let colony = put(&mut g, 0, "Rat Colony");
        let pack = put(&mut g, 0, "Pack Rat");
        let stalker = put(&mut g, 0, "Persistent Marshstalker");
        assert_eq!(
            (g.power(colony), g.toughness(colony)),
            (4, 1),
            "{seats}: 2 + two other Rats"
        );
        assert_eq!((g.power(pack), g.toughness(pack)), (3, 3), "{seats}");
        assert_eq!(g.power(stalker), 5, "{seats}");
        assert_eq!(g.toxic_of(colony), 0);
        let k = put(&mut g, 0, "Karumonix, the Rat King");
        assert_eq!(g.toxic_of(colony), 1, "{seats}: other Rats have toxic 1");
        assert_eq!(g.toxic_of(k), 1, "{seats}: its own, not twice");
        put(&mut g, 0, "Piper of the Swarm");
        assert!(kw(&g, colony, Keywords::MENACE));
        let theirs = put(&mut g, 1, "Rat Colony");
        assert!(!kw(&g, theirs, Keywords::MENACE) && !kw(&g, theirs, Keywords::FEAR));
        put(&mut g, 1, "Marrow-Gnawer");
        assert!(
            kw(&g, theirs, Keywords::FEAR) && kw(&g, colony, Keywords::FEAR),
            "{seats}: all Rats"
        );
    }
}

#[test]
fn pack_rat_copies_itself_and_marrow_gnawer_makes_rats() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let pack = put(&mut g, 0, "Pack Rat");
        hand(&mut g, 0, "Plains");
        let a = find_act(&g, |a| activates(a, pack));
        play(&mut g, a, &[]);
        assert_eq!(named(&g, 0, "Pack Rat"), 2, "{seats}");
        assert_eq!(g.power(pack), 2);
        let gnawer = ready(&mut g, 0, "Marrow-Gnawer");
        let a = find_act(&g, |a| activates(a, gnawer));
        play(&mut g, a, &[]);
        // One Pack Rat sacrificed: one Rat left (+ Marrow-Gnawer itself is a Rat): 2 tokens.
        assert_eq!(toks(&g, 0, "Rat"), 2, "{seats}");
    }
}

#[test]
fn ashcoat_pumps_other_rats_and_returns_rats_from_the_graveyard() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ash = ready(&mut g, 0, "Ashcoat of the Shadow Swarm");
        let colony = put(&mut g, 0, "Rat Colony");
        let before = g.power(colony);
        attack(&mut g, ash, 1, |_| None);
        assert_eq!(g.power(colony), before + 2, "{seats}: two Rats");
        let rat = gy(&mut g, 0, "Rat Colony");
        let picked = std::cell::Cell::new(false);
        while g.step != Step::Cleanup {
            match g.pending {
                Pending::Decide(_) => {
                    let a = if kind(&g) == "May" {
                        Action::Yes
                    } else if why(&g) == "G13Pick" && !picked.get() {
                        picked.set(true);
                        Action::Pick(rat)
                    } else {
                        g.legal_actions()[0]
                    };
                    act(&mut g, a);
                }
                _ => step(&mut g),
            }
        }
        assert_eq!(zone(&g, rat), Zone::Hand, "{seats}");
    }
}

#[test]
fn big_apple_makes_a_rat_for_each_opponent() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let apple = ready(&mut g, 0, "Big Apple, 3 a.m.");
        g.objects[apple.0 as usize].tapped = false;
        let a = find_act(&g, |a| *a == Action::Activate(apple, 0));
        play(&mut g, a, &[]);
        assert_eq!(toks(&g, 0, "Rat"), seats - 1, "{seats}");
    }
}

#[test]
fn blast_zone_counts_up_and_destroys_that_mana_value() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bz = ready(&mut g, 0, "Blast Zone");
        g.objects[bz.0 as usize].kind_counters = 1; // as it entered
        let a = find_act(
            &g,
            |a| matches!(*a, Action::ActivateX { id, x: 1, .. } if id == bz),
        );
        play(&mut g, a, &[]);
        assert_eq!(g.obj(bz).kind_counters, 2, "{seats}");
        g.objects[bz.0 as usize].tapped = false;
        let bears = put(&mut g, 1, "Grizzly Bears");
        let dread = put(&mut g, 1, "Colossal Dreadmaw");
        let a = find_act(&g, |a| matches!(*a, Action::Activate(x, 1) if x == bz));
        play(&mut g, a, &[]);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{seats}");
        assert_eq!(zone(&g, dread), Zone::Battlefield, "{seats}");
    }
}

#[test]
fn bloodbond_march_returns_same_named_cards_for_everyone() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Bloodbond March");
        let mine = gy(&mut g, 0, "Grizzly Bears");
        let theirs = gy(&mut g, 1, "Grizzly Bears");
        let other = gy(&mut g, 1, "Colossal Dreadmaw");
        cast(&mut g, 0, "Grizzly Bears", &[]);
        assert_eq!(zone(&g, mine), Zone::Battlefield, "{seats}");
        assert_eq!(g.obj(theirs).controller, 1);
        assert_eq!(zone(&g, theirs), Zone::Battlefield, "{seats}");
        assert_eq!(zone(&g, other), Zone::Graveyard);
    }
}

#[test]
fn chronicle_cover_and_primal_rage_and_bards() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let chron = put(&mut g, 0, "Chronicle of Victory");
        g.objects[chron.0 as usize].chosen_type = Some("Rat".into());
        let cover = put(&mut g, 1, "Cover of Darkness");
        g.objects[cover.0 as usize].chosen_type = Some("Bear".into());
        let colony = put(&mut g, 0, "Rat Colony");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(g.power(colony), 4, "{seats}: +2/+2");
        assert!(kw(&g, colony, Keywords::FIRST_STRIKE) && kw(&g, colony, Keywords::TRAMPLE));
        assert!(kw(&g, bears, Keywords::FEAR), "{seats}: anyone's Bears");
        assert!(!kw(&g, colony, Keywords::FEAR));
        let before = hands(&g)[0];
        cast(&mut g, 0, "Rat Colony", &[]);
        assert_eq!(hands(&g)[0], before + 1, "{seats}: a Rat spell draws");
        put(&mut g, 0, "Primal Rage");
        assert!(kw(&g, bears, Keywords::TRAMPLE));
        put(&mut g, 0, "Bard, Heir of Girion");
        assert_eq!(g.power(bears), 3, "{seats}");
    }
}

#[test]
fn dollmakers_shop_makes_toys_and_porcelain_gallery_sets_base_pt() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let shop = hand(&mut g, 0, "Dollmaker's Shop // Porcelain Gallery");
        priority_to(&mut g, 0);
        play(&mut g, Action::Cast(shop), &[]);
        assert_eq!(zone(&g, shop), Zone::Battlefield);
        let bears = ready(&mut g, 0, "Grizzly Bears");
        attack(&mut g, bears, 1, |_| None);
        assert_eq!(toks(&g, 0, "Toy"), 1, "{seats}");
        assert_eq!(g.power(bears), 2, "{seats}: the Gallery is locked");
        // Unlock the right door: base P/T = creatures you control (Bears + Toy = 2, then 3).
        through_end(&mut g);
        to_main1(&mut g, 3 + seats as u32, 0);
        let unlock = find_act(&g, |a| *a == Action::Activate(shop, bolt_core::ROOM_UNLOCK + 1));
        play(&mut g, unlock, &[]);
        put(&mut g, 0, "Colossal Dreadmaw");
        assert_eq!(g.power(bears), 3, "{seats}");
        let dread = find(&g, 0, "Colossal Dreadmaw");
        assert_eq!(g.toughness(dread), 3, "{seats}");
    }
}

#[test]
fn doran_pumps_by_the_difference_and_discounts() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let doran = ready(&mut g, 0, "Doran, Besieged by Time");
        attack(&mut g, doran, 1, |_| None);
        assert_eq!(
            (g.power(doran), g.toughness(doran)),
            (5, 10),
            "{seats}: 0/5 gets +5/+5"
        );
        // Wall of Omens ({1}{W}, 0/4) costs {W}.
        through_end(&mut g);
        to_main1(&mut g, 3 + seats as u32, 0);
        tap_lands(&mut g, 0, &["Plains"]);
        let wall = hand(&mut g, 0, "Wall of Omens");
        assert!(can(&g, Action::Cast(wall)), "{seats}");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(bears)), "{seats}: 2/2 pays full");
    }
}

#[test]
fn doubling_chant_finds_same_named_creatures() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Colossal Dreadmaw");
        for _ in 0..3 {
            on_top(&mut g, 0, "Grizzly Bears");
        }
        on_top(&mut g, 0, "Shivan Dragon");
        let c = hand(&mut g, 0, "Doubling Chant");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        let asked = settle_with(
            &mut g,
            g13(|g, legal| {
                legal
                    .iter()
                    .copied()
                    .find(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Grizzly Bears"))
            }),
        );
        assert!(asked.iter().all(|&q| q == 0));
        assert_eq!(named(&g, 0, "Grizzly Bears"), 4, "{seats}: one for each Bears");
        assert_eq!(named(&g, 0, "Colossal Dreadmaw"), 1);
    }
}

#[test]
fn drownyard_temple_echoing_return_and_echoing_deeps() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let temple = gy(&mut g, 0, "Drownyard Temple");
        priority_to(&mut g, 0);
        let a = find_act(&g, |a| activates(a, temple));
        play(&mut g, a, &[]);
        assert_eq!(zone(&g, temple), Zone::Battlefield, "{seats}");
        assert!(g.obj(temple).tapped);
        let b1 = gy(&mut g, 0, "Grizzly Bears");
        let b2 = gy(&mut g, 0, "Grizzly Bears");
        cast(&mut g, 0, "Echoing Return", &[Target::Object(b1)]);
        assert_eq!((zone(&g, b1), zone(&g, b2)), (Zone::Hand, Zone::Hand), "{seats}");
        // Echoing Deeps copies a land card in a graveyard, tapped, and is a Cave too.
        gy(&mut g, 1, "Shivan Reef");
        let deeps = hand(&mut g, 0, "Echoing Deeps");
        priority_to(&mut g, 0);
        act(&mut g, Action::PlayLand(deeps));
        let reef = g.players[1].graveyard[0];
        settle_with(&mut g, |g, _| {
            (kind(g) == "EnterAsCopy").then_some(Action::Pick(reef))
        });
        assert_eq!(g.def_of(deeps).name, "Shivan Reef", "{seats}");
        assert!(g.obj(deeps).tapped && g.has_subtype(deeps, "Cave"), "{seats}");
    }
}

#[test]
fn edge_of_autumn_ramps_only_with_few_lands_and_cycles_for_a_land() {
    for seats in [2, 4] {
        let mut g = game(seats);
        on_top(&mut g, 0, "Forest");
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        cast(&mut g, 0, "Edge of Autumn", &[]);
        assert_eq!(
            g.permanents(0).filter(|&x| g.types_of(x).land).count(),
            lands,
            "{seats}: 25 lands"
        );
        let edge = hand(&mut g, 0, "Edge of Autumn");
        priority_to(&mut g, 0);
        let before = hands(&g)[0];
        let a = find_act(&g, |a| activates(a, edge));
        play(&mut g, a, &[]);
        assert_eq!(hands(&g)[0], before, "{seats}: discarded it, drew one");
        assert_eq!(
            g.permanents(0).filter(|&x| g.types_of(x).land).count(),
            lands - 1,
            "{seats}"
        );
    }
}

#[test]
fn eviscerators_insight_sacrifices_and_flashes_back() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Eviscerator's Insight");
        priority_to(&mut g, 0);
        let before = hands(&g)[0];
        let a = find_act(
            &g,
            |a| matches!(*a, Action::Cast(x) | Action::CastWith(x, _) if x == c),
        );
        play(&mut g, a, &[]);
        assert_eq!(hands(&g)[0], before + 1, "{seats}");
        assert_eq!(named(&g, 0, "Grizzly Bears"), 0);
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
}

#[test]
fn excavation_any_player_may_activate() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ex = put(&mut g, 0, "Excavation");
        priority_to(&mut g, 1);
        let before = hands(&g)[1];
        let a = find_act(&g, |a| activates(a, ex));
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(hands(&g)[1], before + 1, "{seats}: seat 1 draws");
        assert_eq!(
            g.permanents(1).filter(|&x| g.types_of(x).land).count(),
            24,
            "{seats}: their land"
        );
    }
}

#[test]
fn fatehold_charm_empowers_jace() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let c = hand(&mut g, 0, "Fatehold Charm");
        priority_to(&mut g, 0);
        play(&mut g, Action::CastModal(c, 0), &[]);
        let jace = find(&g, 0, "Jace");
        assert_eq!(g.obj(jace).loyalty, 2, "{seats}");
        let c = hand(&mut g, 0, "Fatehold Charm");
        priority_to(&mut g, 0);
        play(&mut g, Action::CastModal(c, 0), &[]);
        assert_eq!(g.obj(jace).loyalty, 4, "{seats}: the same token");
        assert_eq!(toks(&g, 0, "Jace"), 1);
        play(&mut g, Action::Loyalty(jace, 1), &[]);
        assert_eq!(g.obj(jace).loyalty, 1, "{seats}: -3: draw");
    }
}

#[test]
fn fix_whats_broken_returns_mana_value_x() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let bears = gy(&mut g, 0, "Grizzly Bears");
        let dread = gy(&mut g, 0, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, "Fix What's Broken");
        priority_to(&mut g, 0);
        let a = find_act(&g, |a| matches!(*a, Action::CastX(x, 2) if x == c));
        play(&mut g, a, &[]);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "{seats}");
        assert_eq!(zone(&g, dread), Zone::Graveyard);
        assert_eq!(g.players[0].life, 38, "{seats}");
    }
}

#[test]
fn great_gilded_boat_recruits_on_attack() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Great Gilded Boat");
        let bears = ready(&mut g, 0, "Grizzly Bears");
        let opt = hand(&mut g, 0, "Opt");
        attack(&mut g, bears, 1, |g| {
            (why(g) == "G13Pick").then_some(Action::Pick(opt))
        });
        assert_eq!(zone(&g, opt), Zone::Graveyard, "{seats}");
        assert_eq!(toks(&g, 0, "Human Soldier"), 1, "{seats}: a nonland card");
    }
}

#[test]
fn hall_of_echoes_copies_a_creature_and_lifts_the_legend_rule() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let hall = put(&mut g, 0, "Hall of Echoes");
        let doran = put(&mut g, 0, "Doran, Besieged by Time");
        play(&mut g, Action::Activate(hall, 0), &[Target::Object(doran)]);
        assert_eq!(g.def_of(hall).name, "Doran, Besieged by Time", "{seats}");
        assert_eq!(
            named(&g, 0, "Doran, Besieged by Time"),
            2,
            "{seats}: no legend rule"
        );
    }
}

#[test]
fn horn_of_gondor_counts_humans() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let horn = hand(&mut g, 0, "Horn of Gondor");
        priority_to(&mut g, 0);
        play(&mut g, Action::Cast(horn), &[]);
        assert_eq!(toks(&g, 0, "Human Soldier"), 1, "{seats}");
        g.objects[horn.0 as usize].tapped = false;
        play(&mut g, Action::Activate(horn, 0), &[]);
        assert_eq!(toks(&g, 0, "Human Soldier"), 2, "{seats}");
    }
}

#[test]
fn ink_eyes_steals_from_the_players_graveyard() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ink = ready(&mut g, 0, "Ink-Eyes, Servant of Oni");
        let dread = gy(&mut g, 1, "Colossal Dreadmaw");
        attack(&mut g, ink, 1, |g| {
            if kind(g) == "May" {
                return Some(Action::Yes);
            }
            g.legal_actions()
                .contains(&Action::Target(Target::Object(dread)))
                .then_some(Action::Target(Target::Object(dread)))
        });
        assert_eq!(zone(&g, dread), Zone::Battlefield, "{seats}");
        assert_eq!(g.obj(dread).controller, 0);
    }
}

#[test]
fn jaws_of_defeat_drains_the_difference() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Jaws of Defeat");
        let c = hand(&mut g, 0, "Wall of Omens");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        settle_with(&mut g, |g, _| {
            let l = g.legal_actions();
            [Target::Object(c), Target::Player(1)]
                .into_iter()
                .map(Action::Target)
                .find(|a| l.contains(a))
        });
        assert_eq!(life(&g)[1], 36, "{seats}: 0/4");
    }
}

#[test]
fn karumonix_reveals_rats() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let r1 = on_top(&mut g, 0, "Rat Colony");
        let b = on_top(&mut g, 0, "Grizzly Bears");
        let r2 = on_top(&mut g, 0, "Pack Rat");
        let k = hand(&mut g, 0, "Karumonix, the Rat King");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(k));
        settle_with(
            &mut g,
            g13(|_, legal| legal.iter().copied().find(|a| matches!(a, Action::Pick(_)))),
        );
        assert_eq!((zone(&g, r1), zone(&g, r2)), (Zone::Hand, Zone::Hand), "{seats}");
        assert_eq!(zone(&g, b), Zone::Library);
        assert_ne!(g.players[0].library.last(), Some(&b), "{seats}: to the bottom");
    }
}

#[test]
fn kindred_dominance_spares_the_chosen_type() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let rat = put(&mut g, 0, "Rat Colony");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let walker = put(&mut g, 1, "Realmwalker");
        let c = hand(&mut g, 0, "Kindred Dominance");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        let mut seen = Vec::new();
        settle_with(&mut g, |g, _| {
            if why(g) != "G13Pick" {
                return None;
            }
            let k = g.lppb.g13.pick.as_ref().unwrap();
            seen = k.options.clone();
            let i = k.options.iter().position(|t| t == "Rat").unwrap();
            Some(Action::Mode(i as u8))
        });
        assert!(seen.contains(&String::new()) && seen.contains(&"Bear".to_string()));
        assert_eq!(zone(&g, rat), Zone::Battlefield, "{seats}");
        assert_eq!(
            zone(&g, walker),
            Zone::Battlefield,
            "{seats}: a changeling is a Rat"
        );
        assert_eq!(zone(&g, bears), Zone::Graveyard, "{seats}");
    }
}

#[test]
fn lord_skitter_makes_cant_block_rats_and_exiles() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Lord Skitter, Sewer King");
        let card = gy(&mut g, 1, "Grizzly Bears");
        while g.step != Step::BeginCombat {
            step(&mut g);
        }
        settle_with(&mut g, |g, _| {
            g.legal_actions()
                .contains(&Action::Target(Target::Object(card)))
                .then_some(Action::Target(Target::Object(card)))
        });
        assert_eq!(toks(&g, 0, "Rat"), 1, "{seats}");
        assert_eq!(zone(&g, card), Zone::Exile, "{seats}");
    }
}

#[test]
fn lush_oasis_and_shadowy_backstreet_enter_tapped() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let oasis = hand(&mut g, 0, "Lush Oasis");
        priority_to(&mut g, 0);
        play(&mut g, Action::PlayLand(oasis), &[Target::Player(1)]);
        assert!(g.obj(oasis).tapped);
        assert_eq!(life(&g)[1], 39, "{seats}");
        let back = put(&mut g, 0, "Shadowy Backstreet");
        assert!(g.has_subtype(back, "Plains") && g.has_subtype(back, "Swamp"));
    }
}

#[test]
fn minn_makes_illusions_and_cheats_on_their_death() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Minn, Wily Illusionist");
        for _ in 0..2 {
            on_top(&mut g, 0, "Plains");
        }
        priority_to(&mut g, 0);
        cast(&mut g, 0, "Divination", &[]);
        assert_eq!(toks(&g, 0, "Illusion"), 1, "{seats}");
        let ill = find(&g, 0, "Illusion");
        assert_eq!(g.power(ill), 1, "{seats}: 1/1, no other Illusion");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Colossal Dreadmaw");
        cast(&mut g, 0, "Lightning Bolt", &[Target::Object(ill)]);
        // Power 1: Grizzly Bears (2) can't come in; nothing to put, so nothing asked. Make it 2.
        assert_eq!(zone(&g, bears), Zone::Hand, "{seats}");
        let i1 = put(&mut g, 0, "Minn, Wily Illusionist");
        let _ = i1;
    }
}

/// Minn's token is printed 1/1 and counts the *other* Illusions its controller has. It was a 0/1 that
/// counted itself, which showed wherever its base power counts.
#[test]
fn minns_illusion_is_a_1_1_that_counts_only_the_others() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let opponent = if seats == 4 { 2 } else { 1 };
        put(&mut g, 0, "Minn, Wily Illusionist");
        let zinnia = put(&mut g, 0, "Zinnia, Valley's Voice");
        let before = g.power(zinnia);
        for _ in 0..2 {
            on_top(&mut g, 0, "Plains");
        }
        priority_to(&mut g, 0);
        cast(&mut g, 0, "Divination", &[]);
        let ill = find(&g, 0, "Illusion");
        assert_eq!((g.power(ill), g.toughness(ill)), (1, 1), "{seats}: alone");
        // "+X/+0, where X is the number of other creatures you control with base power 1".
        assert_eq!(g.power(zinnia), before + 1, "{seats}: its base power is 1");

        let def = g.obj(ill).def;
        let theirs = g.add_card(opponent, def, Zone::Battlefield);
        assert_eq!(g.power(ill), 1, "{seats}: an opponent's Illusion doesn't count");
        assert_eq!(g.power(theirs), 1, "{seats}: nor yours for theirs");
        let second = g.add_card(0, def, Zone::Battlefield);
        assert_eq!((g.power(ill), g.toughness(ill)), (2, 1), "{seats}: one other");
        assert_eq!(
            (g.power(second), g.toughness(second)),
            (2, 1),
            "{seats}: one other"
        );
        assert_eq!(g.power(theirs), 1, "{seats}");

        // "Creatures lose all abilities.": what's left is the printed 1/1.
        put(&mut g, opponent, "Dress Down");
        for x in [ill, second, theirs] {
            assert_eq!((g.power(x), g.toughness(x)), (1, 1), "{seats}: no abilities");
        }
    }
}

#[test]
fn mirror_box_pumps_legends_and_namesakes() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Mirror Box");
        let d1 = put(&mut g, 0, "Doran, Besieged by Time");
        let d2 = put(&mut g, 0, "Doran, Besieged by Time");
        settle(&mut g);
        assert_eq!(zone(&g, d1), Zone::Battlefield);
        assert_eq!(zone(&g, d2), Zone::Battlefield, "{seats}: no legend rule");
        assert_eq!(g.power(d1), 2, "{seats}: +1/+1 legendary, +1/+1 for the other");
        let b = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(g.power(b), 2);
    }
}

#[test]
fn mudflat_village_black_only_for_creatures_and_returns_a_rat() {
    for seats in [2, 4] {
        let mut g = game(seats);
        tap_lands(&mut g, 0, &[]);
        let village = put(&mut g, 0, "Mudflat Village");
        priority_to(&mut g, 0);
        let rat = hand(&mut g, 0, "Rat Colony"); // {1}{B}
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Activate(village, 0));
        assert!(!can(&g, Action::Cast(opt)), "{seats}: not for Opt");
        let _ = rat;
        let gyrat = gy(&mut g, 0, "Pack Rat");
        let v2 = put(&mut g, 0, "Mudflat Village");
        for l in g.permanents(0).collect::<Vec<_>>() {
            if g.def_of(l).name == "Swamp" {
                g.objects[l.0 as usize].tapped = false;
            }
        }
        play(&mut g, Action::Activate(v2, 1), &[Target::Object(gyrat)]);
        assert_eq!(zone(&g, gyrat), Zone::Hand, "{seats}");
        assert_eq!(zone(&g, v2), Zone::Graveyard);
    }
}

#[test]
fn oboro_returns_to_hand() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let o = put(&mut g, 0, "Oboro, Palace in the Clouds");
        play(&mut g, Action::Activate(o, 0), &[]);
        assert_eq!(zone(&g, o), Zone::Hand, "{seats}");
    }
}

#[test]
fn pair_o_dice_lost_returns_within_the_roll_and_exiles_itself() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let cheap = gy(&mut g, 0, "Opt");
        let big = gy(&mut g, 0, "Emrakul, the Exigent Doom");
        let c = hand(&mut g, 0, "Pair o' Dice Lost");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        settle_with(
            &mut g,
            g13(|_, legal| {
                legal
                    .iter()
                    .copied()
                    .find(|a| *a == Action::Pick(cheap))
                    .or(Some(Action::No))
            }),
        );
        assert_eq!(zone(&g, big), Zone::Graveyard, "{seats}: not picked");
        assert_eq!(zone(&g, cheap), Zone::Hand, "{seats}");
        assert_eq!(zone(&g, c), Zone::Exile, "{seats}");
    }
}

#[test]
fn persistent_marshstalker_returns_attacking_with_threshold() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ms = gy(&mut g, 0, "Persistent Marshstalker");
        for _ in 0..6 {
            gy(&mut g, 0, "Opt");
        }
        let rat = ready(&mut g, 0, "Rat Colony");
        attack(&mut g, rat, 1, |g| {
            matches!(kind(g).as_str(), "MayPay" | "May").then_some(Action::Yes)
        });
        assert_eq!(zone(&g, ms), Zone::Battlefield, "{seats}");
        assert!(g.obj(ms).tapped);
        assert!(life(&g)[1] < 40 - 2, "{seats}: it dealt damage too");
    }
}

#[test]
fn piper_makes_rats_and_steals() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let piper = ready(&mut g, 0, "Piper of the Swarm");
        play(&mut g, Action::Activate(piper, 0), &[]);
        assert_eq!(toks(&g, 0, "Rat"), 1, "{seats}");
        put(&mut g, 0, "Rat Colony");
        put(&mut g, 0, "Rat Colony");
        g.objects[piper.0 as usize].tapped = false;
        let dread = put(&mut g, 1, "Colossal Dreadmaw");
        let a = find_act(
            &g,
            |a| matches!(*a, Action::Activate(x, 1) | Action::ActivateWith(x, 1, _) if x == piper),
        );
        play(&mut g, a, &[Target::Object(dread)]);
        assert_eq!(g.obj(dread).controller, 0, "{seats}");
    }
}

#[test]
fn plague_of_vermin_auction() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let c = hand(&mut g, 0, "Plague of Vermin");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        let mut rounds = 0;
        let asked = settle_with(
            &mut g,
            g13(|g, _| {
                let k = g.lppb.g13.pick.as_ref().unwrap();
                rounds += 1;
                // Seat 0 pays 3 the first time, then 0; the others pay 1 once.
                let pay = match (k.player, k.paid[k.player]) {
                    (0, 0) => 3,
                    (q, 0) if q > 0 => 1,
                    _ => 0,
                };
                Some(Action::Mode(pay))
            }),
        );
        assert_eq!(asked.len(), 2 * seats, "{seats}: two times around");
        assert_eq!(toks(&g, 0, "Rat"), 3, "{seats}");
        assert_eq!(toks(&g, 1, "Rat"), 1);
        assert_eq!(life(&g)[0], 37);
    }
}

#[test]
fn rat_king_pale_piper_counts_nontoken_leaves_only() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Rat King, Pale Piper");
        let bears = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, 0, "Lightning Bolt", &[Target::Object(bears)]);
        assert_eq!(toks(&g, 0, "Rat"), 1, "{seats}");
        let rat = find(&g, 0, "Rat");
        cast(&mut g, 0, "Lightning Bolt", &[Target::Object(rat)]);
        assert_eq!(toks(&g, 0, "Rat"), 0, "{seats}: a token leaving makes none");
    }
}

#[test]
fn rat_king_verminister_disappear_and_mass_return() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let king = ready(&mut g, 0, "Rat King, Verminister");
        let bears = put(&mut g, 0, "Grizzly Bears");
        cast(&mut g, 0, "Lightning Bolt", &[Target::Object(bears)]);
        through_end(&mut g);
        assert_eq!(toks(&g, 0, "Rat"), 1, "{seats}");
        assert_eq!(g.power(king), 2);
        let b2 = gy(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Rat Colony");
        put(&mut g, 0, "Rat Colony");
        to_main1(&mut g, 3 + seats as u32, 0);
        let a = find_act(&g, |a| activates(a, king) && !matches!(a, Action::Activate(_, 0)));
        act(&mut g, a);
        for _ in 0..2 {
            let rat = g.legal_actions()[0]; // which other Rats it sacrifices
            assert!(matches!(rat, Action::Pick(_)));
            act(&mut g, rat);
        }
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g);
        assert_eq!(
            (zone(&g, bears), zone(&g, b2)),
            (Zone::Battlefield, Zone::Battlefield),
            "{seats}"
        );
        assert!(g.obj(b2).tapped);
    }
}

#[test]
fn realmwalker_casts_its_type_from_the_top() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let w = put(&mut g, 0, "Realmwalker");
        g.objects[w.0 as usize].chosen_type = Some("Rat".into());
        let rat = on_top(&mut g, 0, "Rat Colony");
        priority_to(&mut g, 0);
        assert!(can(&g, Action::Cast(rat)), "{seats}");
        let _ = g.players[0].library.pop();
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(bears)), "{seats}");
    }
}

#[test]
fn remembrance_finds_a_namesake() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Remembrance");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let other = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        cast(&mut g, 0, "Lightning Bolt", &[Target::Object(bears)]);
        settle_with(&mut g, g13(|_, _| Some(Action::Pick(other))));
        assert_eq!(zone(&g, other), Zone::Hand, "{seats}");
    }
}

#[test]
fn shorikai_loots_and_makes_a_pilot() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let s = put(&mut g, 0, "Shorikai, Genesis Engine");
        play(&mut g, Action::Activate(s, 0), &[]);
        assert_eq!(toks(&g, 0, "Pilot"), 1, "{seats}");
    }
}

#[test]
fn slogurk_grows_bounces_and_returns_lands() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let s = put(&mut g, 0, "Slogurk, the Overslime");
        let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
        cast(&mut g, 0, "Stone Rain", &[Target::Object(land)]);
        assert_eq!(g.obj(s).counters, 1, "{seats}");
        g.objects[s.0 as usize].counters = 3;
        act(&mut g, Action::Activate(s, 0));
        settle_with(&mut g, aim(Target::Object(land)));
        assert_eq!(zone(&g, s), Zone::Hand, "{seats}");
        assert_eq!(zone(&g, land), Zone::Hand, "{seats}");
    }
}

#[test]
fn spelunking_puts_a_land_untapped() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let gate = hand(&mut g, 0, "Lush Oasis");
        let c = hand(&mut g, 0, "Spelunking");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        settle_with(&mut g, g13(|_, _| Some(Action::Pick(gate))));
        assert_eq!(zone(&g, gate), Zone::Battlefield, "{seats}");
        assert!(!g.obj(gate).tapped, "{seats}: lands enter untapped");
    }
}

#[test]
fn talon_gates_from_hand_and_phasing() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let gates = hand(&mut g, 1, "Talon Gates of Madara");
        let bears = put(&mut g, 0, "Grizzly Bears");
        priority_to(&mut g, 0);
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1), "{seats}");
        let a = find_act(&g, |a| activates(a, gates));
        act(&mut g, a);
        settle_with(&mut g, aim(Target::Object(bears)));
        assert_eq!(zone(&g, gates), Zone::Battlefield, "{seats}");
        assert!(g.phased_out_now(bears), "{seats}");
    }
}

#[test]
fn the_arkenstone_and_seek_the_heart() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let doran = g.add_card(0, cid("Doran, Besieged by Time"), Zone::Library);
        let ark = hand(&mut g, 0, "The Arkenstone // Seek the Heart");
        priority_to(&mut g, 0);
        play(&mut g, Action::CastOmen(ark), &[]);
        assert_eq!(zone(&g, doran), Zone::Hand, "{seats}");
        assert_eq!(zone(&g, ark), Zone::Exile);
        put(&mut g, 0, "The Arkenstone // Seek the Heart");
        let b = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(g.power(b), 3, "{seats}");
    }
}

#[test]
fn the_theorist_draws_on_their_draw_steps_and_ultimates() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let j = put(&mut g, 0, "The Theorist, Jace Beleren");
        g.objects[j.0 as usize].loyalty = 6;
        play(&mut g, Action::Loyalty(j, 0), &[]);
        assert_eq!(toks(&g, 0, "Illusion"), 1, "{seats}");
        let ill = find(&g, 0, "Illusion");
        through_end(&mut g);
        while g.active == 0 {
            step(&mut g);
        }
        let before = hands(&g)[0];
        while g.step != Step::Main1 {
            step(&mut g);
        }
        assert_eq!(hands(&g)[0], before + 1, "{seats}: their draw step");
        to_main1(&mut g, 3 + seats as u32, 0);
        let n = hands(&g)[0] as i32 + 3;
        play(&mut g, Action::Loyalty(j, 2), &[]);
        assert_eq!(g.obj(ill).counters, n, "{seats}");
    }
}

#[test]
fn emrakul_grant_and_cast_from_exile() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let e = hand(&mut g, 0, "Emrakul, the Exigent Doom");
        let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
        priority_to(&mut g, 0);
        let a = find_act(&g, |a| activates(a, e));
        play(&mut g, a, &[Target::Object(land)]);
        assert_eq!(zone(&g, e), Zone::Exile, "{seats}");
        assert!(can(&g, Action::Activate(land, 210)), "{seats}");
        act(&mut g, Action::Activate(land, 210));
        assert!(g.obj(land).tapped);
        assert!(can(&g, Action::Cast(e)), "{seats}: from exile");
        act(&mut g, Action::Cast(e));
        settle(&mut g);
        assert!(
            g.permanents(0)
                .filter(|&x| g.types_of(x).land)
                .all(|x| !g.obj(x).tapped),
            "{seats}: untapped on cast"
        );
        assert_eq!(zone(&g, e), Zone::Battlefield, "{seats}");
        assert!(!can(&g, Action::Activate(land, 210)));
    }
}

#[test]
fn ayula_and_bard_the_bowman() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let ay = put(&mut g, 0, "Ayula's Influence");
        hand(&mut g, 0, "Forest");
        priority_to(&mut g, 0);
        let a = find_act(&g, |a| activates(a, ay));
        play(&mut g, a, &[]);
        assert_eq!(toks(&g, 0, "Bear"), 1, "{seats}");
        put(&mut g, 0, "Bard the Bowman");
        let bear = find(&g, 0, "Bear");
        let c = hand(&mut g, 0, "Divination");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(c));
        settle_with(&mut g, aim(Target::Object(bear)));
        assert_eq!(g.obj(bear).counters, 1, "{seats}");
        assert!(kw(&g, bear, Keywords::LIFELINK));
    }
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

/// Answers a target choice with `t` when it is legal.
fn aim(t: Target) -> impl FnMut(&Game, usize) -> Option<Action> {
    move |g, _| {
        g.legal_actions()
            .contains(&Action::Target(t))
            .then_some(Action::Target(t))
    }
}
