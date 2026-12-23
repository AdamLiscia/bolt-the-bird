//! Cards push 4, engine lane "scope2". Scripts in src/scripts/w4_c_scope2.rs. Helpers copied from
//! tests/w4_c_scope.rs.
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
    let names = ["Yargle, Glutton of Urborg", "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Casts seat 0's commander, Yargle (a black 9/3), from the command zone.
fn yargle(g: &mut Game) -> ObjId {
    let y = g.commanders[0].expect("a commander");
    act(g, Action::Cast(y));
    settle(g);
    assert_eq!(zone(g, y), Zone::Battlefield);
    y
}

/// Seat `q`'s commander, a Tuktuk (a red legendary 1/1), on the battlefield.
fn tuktuk(g: &mut Game, q: usize) -> ObjId {
    let t = put(g, q, "Tuktuk the Explorer");
    g.commanders[q] = Some(t);
    t
}

/// Passes to seat `q`'s priority in this phase; then `q` casts `name` at `at`, answering ward with
/// `pay`. Returns how many ward triggers asked.
fn respond(g: &mut Game, q: usize, name: &str, at: ObjId, pay: Action) -> usize {
    let card = hand(g, q, name);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(card));
    let mut wards = 0;
    run(g, |g| match g.decision {
        Some(Decision::PayWard { .. }) => {
            wards += 1;
            pay
        }
        _ => pick(vec![obj(at)])(g),
    });
    wards
}

/// From the main phase: `attackers` attack seat `q`, and their attack triggers resolve.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Seat 0 casts `name` at `at`.
fn cast_at(g: &mut Game, name: &str, at: ObjId) -> ObjId {
    let card = hand(g, 0, name);
    cast_with(g, card, pick(vec![obj(at)]));
    card
}

/// `what` is attached to `to`.
fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

/// Whether `blocker` may block each of `attackers` now.
fn can_block(g: &Game, blocker: ObjId, attackers: &[ObjId]) -> Vec<bool> {
    let l = g.legal_actions();
    attackers
        .iter()
        .map(|&attacker| l.contains(&Action::Block { blocker, attacker }))
        .collect()
}

/// The objects offered as targets for `name`, cast by seat 0 now.
fn targets_of(g: &Game, name: &str) -> Vec<ObjId> {
    let mut h = g.clone();
    let card = hand(&mut h, 0, name);
    act(&mut h, Action::Cast(card));
    object_targets(&h)
}

/// `x` has `n` +1/+1 counters.
fn counters(g: &mut Game, x: ObjId, n: i32) {
    g.objects[x.0 as usize].counters = n;
}

fn activate_x(g: &mut Game, id: ObjId, x: u8) {
    act(
        g,
        Action::ActivateX {
            id,
            n: 0,
            victim: None,
            x,
        },
    );
    settle(g);
}

/// `attackers` attack seat `q` from the main phase; stops as `q` declares blockers.
fn to_blocks(g: &mut Game, attackers: &[ObjId], q: usize) {
    attack(g, attackers, q);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
}

fn slime(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].slime = 1;
}

/// Answers "choose a creature type" with `t`, and anything else as `first` does.
fn choose_type(t: &'static str) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match &g.decision {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            let i = options.iter().position(|o| o == t);
            Action::Mode(i.unwrap_or_else(|| panic!("{t} isn't offered: {options:?}")) as u8)
        }
        _ => first(g),
    }
}

