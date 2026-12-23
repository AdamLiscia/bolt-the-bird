//! Cards push 4, core lane bugs67: faults found in the review of lane tokens. Helpers copied from
//! tests/w4_c_gaps7.rs (core-w4-gaps7).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
    game_edited(n, k, |_| ())
}

/// `game_with` on the CMD pool with `edit` applied to its definitions.
fn game_edited(n: usize, k: usize, edit: impl Fn(&mut Vec<CardDef>)) -> Game {
    let mut defs: Vec<CardDef> = (*set("CMD").unwrap().defs).clone();
    edit(&mut defs);
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
}

/// Passes until someone declares blockers; what can block what.
fn blocks(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    pass_until(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// (seats, an opponent of seat 0): two players and four.
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 3)];

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Exile)
}

/// The first of `want` that's legal now, else the first legal action.
fn prefer(g: &Game, want: &[Action]) -> Action {
    let l = g.legal_actions();
    want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
}

fn kill(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    zap(g, "Murder", c, f);
}

/// `aura` (an Aura or Equipment already there) is attached to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[aura.0 as usize].attached_to = Some((to, zcc));
}

/// Every land seat 0 controls becomes tapped.
fn tap_lands(g: &mut Game) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn token_count(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.is_token(x)).count()
}

// ---- Fault 1: a granted ability with "Activate only as a sorcery" (CR 602.5d) ----

/// Footfall Crater, its granted ability edited to be activated only as a sorcery (`sorcery`), on a
/// Forest of seat `p`'s, with a creature of seat 0's to target.
fn crater(n: usize, p: usize, sorcery: bool) -> (Game, ObjId) {
    let mut g = game_edited(n, 5, |defs| {
        let a = &mut defs[cid("Footfall Crater")].activated[0];
        assert!(a.granted_to_attached);
        a.sorcery = sorcery;
    });
    put(&mut g, 0, "Elvish Mystic");
    let land = put(&mut g, p, "Forest");
    let aura = put(&mut g, 0, "Footfall Crater");
    attach(&mut g, aura, land);
    (g, aura)
}

#[test]
fn a_granted_ability_keeps_its_sorcery_timing() {
    for (n, q) in TABLES {
        for sorcery in [true, false] {
            let (mut g, aura) = crater(n, 0, sorcery);
            let a = Action::Activate(aura, 0);
            assert!(can(&g, a), "its controller's main phase, the stack empty");
            let mystic = named(&g, 0, "Elvish Mystic")[0];
            let s = hand(&mut g, 0, "Unsummon");
            act(&mut g, Action::Cast(s));
            act(&mut g, Action::Target(obj(mystic)));
            assert_eq!(can(&g, a), !sorcery, "a spell on the stack");
            settle(&mut g);
            put(&mut g, q, "Elvish Mystic");
            drive(&mut g, Step::BeginCombat, first);
            assert_eq!(can(&g, a), !sorcery, "combat");
            drive(&mut g, Step::Main2, first);
            assert!(can(&g, a));

            // The enchanted land's controller, on somebody else's turn.
            let (mut g, aura) = crater(n, q, sorcery);
            let a = Action::Activate(aura, 0);
            assert!(!can(&g, a), "not seat 0's land");
            pass_until(&mut g, |g| g.pending == Pending::Priority(q));
            assert_eq!(g.step, Step::Main1);
            assert_eq!(can(&g, a), !sorcery);
        }
    }
}

// ---- Fault 5: a granted ability needs a legal target (CR 601.2c, 602.2b) ----

