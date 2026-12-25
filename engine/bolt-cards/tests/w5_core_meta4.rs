//! Push 5 core, lane meta4 (bolt-core game/w5c_meta4.rs): each piece on a made-up card that opts
//! in, plus the combinations the real cards don't cover. The real cards are in tests/w5_meta4.rs.
//! Helpers copied from tests/w5_std1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ManaCost, ObjId, Pending, Step,
    Target, W5cM4Act, W5cM4Cost, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Casts `card` paying its object cost with `objs` (the first named, the rest picked), then
/// resolves with `f`.
fn cast_with(g: &mut Game, card: ObjId, objs: &[ObjId], f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastWith(card, objs[0]));
    for &x in &objs[1..] {
        act(g, Action::Pick(x));
    }
    run(g, f);
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Picks `want` whenever it's offered (else the first legal answer).
fn prefer(want: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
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

/// Declares the attackers (at seat 1) and stops with priority in the declare attackers step.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- converge ----

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

/// Divination ("Draw two cards.", {2}{U}) with an object cost.
fn divination_with(g: &mut Game, name: &str, cost: W5cM4Cost) -> usize {
    let mut d = g.defs[cid("Divination")].clone();
    d.name = name.to_string();
    d.lp_pb.w5c_meta4.cost = Some(cost);
    made_up(g, d)
}

#[test]
fn an_additional_cost_of_two_objects_is_picked_one_at_a_time() {
    let mut g = game_with(2, 2);
    let def = divination_with(
        &mut g,
        "Two Bodies",
        W5cM4Cost {
            way: W5cM4Way::Additional,
            what: W5cM4What::Permanent(W5cM4Kind::Creature),
            act: W5cM4Act::Sacrifice,
            need: W5cM4Need::Count(2),
        },
    );
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    let x = g.add_card(0, def, Zone::Hand);
    assert!(!legal(&g, Action::Cast(x)));
    assert!(legal(&g, Action::CastWith(x, a)));
    act(&mut g, Action::CastWith(x, a));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(b)) && l.contains(&Action::Pick(c)) && !l.contains(&Action::Pick(a)));
    act(&mut g, Action::No);
    assert_eq!(zone(&g, x), Zone::Hand, "not cast");
    assert_eq!(zone(&g, a), Zone::Battlefield, "nothing paid");
    assert!(matches!(g.pending, Pending::Priority(0)));
    let n = hand_len(&g, 0);
    cast_with(&mut g, x, &[a, b], first);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, c)),
        (Zone::Graveyard, Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
}

#[test]
fn an_alternative_cost_with_mana_returns_a_tapped_creature() {
    let mut g = game_with(2, 2);
    let def = divination_with(
        &mut g,
        "Web Draw",
        W5cM4Cost {
            way: W5cM4Way::Alternative {
                mana: ManaCost::parse("{U}").unwrap(),
                your_turn: false,
            },
            what: W5cM4What::Permanent(W5cM4Kind::TappedCreature),
            act: W5cM4Act::ReturnToHand,
            need: W5cM4Need::Count(1),
        },
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    let x = g.add_card(0, def, Zone::Hand);
    assert!(!legal(&g, Action::CastWith(x, bears)), "untapped");
    g.objects[bears.0 as usize].tapped = true;
    assert!(legal(&g, Action::CastWith(x, bears)) && legal(&g, Action::Cast(x)));
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, x, &[bears], first);
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(before - untapped_lands(&g, 0), 1, "{{U}} instead of {{2}}{{U}}");
}

#[test]
fn trinisphere_applies_to_an_alternative_cost_of_nothing() {
    let mut g = game_with(2, 2);
    put(&mut g, 1, "Trinisphere");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let mc = hand(&mut g, 0, "Mine Collapse");
    let mountain = g.permanents(0).find(|&x| g.has_subtype(x, "Mountain")).unwrap();
    g.objects[mountain.0 as usize].tapped = true; // so it can't help pay
    let before = untapped_lands(&g, 0);
    cast_with(&mut g, mc, &[mountain], pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, mountain), Zone::Graveyard);
    assert_eq!(before - untapped_lands(&g, 0), 3, "three mana");
}