#[test]
fn every_lane_w4_c_scope2_card_is_supported() {
    // Not scripted, with what's missing:
    // Tyranid Prime: [needs:keyword-trigger] ready once merged: lane p2 (its trigger grants to your other creatures; the trigger is `When::AnotherCreatureYouControlEnters` with `Effect::Evolve`)
    // Frenetic Sliver: [needs:branch] ready once merged: lane p2 (its grant of an activated ability to all Slivers), with one more effect: flip a coin; win: exile the source and return it at the next end step under its owner's control; lose: sacrifice it
    // In Too Deep: [needs:other] ready once merged: lane type, with a Clue artifact form (colorless, with the Clue's ability) beside its Treasure one, and the target filter "creature, planeswalker, or Clue"
    // Curse of Conformity: [needs:other] ready once merged: lane type, with a group "nonlegendary creatures enchanted player controls" and "lose all creature types" in its statics
    // Eight-and-a-Half-Tails: [needs:other] ready once merged: lane type (a permanent becomes white), with the same for a spell on the stack, kept as it becomes a permanent (CR 400.7a)
    // Archelos, Lagoon Mystic: [needs:other] "enters tapped" and "enters untapped" settled in one place with the player's choice between them (CR 616.1): about 90 effects tap what they put onto the battlefield after it has entered, which would override "enters untapped"
    // Ruxa, Patient Professor: [needs:other] whether a permanent has any ability, those given by other cards included: they're kept in many separate fields, with no one list to ask
    // Arlinn Kord: [needs:token=emblem] an emblem that gives creatures you control haste and an activated ability (lane p2's grants come from permanents, not emblems)
    for &name in bolt_cards::scripts::W4_C_SCOPE2_SCRIPTED {
        supported(name);
    }
    // Shared types stay as small as they were (the largest case holds a slice and a tag).
    assert!(std::mem::size_of::<bolt_core::W4cScopeEffect>() <= 24);
}

#[test]
fn games_without_this_lanes_cards_leave_its_hooks_off() {
    let mut g = multi(4);
    put(&mut g, 0, "Glorious Anthem");
    put(&mut g, 0, "Voice of All");
    let bears = put(&mut g, 2, "Grizzly Bears");
    slime(&mut g, bears); // Toxrill's counters alone take nothing away
    assert_eq!((pt(&g, bears), g.w4c_scope_base_pt(bears)), ((2, 2), (2, 2)));
    let card = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, card, first);
    assert_eq!(pt(&g, card), (2, 2));
    assert!(targets_of(&g, "Shock").contains(&bears));
    let s = &g.w4c_scope2;
    assert!(!s.shields && !s.types && !s.enters && !s.legendary_lands && !s.sludge);
}

// ---- protection ----