#[test]
fn a_granted_ability_without_a_target_isnt_offered() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Forest");
        let aura = put(&mut g, 0, "Footfall Crater");
        attach(&mut g, aura, land);
        assert!(!can(&g, Action::Activate(aura, 0)), "no creature anywhere");
        let theirs = put(&mut g, q, "Elvish Mystic");
        assert!(can(&g, Action::Activate(aura, 0)));
        act(&mut g, Action::Activate(aura, 0));
        assert_eq!(object_targets(&g), vec![theirs]);
        settle(&mut g);
        assert!(g.keywords(theirs).has(Keywords::TRAMPLE));

        // One that targets nothing needs no creature.
        let mut g = multi(n);
        let land = put(&mut g, 0, "Forest");
        let nest = put(&mut g, 0, "Squirrel Nest");
        attach(&mut g, nest, land);
        activate(&mut g, nest, 0, first);
        assert_eq!(token_count(&g, 0), 1);
    }
}

// ---- Fault 2: a permanent tapped for a cost can't be tapped for its mana too (CR 118.3) ----

#[test]
fn an_equipped_mana_creature_doesnt_pay_for_its_own_tap_ability() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let mystic = put(&mut g, 0, "Elvish Mystic");
        let theirs = put(&mut g, q, "Elvish Mystic");
        let boomerang = put(&mut g, 0, "Trusty Boomerang");
        attach(&mut g, boomerang, mystic);
        let a = Action::Activate(boomerang, 0); // {1}, {T}
        tap_lands(&mut g);
        assert!(!can(&g, a), "only the Mystic's own mana");
        let island = named(&g, 0, "Island")[0];
        g.objects[island.0 as usize].tapped = false;
        assert!(can(&g, a));
        act(&mut g, a);
        run(&mut g, pick(vec![obj(theirs)]));
        assert!(o(&g, island).tapped && o(&g, mystic).tapped && o(&g, theirs).tapped);
        assert_eq!(zone(&g, boomerang), Zone::Hand);
    }
}

#[test]
fn another_mana_creature_pays_for_it() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let mystic = put(&mut g, 0, "Elvish Mystic");
        let staff = put(&mut g, 0, "Thornbite Staff");
        attach(&mut g, staff, mystic);
        let a = Action::Activate(staff, 0); // {2}, {T}
        tap_lands(&mut g);
        let other = put(&mut g, 0, "Elvish Mystic");
        assert!(!can(&g, a), "one mana besides the Mystic's own");
        let island = named(&g, 0, "Island")[0];
        g.objects[island.0 as usize].tapped = false;
        act(&mut g, a);
        run(&mut g, pick(vec![Target::Player(q)]));
        assert!(o(&g, island).tapped && o(&g, mystic).tapped && o(&g, other).tapped);
        assert_eq!(g.players[q].life, 39);
    }
}

// ---- Fault 4: counters cease to exist as a permanent leaves (CR 122.2, 400.7) ----

#[test]
fn a_permanent_that_comes_back_has_only_its_new_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let boar = cast(&mut g, "Woolly Razorback", first);
        assert_eq!(o(&g, boar).kind_counters, 3);
        zap(&mut g, "Unsummon", boar, first);
        assert_eq!((zone(&g, boar), o(&g, boar).kind_counters), (Zone::Hand, 0));
        untap_basics(&mut g);
        cast_with(&mut g, boar, first);
        assert_eq!(
            (zone(&g, boar), o(&g, boar).kind_counters),
            (Zone::Battlefield, 3)
        );
    }
}

#[test]
fn the_counters_it_had_are_still_known() {
    for (n, _) in TABLES {
        // "When this land is put into a graveyard from the battlefield, for each hatchling counter".
        let mut g = multi(n);
        let hatchery = put(&mut g, 0, "Eumidian Hatchery");
        g.objects[hatchery.0 as usize].kind_counters = 3;
        zap(&mut g, "Stone Rain", hatchery, first);
        assert_eq!(token_count(&g, 0), 3);
        assert_eq!(o(&g, hatchery).kind_counters, 0);

        // Sacrificed for its own cost.
        let mut g = multi(n);
        let zone_land = put(&mut g, 0, "Blast Zone");
        g.objects[zone_land.0 as usize].kind_counters = 2;
        let knight = put(&mut g, 0, "Worthy Knight");
        let mystic = put(&mut g, 0, "Elvish Mystic");
        activate(&mut g, zone_land, 1, first);
        assert_eq!(zone(&g, zone_land), Zone::Graveyard);
        assert_eq!(zone(&g, knight), Zone::Graveyard);
        assert_eq!(zone(&g, mystic), Zone::Battlefield);
        assert_eq!(o(&g, zone_land).kind_counters, 0);
    }
}