#[test]
fn collecting_evidence_is_not_casting_a_kicked_spell() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Lullmage's Familiar");
    let dread = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let div = graveyard(&mut g, 0, "Divination");
    let atp = hand(&mut g, 0, "Analyze the Pollen");
    let before = life(&g)[0];
    cast_with(&mut g, atp, &[dread, div], first);
    assert_eq!(zone(&g, dread), Zone::Exile);
    assert_eq!(life(&g)[0], before);
}

#[test]
fn an_existing_additional_cost_is_unchanged() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Trinisphere"); // turns the lane on
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dd = hand(&mut g, 0, "Deadly Dispute");
    let n = hand_len(&g, 0);
    assert!(!legal(&g, Action::Cast(dd)));
    cast_with(&mut g, dd, &[bears], first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
}

// ---- review fixes: other mechanics' casts, locks, Trinisphere after March ----

#[test]
fn nissas_energy_cast_does_not_skip_an_object_cost() {
    let mut g = game_with(2, 1);
    let nissa = put(&mut g, 0, "Nissa, Worldsoul Speaker");
    g.players[0].energy = 20;
    let rider = hand(&mut g, 0, "Allosaurus Rider");
    hand(&mut g, 0, "Giant Growth");
    hand(&mut g, 0, "Llanowar Elves");
    assert!(
        !legal(&g, Action::CastWith(rider, nissa)),
        "Nissa's cast isn't offered"
    );
    let bad = g.apply(Action::CastWith(rider, nissa));
    assert!(bad.is_err());
}

#[test]
fn into_the_pit_does_not_cast_a_card_with_an_object_cost() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Into the Pit");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let fr = g.add_card(0, cid("Familiar's Ruse"), Zone::Library);
    let dp = g.add_card(0, cid("Deadly Precision"), Zone::Library); // on top
    let _ = (fr, foe);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::CastWith(c, _) if *c == dp)));
    let _ = bears;
}

#[test]
fn ethersworn_canonist_stops_additional_and_flashback_object_costs() {
    let mut g = game_with(2, 3);
    put(&mut g, 1, "Ethersworn Canonist");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mountain = g.permanents(0).find(|&x| g.has_subtype(x, "Mountain")).unwrap();
    let dart = graveyard(&mut g, 0, "Lava Dart");
    let fr = hand(&mut g, 0, "Familiar's Ruse");
    let opt = hand(&mut g, 0, "Opt");
    assert!(legal(&g, Action::CastWith(dart, mountain)));
    cast(&mut g, opt, first); // a nonartifact spell this turn
    assert!(!legal(&g, Action::CastWith(dart, mountain)), "flashback locked");
    assert!(!legal(&g, Action::CastWith(fr, bears)), "additional locked");
}

#[test]
fn trinisphere_still_floors_a_march_after_its_discount() {
    let mut g = with_lands(2, &["Plains", "Plains"]);
    let m = hand(&mut g, 0, "March of Otherworldly Light");
    hand(&mut g, 0, "Savannah Lions");
    hand(&mut g, 0, "Swords to Plowshares");
    put(&mut g, 1, "Mind Stone");
    assert!(legal(&g, Action::CastX(m, 2)), "{{2}}{{W}} less a white card");
    let t = put(&mut g, 1, "Trinisphere");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastX(c, _) | Action::Cast(c) if *c == m)),
        "three mana can't be paid with two Plains"
    );
    put(&mut g, 0, "Plains");
    assert!(legal(&g, Action::CastX(m, 2)));
    let _ = t;
}

#[test]
fn a_treasure_sacrificed_for_the_cost_cannot_also_pay_its_mana() {
    let mut g = with_lands(2, &["Plains"]);
    let treasure = g
        .defs
        .iter()
        .position(|d| d.name == "Treasure" && d.subtypes.iter().any(|s| s == "Treasure"))
        .expect("the Treasure token");
    let t = g.add_card(0, treasure, Zone::Battlefield);
    g.objects[t.0 as usize].since_turn = 0;
    put(&mut g, 1, "Grizzly Bears");
    let dp = hand(&mut g, 0, "Deadly Precision");
    assert!(
        !legal(&g, Action::CastWith(dp, t)),
        "{{B}} can only come from the Treasure"
    );
    put(&mut g, 0, "Swamp");
    assert!(legal(&g, Action::CastWith(dp, t)));
}