#[test]
fn vexilus_praetor_shields_the_commanders_you_control_from_everything() {
    let mut g = multi(4);
    let y = yargle(&mut g);
    g.objects[y.0 as usize].since_turn = 0;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = tuktuk(&mut g, 2);
    let aura = put(&mut g, 0, "Spectral Flight");
    attach(&mut g, aura, y);
    let v = hand(&mut g, 0, "Vexilus Praetor");
    cast_with(&mut g, v, first);
    // Your own Aura goes too (CR 702.16c).
    assert_eq!(
        (zone(&g, v), zone(&g, aura)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    let offered = targets_of(&g, "Shock");
    assert_eq!(
        [y, bears, v, theirs].map(|x| offered.contains(&x)),
        [false, true, true, true]
    );
    // Seat 2's commander, once you control it.
    let mut h = g.clone();
    h.objects[theirs.0 as usize].controller = 0;
    assert!(!targets_of(&h, "Shock").contains(&theirs));
    // Without the Praetor the protection is gone.
    let mut h = g.clone();
    cast_at(&mut h, "Shock", v);
    cast_at(&mut h, "Shock", v);
    assert_eq!(zone(&h, v), Zone::Graveyard);
    assert!(targets_of(&h, "Shock").contains(&y));
    // Seat 2 can't block it.
    let wall = put(&mut g, 2, "Grizzly Bears");
    to_blocks(&mut g, &[y, bears], 2);
    assert_eq!(can_block(&g, wall, &[y, bears]), [false, true]);
}

#[test]
fn reaver_titan_is_shielded_from_cheap_things_and_burns_each_opponent() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Reaver Titan");
    let captain = put(&mut g, 0, "Captain of the Watch");
    let turn = g.turn;
    g.objects[r.0 as usize].eot_creature = Some((turn, 10, 10, "Vehicle", Keywords::NONE));
    let offered = targets_of(&g, "Shock");
    assert_eq!([r, captain].map(|x| offered.contains(&x)), [false, true]);
    let [small, big] = ["Grizzly Bears", "Captain of the Watch"].map(|n| put(&mut g, 2, n));
    let before = life(&g);
    to_blocks(&mut g, &[r], 2);
    assert_eq!(life(&g), [before[0], before[1] - 5, before[2] - 5, before[3] - 5]);
    assert_eq!([small, big].map(|b| can_block(&g, b, &[r])[0]), [false, true]);
}

#[test]
fn mistmeadow_skulk_and_lavabrink_venturer_are_shielded_by_mana_value() {
    let mut g = multi(4);
    let skulk = put(&mut g, 0, "Mistmeadow Skulk");
    assert!(has(&g, skulk, Keywords::LIFELINK));
    let blockers = ["Llanowar Elves", "Grizzly Bears", "Captain of the Watch"].map(|n| put(&mut g, 2, n));
    for (mode, stopped) in [(0, [true, false, false]), (1, [false, true, true])] {
        let mut h = g.clone();
        let v = hand(&mut h, 0, "Lavabrink Venturer");
        cast_with(&mut h, v, |g| match g.decision {
            Some(Decision::ChooseEnterMode { .. }) => Action::Mode(mode),
            _ => first(g),
        });
        assert_eq!(h.obj(v).chosen_mode, Some(mode));
        h.objects[v.0 as usize].since_turn = 0;
        to_blocks(&mut h, &[skulk, v], 2);
        assert_eq!(blockers.map(|b| can_block(&h, b, &[v])[0]), stopped.map(|s| !s));
        assert_eq!(
            blockers.map(|b| can_block(&h, b, &[skulk])[0]),
            [true, true, false]
        );
    }
}

#[test]
fn riders_of_gavony_shields_your_humans_from_the_type_you_chose() {
    let mut g = multi(4);
    let captain = put(&mut g, 0, "Captain of the Watch"); // a Human
    let magda = put(&mut g, 0, "Magda, Brazen Outlaw"); // a Dwarf
    let [bear, elf] = ["Grizzly Bears", "Llanowar Elves"].map(|n| put(&mut g, 2, n));
    let riders = hand(&mut g, 0, "Riders of Gavony");
    // Bear is on no card of yours.
    cast_with(&mut g, riders, choose_type("Bear"));
    assert_eq!(g.obj(riders).chosen_type.as_deref(), Some("Bear"));
    assert!(targets_of(&g, "Shock").contains(&captain), "Shock isn't a Bear");
    // It enters again another way than being cast, and the type is chosen again.
    let mut h = g.clone();
    let blink = hand(&mut h, 0, "Cloudshift");
    act(&mut h, Action::Cast(blink));
    run(&mut h, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(obj(riders)),
        _ => choose_type("Elf")(g),
    });
    assert_eq!(h.obj(riders).chosen_type.as_deref(), Some("Elf"));
    for (mut g, stopped) in [(g, bear), (h, elf)] {
        g.objects[riders.0 as usize].since_turn = 0;
        to_blocks(&mut g, &[captain, magda, riders], 2);
        for b in [bear, elf] {
            let may = b != stopped;
            assert_eq!(can_block(&g, b, &[captain, magda, riders]), [may, true, may]);
        }
    }
}