#[test]
fn an_ability_uses_the_counters_of_the_object_it_came_from() {
    // CR 608.2h: Yisan left (and here also came back, a new object) in response.
    for (n, _) in TABLES {
        for spell in ["Unsummon", "Cloudshift"] {
            let mut g = multi(n);
            let yisan = put(&mut g, 0, "Yisan, the Wanderer Bard");
            g.objects[yisan.0 as usize].kind_counters = 1;
            let knight = library(&mut g, 0, "Worthy Knight"); // mana value 2
            act(&mut g, Action::Activate(yisan, 0));
            assert_eq!(o(&g, yisan).kind_counters, 2);
            zap(&mut g, spell, yisan, |g| prefer(g, &[Action::Pick(knight)]));
            assert_eq!(zone(&g, knight), Zone::Battlefield, "{spell}");
            assert_eq!(o(&g, yisan).kind_counters, 0, "{spell}");
        }
    }
}

#[test]
fn communal_brewings_last_counters_still_count() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let brewing = put(&mut g, 0, "Communal Brewing");
        g.objects[brewing.0 as usize].kind_counters = 2;
        let mystic = hand(&mut g, 0, "Elvish Mystic");
        act(&mut g, Action::Cast(mystic));
        zap(&mut g, "Disenchant", brewing, first);
        assert_eq!(zone(&g, brewing), Zone::Graveyard);
        assert_eq!((zone(&g, mystic), o(&g, mystic).counters), (Zone::Battlefield, 2));
    }
}

// ---- Fault 6: a changeling spell is a spell of every creature type (CR 702.73a) ----

#[test]
fn casting_a_changeling_is_casting_a_spell_of_each_creature_type() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Worthy Knight");
        cast(&mut g, "Universal Automaton", yes_or_first);
        assert_eq!(token_count(&g, 0), 1, "a Knight spell");
        cast(&mut g, "Elvish Mystic", yes_or_first);
        assert_eq!(token_count(&g, 0), 1, "not a Knight");

        // A kindred instant with changeling.
        let mut g = multi(n);
        put(&mut g, 0, "Lys Alana Huntmaster");
        let theirs = put(&mut g, q, "Elvish Mystic");
        zap(&mut g, "Crib Swap", theirs, yes_or_first);
        assert_eq!(token_count(&g, 0), 1, "an Elf spell");
        assert_eq!(token_count(&g, q), 1);
    }
}

#[test]
fn a_changeling_isnt_an_aura_equipment_or_arcane_spell() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Sram, Senior Edificer");
        cast(&mut g, "Universal Automaton", yes_or_first);
        assert_eq!(hands(&g)[0], 0);

        let mut g = multi(n);
        put(&mut g, 0, "Sire of the Storm"); // "a Spirit or Arcane spell"
        cast(&mut g, "Universal Automaton", yes_or_first);
        assert_eq!(hands(&g)[0], 1, "once, as a Spirit");
    }
}

#[test]
fn maskwood_nexus_makes_a_creature_spell_every_type() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Worthy Knight");
        put(&mut g, 0, "Maskwood Nexus");
        cast(&mut g, "Elvish Mystic", yes_or_first);
        assert_eq!(token_count(&g, 0), 1);
        let mystic = named(&g, 0, "Elvish Mystic")[0];
        zap(&mut g, "Unsummon", mystic, first);
        assert_eq!(token_count(&g, 0), 1, "an instant isn't a creature spell");
    }
}

#[test]
fn a_changeling_is_cast_from_the_top_as_a_dragon() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Korlessa, Scale Singer");
        let knight = library(&mut g, 0, "Worthy Knight");
        assert!(!can(&g, Action::Cast(knight)));
        let top = library(&mut g, 0, "Universal Automaton");
        cast_with(&mut g, top, first);
        assert_eq!(zone(&g, top), Zone::Battlefield);
    }
}

#[test]
fn a_changeling_spell_gets_its_types_discount_and_mana() {
    for (n, _) in TABLES {
        for warchief in [false, true] {
            let mut g = multi(n);
            if warchief {
                put(&mut g, 0, "Goblin Warchief"); // Goblin spells cost {1} less
            }
            tap_lands(&mut g);
            let plains = named(&g, 0, "Plains")[0];
            g.objects[plains.0 as usize].tapped = false;
            let changeling = hand(&mut g, 0, "Impostor of the Sixth Pride"); // {1}{W}
            let knight = hand(&mut g, 0, "Worthy Knight"); // {1}{W}
            assert_eq!(can(&g, Action::Cast(changeling)), warchief);
            assert!(!can(&g, Action::Cast(knight)));
        }
        // "Spend this mana only to cast a Dragon creature spell."
        let mut g = multi(n);
        tap_lands(&mut g);
        put(&mut g, 0, "Haven of the Spirit Dragon");
        put(&mut g, 0, "Island");
        let changeling = hand(&mut g, 0, "Impostor of the Sixth Pride");
        let knight = hand(&mut g, 0, "Worthy Knight");
        assert!(can(&g, Action::Cast(changeling)));
        assert!(!can(&g, Action::Cast(knight)));
    }
}

// ---- Fault 8: a changeling card is a card of every creature type (CR 702.73a) ----

/// Seat 0 casts `spell`; the cards its search offers.
fn found_by(g: &mut Game, spell: &str) -> Vec<ObjId> {
    untap_basics(g);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 50, "no search: {:?}", g.pending);
        let a = match g.pending {
            Pending::Decide(_) => yes_or_first(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    let mut found: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_search_for_a_creature_type_finds_changelings() {
    for (n, _) in TABLES {
        let cards = |g: &mut Game| {
            [
                "Universal Automaton",
                "Crib Swap",
                "Goblin Warchief",
                "Worthy Knight",
            ]
            .map(|c| library(g, 0, c))
        };
        let mut g = multi(n);
        let [automaton, swap, warchief, _] = cards(&mut g);
        assert_eq!(found_by(&mut g, "Goblin Matron"), vec![automaton, swap, warchief]);
        act(&mut g, Action::Pick(automaton));
        settle(&mut g);
        assert_eq!(zone(&g, automaton), Zone::Hand);

        // A Dragon creature card: not the instant.
        let mut g = multi(n);
        let [automaton, ..] = cards(&mut g);
        assert_eq!(found_by(&mut g, "Sarkhan's Triumph"), vec![automaton]);
    }
}

#[test]
fn a_search_for_an_equipment_doesnt_find_changelings() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        library(&mut g, 0, "Universal Automaton");
        let boomerang = library(&mut g, 0, "Trusty Boomerang");
        assert_eq!(found_by(&mut g, "Stoneforge Mystic"), vec![boomerang]);
    }
}

#[test]
fn an_elf_card_in_the_graveyard_can_be_a_changeling() {
    for (n, _) in TABLES {
        for card in ["Worthy Knight", "Universal Automaton"] {
            let mut g = multi(n);
            put(&mut g, 0, "Lys Alana Dignitary"); // {G}{G}, "only if there is an Elf card"
            tap_lands(&mut g);
            graveyard(&mut g, 0, card);
            let mystic = hand(&mut g, 0, "Elvish Mystic");
            assert_eq!(
                can(&g, Action::Cast(mystic)),
                card == "Universal Automaton",
                "{card}"
            );
        }
    }
}

// ---- Fault 7: a permanent that lost its abilities has no cast trigger (CR 113.10, 603.2) ----