#[test]
fn a_player_who_leaves_while_riders_of_gavony_asks_leaves_other_choices_alone() {
    let mut g = multi(4);
    let riders = put(&mut g, 1, "Riders of Gavony");
    put(&mut g, 0, "Grizzly Bears");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(elves));
    assert!(matches!(g.decision, Some(Decision::ChooseCreatureType { card, .. }) if card == riders));
    assert_eq!(g.pending.player(), Some(1));
    g.concede(1);
    settle(&mut g);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::Main1);
    // Kindred Charge's own choice, made as it resolves, is still its own.
    let charge = hand(&mut g, 0, "Kindred Charge");
    cast_with(&mut g, charge, choose_type("Bear"));
    assert_eq!(zone(&g, charge), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn riders_of_gavony_offers_the_types_of_commanders_in_the_command_zone() {
    let mut g = multi(4);
    let captain = put(&mut g, 0, "Captain of the Watch"); // a Human
    let riders = hand(&mut g, 0, "Riders of Gavony");
    // Seats 1 to 3 have a Goblin commander each, none on the battlefield.
    cast_with(&mut g, riders, choose_type("Goblin"));
    assert_eq!(g.obj(riders).chosen_type.as_deref(), Some("Goblin"));
    let theirs = tuktuk(&mut g, 2);
    let bears = put(&mut g, 2, "Grizzly Bears");
    to_blocks(&mut g, &[captain], 2);
    assert_eq!(
        [theirs, bears].map(|b| can_block(&g, b, &[captain])[0]),
        [false, true]
    );
}

/// A crewed Reaver Titan (protection from mana value 3 or less) and a Mistmeadow Skulk (3 or greater).
fn titan_and_skulk(g: &mut Game) -> [ObjId; 2] {
    let r = put(g, 0, "Reaver Titan");
    let turn = g.turn;
    g.objects[r.0 as usize].eot_creature = Some((turn, 10, 10, "Vehicle", Keywords::NONE));
    [r, put(g, 0, "Mistmeadow Skulk")]
}

#[test]
fn a_half_on_the_stack_has_its_own_mana_value() {
    let mut g = multi(4);
    let [titan, skulk] = titan_and_skulk(&mut g);
    // Fire and Ice are 2 each (the card is 4); Locthwain Scorn is 2, its card 7.
    for (name, left) in [
        ("Fire // Ice", true),
        ("Fire // Ice", false),
        ("Virtue of Persistence // Locthwain Scorn", false),
    ] {
        let mut h = g.clone();
        let card = hand(&mut h, 0, name);
        let cast = if left {
            Action::Cast(card)
        } else {
            Action::CastOmen(card)
        };
        act(&mut h, cast);
        let offered = object_targets(&h);
        assert_eq!(
            [titan, skulk].map(|x| offered.contains(&x)),
            [false, true],
            "{name}"
        );
        // The target is still legal as it resolves.
        act(&mut h, Action::Target(obj(skulk)));
        run(&mut h, no_or_first);
        if left {
            assert_ne!(zone(&h, skulk), Zone::Battlefield, "2 damage to a 2/1");
        } else if name.starts_with("Fire") {
            assert!(h.obj(skulk).tapped, "Ice");
        } else {
            assert_ne!(zone(&h, skulk), Zone::Battlefield, "Locthwain Scorn");
        }
    }
}

#[test]
fn a_prototyped_permanent_has_the_prototypes_mana_value() {
    let mut g = multi(4);
    let [titan, skulk] = titan_and_skulk(&mut g);
    // {2}{G}, not {6} (CR 719.3b).
    let [small, full] = [0, 1].map(|_| put(&mut g, 2, "Cradle Clearcutter"));
    g.objects[small.0 as usize].prototyped = true;
    to_blocks(&mut g, &[titan, skulk], 2);
    assert_eq!(can_block(&g, small, &[titan, skulk]), [false, false]);
    assert_eq!(can_block(&g, full, &[titan, skulk]), [true, false]);
}

// ---- effects on groups ----

#[test]
fn kaima_goads_what_your_auras_enchant_and_grows_for_each() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kaima, the Fractured Calm");
    let bears: Vec<ObjId> = [0, 1, 2, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears")).to_vec();
    // Yours on your own, on seat 1's and on one of seat 2's; seat 3 enchants its own.
    for (p, i) in [(0, 0), (0, 1), (0, 2), (3, 4)] {
        let aura = put(&mut g, p, "Spectral Flight");
        attach(&mut g, aura, bears[i]);
    }
    advance(&mut g, |g| (g.turn, g.active) == (4, 1));
    let goaded: Vec<bool> = bears.iter().map(|&b| g.is_goaded(b)).collect();
    assert_eq!(goaded, [false, true, true, false, false]);
    assert_eq!(g.obj(k).counters, 2);
}

#[test]
fn bess_grows_once_for_a_batch_and_strengthens_your_one_ones() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bess, Soul Nourisher");
    let fodder = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, fodder, first);
    assert_eq!(g.obj(b).counters, 1, "two Goblins, one trigger");
    let goblins: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(goblins.len(), 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(b).counters, 1);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    assert_eq!(g.obj(b).counters, 2);
    counters(&mut g, elves, 1); // its base is still 1/1
    let theirs = put(&mut g, 2, "Llanowar Elves");
    attack(&mut g, &[b], 2);
    let ids = [b, goblins[0], goblins[1], elves, bears, theirs];
    assert_eq!(
        ids.map(|x| pt(&g, x)),
        [(3, 3), (3, 3), (3, 3), (4, 4), (2, 2), (1, 1)]
    );
}

/// Seat 0, with a trigger of `src` on the stack, casts Cloudshift at `src` in response; then everything
/// resolves.
fn blink_in_response(g: &mut Game, src: ObjId) {
    let zcc = g.obj(src).zcc;
    advance(g, |g| {
        g.pending == Pending::Priority(0) && g.items.iter().any(|i| i.source == src)
    });
    let blink = hand(g, 0, "Cloudshift");
    cast_with(g, blink, pick(vec![obj(src)]));
    assert_eq!(zone(g, src), Zone::Battlefield);
    assert_ne!(g.obj(src).zcc, zcc);
}

#[test]
fn a_blinked_kaima_goads_but_the_new_one_gets_no_counters() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kaima, the Fractured Calm");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let aura = put(&mut g, 0, "Spectral Flight");
    attach(&mut g, aura, bears);
    blink_in_response(&mut g, k);
    assert!(g.is_goaded(bears));
    assert_eq!(g.obj(k).counters, 0);
}

#[test]
fn a_blinked_besss_triggers_are_the_old_ones() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bess, Soul Nourisher");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let mut h = g.clone();
    // Attacking with three counters: X is 3, as the old Bess last had them (CR 608.2h).
    counters(&mut g, b, 3);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::FinishAttacks);
    blink_in_response(&mut g, b);
    assert_eq!(pt(&g, elves), (4, 4));
    assert_eq!(g.obj(b).counters, 0);
    // A 1/1 entered: the counter was for the old Bess (CR 400.7).
    let more = hand(&mut h, 0, "Llanowar Elves");
    act(&mut h, Action::Cast(more));
    blink_in_response(&mut h, b);
    assert_eq!(h.obj(b).counters, 0);
}

#[test]
fn bess_sees_the_size_an_effect_gives_a_token_as_it_enters() {
    let bess = || {
        let mut g = multi(4);
        let b = put(&mut g, 0, "Bess, Soul Nourisher");
        (g, b)
    };
    // Shark Typhoon: X is the spell's mana value.
    for (spell, x, n) in [("Shock", 1, 1), ("Divination", 3, 0)] {
        let (mut g, b) = bess();
        put(&mut g, 0, "Shark Typhoon");
        let spell = hand(&mut g, 0, spell);
        cast_with(&mut g, spell, first);
        assert_eq!(pt(&g, tokens(&g, 0, "Shark")[0]), (x, x));
        assert_eq!(g.obj(b).counters, n);
    }
    // An older card too: Elemental Bond draws for a 3/3 Shark, not for a 1/1.
    for (spell, cards) in [("Shock", 0), ("Divination", 3)] {
        let (mut g, _) = bess();
        put(&mut g, 0, "Shark Typhoon");
        put(&mut g, 0, "Elemental Bond");
        let n = g.players[0].hand.len();
        let spell = hand(&mut g, 0, spell);
        cast_with(&mut g, spell, first);
        assert_eq!(g.players[0].hand.len(), n + cards);
    }
    // Spoils of Blood with nothing dead: a 0/0, though the token is defined as a 1/1.
    let (mut g, b) = bess();
    let spoils = hand(&mut g, 0, "Spoils of Blood");
    cast_with(&mut g, spoils, first);
    assert_eq!(g.obj(b).counters, 0);
    // The Scarab God's copy of a 1/1 is a 4/4.
    let (mut g, b) = bess();
    let god = put(&mut g, 0, "The Scarab God");
    let dead = graveyard(&mut g, 2, "Llanowar Elves");
    act(&mut g, Action::Activate(god, 0));
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(pt(&g, tokens(&g, 0, "Llanowar Elves")[0]), (4, 4));
    assert_eq!(g.obj(b).counters, 0);
}