#[test]
fn a_permanent_without_abilities_doesnt_trigger_on_a_spell() {
    for (n, _) in TABLES {
        // "Whenever you cast a Knight spell".
        let mut g = multi(n);
        let knight = put(&mut g, 0, "Worthy Knight");
        zap(&mut g, "Reprobation", knight, first);
        cast(&mut g, "Worthy Knight", first);
        assert_eq!(token_count(&g, 0), 0, "the first lost its ability");
        cast(&mut g, "Worthy Knight", first);
        assert_eq!(token_count(&g, 0), 1, "the second has it");

        // "Whenever you cast a noncreature spell": Reprobation itself is one, cast before it's lost.
        let mut g = multi(n);
        let kykar = put(&mut g, 0, "Kykar, Wind's Fury");
        zap(&mut g, "Reprobation", kykar, first);
        assert_eq!(token_count(&g, 0), 1);
        cast(&mut g, "Sol Ring", first);
        assert_eq!(token_count(&g, 0), 1);
    }
}

// ---- Games without the affected cards ----

/// A short game with none of the affected cards: printed types, plain costs, printed searches.
#[test]
fn a_game_without_these_cards_is_the_same() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Lys Alana Huntmaster");
        cast(&mut g, "Elvish Mystic", yes_or_first);
        assert_eq!(token_count(&g, 0), 1);
        cast(&mut g, "Goblin Warchief", yes_or_first);
        assert_eq!(token_count(&g, 0), 1);
        cast(&mut g, "Sol Ring", yes_or_first);
        assert_eq!((token_count(&g, 0), hands(&g)[0]), (1, 0));
        let theirs = put(&mut g, q, "Elvish Mystic");
        kill(&mut g, theirs, first);
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert_eq!(life(&g), vec![40; n]);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.active, 1);
    }
}

// ---- "Enters with a counter" for a creature type (CR 614.12, 702.73a) ----

/// Seat 0 casts `name` with `helper` on its battlefield; the +1/+1 counters it entered with.
fn enters_with(n: usize, helpers: &[&str], name: &str) -> i32 {
    let mut g = multi(n);
    for h in helpers {
        put(&mut g, 0, h);
    }
    let c = cast(&mut g, name, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    o(&g, c).counters
}

#[test]
fn a_changeling_enters_as_every_creature_type() {
    for (n, _) in TABLES {
        // "Each Dragon you control enters with an additional +1/+1 counter on it."
        assert_eq!(enters_with(n, &["Dragonstorm Globe"], "Universal Automaton"), 1);
        assert_eq!(enters_with(n, &["Dragonstorm Globe"], "Worthy Knight"), 0);
        // "Each other Angel you control ... for each Angel you already control."
        assert_eq!(enters_with(n, &["Giada, Font of Hope"], "Universal Automaton"), 1);
        assert_eq!(
            enters_with(n, &["Giada, Font of Hope", "Universal Automaton"], "Serra Angel"),
            2,
            "the changeling is an Angel already there"
        );
        assert_eq!(enters_with(n, &["Giada, Font of Hope"], "Worthy Knight"), 0);
        // "Each other non-Human creature you control": a changeling is a Human.
        assert_eq!(
            enters_with(n, &["Grumgully, the Generous"], "Universal Automaton"),
            0
        );
        assert_eq!(enters_with(n, &["Grumgully, the Generous"], "Elvish Mystic"), 1);
        assert_eq!(enters_with(n, &["Grumgully, the Generous"], "Worthy Knight"), 0);
        // Maskwood Nexus: "Creatures you control are every creature type."
        let nexus = ["Maskwood Nexus", "Dragonstorm Globe"];
        assert_eq!(enters_with(n, &nexus, "Worthy Knight"), 1);
    }
}

#[test]
fn a_permanent_without_abilities_gives_no_counter() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let grumgully = put(&mut g, 0, "Grumgully, the Generous");
        zap(&mut g, "Reprobation", grumgully, first);
        let mystic = cast(&mut g, "Elvish Mystic", first);
        assert_eq!(o(&g, mystic).counters, 0);
    }
}