#[test]
fn armed_and_armored_wakes_vehicles_and_arms_the_dwarf_you_choose() {
    let mut g = multi(4);
    let vehicles = ["Aethersphere Harvester", "Knight Paladin"].map(|n| put(&mut g, 0, n));
    let other = put(&mut g, 2, "Knight Paladin");
    let dwarves = ["Magda, Brazen Outlaw", "Priest of Ancient Lore"].map(|n| put(&mut g, 0, n));
    let axes = [0, 0].map(|p| put(&mut g, p, "Bonesplitter"));
    let theirs = put(&mut g, 2, "Bonesplitter");
    let on = |g: &Game, x: ObjId| g.obj(x).attached_to.map(|a| a.0);
    let spell = hand(&mut g, 0, "Armed and Armored");
    // One Equipment, then no more.
    let mut h = g.clone();
    cast_with(&mut h, spell, |g| match &g.decision {
        Some(Decision::PickOneOf { .. }) => Action::Pick(dwarves[0]),
        Some(Decision::LpClAttachEquipment { .. }) if on(g, axes[0]).is_some() => Action::No,
        _ => Action::Pick(axes[0]),
    });
    assert_eq!([axes[0], axes[1]].map(|x| on(&h, x)), [Some(dwarves[0]), None]);
    // Both.
    cast_with(&mut g, spell, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(theirs)));
        match &g.decision {
            Some(Decision::PickOneOf { cards, .. }) => {
                assert_eq!(cards[..], dwarves);
                Action::Pick(dwarves[1])
            }
            _ => l[0],
        }
    });
    assert_eq!(axes.map(|x| on(&g, x)), [Some(dwarves[1]); 2]);
    assert_eq!(on(&g, theirs), None);
    assert_eq!(
        vehicles.map(|x| (g.types_of(x).creature, pt(&g, x))),
        [(true, (3, 5)), (true, (6, 6))]
    );
    assert!(!g.types_of(other).creature);
    turn_of(&mut g, 4, 1);
    assert!(vehicles.iter().all(|&x| !g.types_of(x).creature));
}

#[test]
fn armed_and_armored_without_a_dwarf_only_wakes_vehicles() {
    let mut g = multi(2);
    let v = put(&mut g, 0, "Knight Paladin");
    let axe = put(&mut g, 0, "Bonesplitter");
    let spell = hand(&mut g, 0, "Armed and Armored");
    cast_with(&mut g, spell, |g| panic!("nothing to choose: {:?}", g.decision));
    assert!(g.types_of(v).creature && g.obj(axe).attached_to.is_none());
}

// ---- Sludge Monster ----

#[test]
fn sludge_monster_takes_abilities_and_sets_two_two_under_other_bonuses() {
    let mut g = multi(4);
    let magda = put(&mut g, 2, "Magda, Brazen Outlaw");
    let priest = put(&mut g, 2, "Priest of Ancient Lore");
    put(&mut g, 2, "Glorious Anthem");
    assert_eq!([magda, priest].map(|x| pt(&g, x)), [(3, 2), (4, 2)]);
    let s = hand(&mut g, 0, "Sludge Monster");
    cast_with(&mut g, s, pick(vec![obj(magda)]));
    assert_eq!((g.obj(magda).slime, g.obj(s).slime), (1, 0));
    // Base 2/2, then the Anthem; the Priest has lost Magda's bonus.
    assert_eq!([magda, priest].map(|x| pt(&g, x)), [(3, 3), (3, 2)]);
    counters(&mut g, magda, 1);
    assert_eq!((pt(&g, magda), g.w4c_scope_base_pt(magda)), ((4, 4), (2, 2)));
    // Attacking puts one on another.
    g.objects[s.0 as usize].since_turn = 0;
    let mut h = g.clone();
    advance(&mut h, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut h, Action::AttackPlayer(s, 2));
    act(&mut h, Action::FinishAttacks);
    run(&mut h, pick(vec![obj(priest)]));
    assert_eq!((h.obj(priest).slime, pt(&h, priest)), (1, (3, 3)));
    // It leaves: the counters stay and do nothing.
    g.objects[s.0 as usize].damage = 5;
    act(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, s), Zone::Graveyard);
    assert_eq!(
        (g.obj(magda).slime, pt(&g, magda), pt(&g, priest)),
        (1, (4, 3), (4, 2))
    );
}

#[test]
fn sludge_monster_leaves_horrors_alone_even_ones_made_so() {
    let mut g = multi(4);
    let horror = put(&mut g, 2, "Mindslicer");
    let changeling = put(&mut g, 2, "Universal Automaton");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = put(&mut g, 0, "Mirror Entity");
    for x in [horror, changeling, bears] {
        slime(&mut g, x);
    }
    let s = put(&mut g, 0, "Sludge Monster");
    slime(&mut g, s);
    assert_eq!(
        [horror, changeling, bears, s].map(|x| pt(&g, x)),
        [(4, 3), (1, 1), (2, 2), (5, 5)]
    );
    // Every creature type is settled in layer 4, before abilities are lost.
    assert!(g.has_subtype(changeling, "Goblin"));
    activate_x(&mut g, m, 3);
    assert!(g.has_subtype(bears, "Horror"));
    assert_eq!(pt(&g, bears), (3, 3));
}

#[test]
fn sludge_monster_and_other_base_setters_go_by_timestamp() {
    // The newer of the two counts (layer 7b, CR 613.7).
    let bears_with = |before: Option<&str>, after: Option<&str>| {
        let mut g = multi(4);
        let b = put(&mut g, 2, "Magda, Brazen Outlaw");
        slime(&mut g, b);
        let one = |g: &mut Game, name: Option<&str>| {
            if let Some(name) = name {
                let x = put(g, 0, name);
                if name == "Eaten by Piranhas" {
                    attach(g, x, b);
                }
            }
        };
        one(&mut g, before);
        put(&mut g, 0, "Sludge Monster");
        one(&mut g, after);
        assert_eq!(g.w4c_scope_base_pt(b), pt(&g, b));
        pt(&g, b)
    };
    assert_eq!(bears_with(None, None), (2, 2));
    for (name, newer) in [
        ("Godhead of Awe", (1, 1)),
        ("Eaten by Piranhas", (1, 1)),
        ("Maha, Its Feathers Night", (2, 1)),
    ] {
        assert_eq!(bears_with(Some(name), None), (2, 2), "{name} is older");
        assert_eq!(bears_with(None, Some(name)), newer, "{name} is newer");
    }
}

#[test]
fn sludge_monster_takes_what_older_statics_give_and_not_newer_ones() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let clean = put(&mut g, 0, "Grizzly Bears");
    slime(&mut g, b);
    let aura = put(&mut g, 0, "Spectral Flight");
    attach(&mut g, aura, b);
    put(&mut g, 0, "Primal Rage");
    put(&mut g, 1, "Sludge Monster");
    // The Aura's flying and the trample are gone (layer 6), its +2/+2 isn't (layer 7c).
    assert_eq!(pt(&g, b), (4, 4));
    assert!(!has(&g, b, Keywords::FLYING) && !has(&g, b, Keywords::TRAMPLE));
    assert!(has(&g, clean, Keywords::TRAMPLE));
    put(&mut g, 0, "Primal Rage");
    assert!(has(&g, b, Keywords::TRAMPLE) && !has(&g, b, Keywords::FLYING));
}

// ---- cards the pieces of lane P5 and this one cover ----

#[test]
fn myr_galvanizer_strengthens_and_untaps_your_other_myr() {
    let mut g = multi(4);
    let galvanizer = put(&mut g, 0, "Myr Galvanizer");
    let [myr, bears] = ["Myr Retriever", "Grizzly Bears"].map(|n| put(&mut g, 0, n));
    let theirs = put(&mut g, 2, "Myr Retriever");
    let ids = [galvanizer, myr, bears, theirs];
    assert_eq!(ids.map(|x| pt(&g, x)), [(2, 2), (2, 2), (2, 2), (1, 1)]);
    for x in [myr, bears, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Activate(galvanizer, 0));
    settle(&mut g);
    assert_eq!(ids.map(|x| g.obj(x).tapped), [true, false, true, true]);
}

#[test]
fn elvish_champion_gives_everyones_other_elves_forestwalk() {
    let mut g = multi(4);
    let champion = put(&mut g, 0, "Elvish Champion");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    assert_eq!(
        [champion, elves, theirs].map(|x| pt(&g, x)),
        [(2, 2), (2, 2), (2, 2)]
    );
    let wall = put(&mut g, 2, "Grizzly Bears"); // seat 2 has Forests
    to_blocks(&mut g, &[champion, elves], 2);
    assert_eq!(can_block(&g, wall, &[champion, elves]), [true, false]);
}

#[test]
fn k_9_wards_your_other_legends_only_while_untapped() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "K-9, Mark I");
    let magda = put(&mut g, 0, "Magda, Brazen Outlaw");
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", magda, Action::No), 1);
    assert_eq!(zone(&h, magda), Zone::Battlefield);
    let mut h = g.clone();
    assert_eq!(respond(&mut h, 2, "Shock", k, Action::No), 0, "not itself");
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(vec![obj(magda)]));
    assert!(g.obj(k).tapped && has(&g, magda, Keywords::UNBLOCKABLE));
    assert_eq!(respond(&mut g, 2, "Shock", magda, Action::No), 0);
    assert_eq!(zone(&g, magda), Zone::Graveyard);
}

#[test]
fn shanid_draws_for_legendary_lands_and_spells() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Shanid, Sleepers' Scourge");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let magda = hand(&mut g, 0, "Magda, Brazen Outlaw");
    let mut n = (g.players[0].hand.len(), g.players[0].life);
    let mut after = |g: &Game, cards: usize, life: i32| {
        n = (n.0 + cards - 1, n.1 - life);
        assert_eq!((g.players[0].hand.len(), g.players[0].life), n);
    };
    cast_with(&mut g, bears, first);
    after(&g, 0, 0);
    cast_with(&mut g, magda, first);
    after(&g, 1, 1);
    assert!(has(&g, magda, Keywords::MENACE) && !has(&g, bears, Keywords::MENACE));
    assert!(has(&g, s, Keywords::MENACE), "its own");
    for (land, legendary) in [("Shivan Gorge", 1), ("Plains", 0)] {
        let mut h = g.clone();
        let land = hand(&mut h, 0, land);
        let before = (h.players[0].hand.len(), h.players[0].life);
        act(&mut h, Action::PlayLand(land));
        settle(&mut h);
        let now = (h.players[0].hand.len(), h.players[0].life);
        assert_eq!(now, (before.0 - 1 + legendary, before.1 - legendary as i32));
    }
}
