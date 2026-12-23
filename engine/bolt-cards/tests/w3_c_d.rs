//! Cards push 3, core lane D: cost reductions and discounts. Scripts in src/scripts/w3_c_d.rs; the
//! rules are bolt-core game/w3c_d.rs. Helpers copied from tests/w2_l8.rs.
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
    if let Some(n) = g.def_of(id).loyalty {
        g.objects[id.0 as usize].loyalty = n;
    }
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

/// Passes until `done` (no blocks, and only the attacks it must make; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if can(g, Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s next turn, at its first main phase with priority: every turn before it is played
/// through, cleanup steps included.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && (g.active, g.step) == (q, Step::Main1)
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

#[test]
fn every_lane_w3_c_d_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_D_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn lands_untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly these untapped lands (of the basics `game_n` gives them).
fn leave(g: &mut Game, p: usize, want: &[(&str, usize)]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    tap_rocks(g, p);
    for &(name, n) in want {
        let mut left = n;
        for &x in &lands {
            if left > 0 && g.def_of(x).name == name {
                g.objects[x.0 as usize].tapped = false;
                left -= 1;
            }
        }
        assert_eq!(left, 0, "{name}");
    }
}

/// Taps `p`'s nonland mana sources, which a count of lands doesn't see.
fn tap_rocks(g: &mut Game, p: usize) {
    let rocks: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| ["Llanowar Elves", "Sol Ring"].contains(&g.def_of(x).name.as_str()))
        .collect();
    for x in rocks {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn untap(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// The mana it takes to cast `card` with `a` at `targets` (no more than those): what's tapped.
fn paid(g: &Game, p: usize, a: Action, targets: &[ObjId]) -> usize {
    let mut h = g.clone();
    tap_rocks(&mut h, p);
    let before = lands_untapped(&h, p);
    act(&mut h, a);
    for &t in targets {
        act(&mut h, Action::Target(obj(t)));
    }
    if matches!(h.pending, Pending::ChooseTarget(_)) && can(&h, Action::No) {
        act(&mut h, Action::No);
    }
    before - lands_untapped(&h, p)
}

/// `card`, untargeted, costs `p` exactly `n`: that's what's paid, `exact` lands are enough, and with
/// one land fewer (any one of them) it can't be cast.
fn costs(g: &Game, p: usize, card: ObjId, exact: &[(&str, usize)]) {
    let a = Action::Cast(card);
    let n: usize = exact.iter().map(|e| e.1).sum();
    assert_eq!(paid(g, p, a, &[]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, p, exact);
    assert!(can(&h, a), "castable with {exact:?}");
    for i in 0..exact.len() {
        if exact[i].1 == 0 {
            continue;
        }
        let mut less = exact.to_vec();
        less[i].1 -= 1;
        let mut h = g.clone();
        leave(&mut h, p, &less);
        assert!(!can(&h, a), "not castable with {less:?}");
    }
}

/// Passes until player `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- "This spell costs {N} less to cast ..." ----

#[test]
fn eris_costs_two_less_for_each_mana_value() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eris, Roar of the Storm");
    let full = [("Island", 5), ("Mountain", 5)];
    costs(&g, 0, c, &full);
    graveyard(&mut g, 0, "Lightning Bolt"); // 1
    graveyard(&mut g, 0, "Opt"); // 1 again
    graveyard(&mut g, 0, "Llanowar Elves"); // not one
    graveyard(&mut g, 1, "Counterspell"); // not yours
    costs(
        &g,
        0,
        c,
        &[("Island", 1), ("Mountain", 1), ("Plains", 5), ("Swamp", 1)],
    );
    graveyard(&mut g, 0, "Counterspell"); // 2
    graveyard(&mut g, 0, "Divination"); // 3
    graveyard(&mut g, 0, "Wrath of God"); // 4
    costs(&g, 0, c, &[("Island", 1), ("Mountain", 1)]);
    graveyard(&mut g, 0, "Time Warp"); // 5: {U}{R} stays
    costs(&g, 0, c, &[("Island", 1), ("Mountain", 1)]);
}

#[test]
fn eris_has_prowess_and_the_second_spell_makes_a_dragon() {
    let mut g = game2();
    let eris = put(&mut g, 0, "Eris, Roar of the Storm");
    assert!(g.keywords(eris).has(Keywords::FLYING));
    for (i, n) in [(1, 0), (2, 1), (3, 1)] {
        let c = hand(&mut g, 0, "Opt");
        cast_with(&mut g, c, first);
        let dragons: Vec<ObjId> = g.creatures(0).filter(|&c| g.is_token(c)).collect();
        assert_eq!(dragons.len(), n, "spell {i}");
        assert_eq!(g.power(eris), 4 + i, "prowess");
        for d in dragons {
            assert_eq!(g.toughness(d), if i == 3 { 5 } else { 4 });
            assert!(g.keywords(d).has(Keywords::FLYING) && g.has_subtype(d, "Dragon"));
        }
    }
}

#[test]
fn octavia_costs_two_with_eight_instants_and_sorceries() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Octavia, Living Thesis");
    for _ in 0..7 {
        graveyard(&mut g, 0, "Opt");
    }
    graveyard(&mut g, 1, "Opt");
    graveyard(&mut g, 0, "Llanowar Elves");
    costs(&g, 0, c, &[("Island", 5), ("Plains", 5)]);
    graveyard(&mut g, 0, "Divination");
    costs(&g, 0, c, &[("Island", 2)]);
}

#[test]
fn octavia_makes_any_creature_8_8_and_has_ward() {
    let mut g = game2();
    let oct = put(&mut g, 0, "Octavia, Living Thesis");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    assert!(object_targets(&g).contains(&elves) && object_targets(&g).contains(&oct));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!((g.power(elves), g.toughness(elves)), (8, 8));
    turn_of(&mut g, 1);
    assert_eq!((g.power(elves), g.toughness(elves)), (1, 1), "until end of turn");

    // Ward {8}: ten lands pay for Murder and not the ward.
    let murder = hand(&mut g, 1, "Murder");
    leave(&mut g, 1, &[("Swamp", 3), ("Plains", 5)]);
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(oct)));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, murder), Zone::Graveyard);
    assert_eq!(zone(&g, oct), Zone::Battlefield, "countered by ward");
    untap(&mut g, 1);
    let murder = hand(&mut g, 1, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(oct)));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, oct), Zone::Graveyard, "{{8}} paid");
}

#[test]
fn bitter_downfall_costs_three_less_at_a_hurt_creature() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let (whole, hurt) = (put(&mut g, q, "Serra Angel"), put(&mut g, q, "Serra Angel"));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let c = hand(&mut g, 0, "Bitter Downfall");
        leave(&mut g, 0, &[("Swamp", 1), ("Mountain", 1)]);
        assert!(!can(&g, Action::Cast(c)), "{{3}}{{B}} isn't there");
        cast_with(&mut g, bolt, pick(vec![obj(hurt)]));
        leave(&mut g, 0, &[("Swamp", 1)]);
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g), vec![hurt], "all it can be paid for");
        let mut h = g.clone();
        act(&mut g, Action::Target(obj(hurt)));
        assert_eq!(lands_untapped(&g, 0), 0);
        settle(&mut g);
        assert_eq!(
            (zone(&g, hurt), zone(&g, whole)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        let mut want = vec![40; n];
        want[q] = 38;
        assert_eq!(life(&g), want, "its controller loses 2");

        // With the mana, the other one for its full cost.
        h = {
            let mut k = h;
            act(&mut k, Action::Target(obj(hurt)));
            settle(&mut k);
            untap(&mut k, 0);
            k
        };
        let c = hand(&mut h, 0, "Bitter Downfall");
        assert_eq!(paid(&h, 0, Action::Cast(c), &[whole]), 4);
        turn_of(&mut h, 0);
        assert_eq!(paid(&h, 0, Action::Cast(c), &[whole]), 4);
    }
}

#[test]
fn seeds_of_renewal_costs_one_less_for_each_opponent() {
    for (n, lands) in [(2, 5), (3, 4), (4, 3)] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Seeds of Renewal");
        let (a, b) = (
            graveyard(&mut g, 0, "Serra Angel"),
            graveyard(&mut g, 0, "Lightning Bolt"),
        );
        let theirs = graveyard(&mut g, far(n), "Serra Angel");
        leave(&mut g, 0, &[("Forest", 1), ("Plains", lands - 1)]);
        assert!(!can(&g, Action::Cast(c)), "{n} seats: {lands} is one short");
        leave(&mut g, 0, &[("Forest", 1), ("Plains", lands)]);
        act(&mut g, Action::Cast(c));
        assert!(can(&g, Action::No), "up to two");
        assert!(!object_targets(&g).contains(&theirs), "your graveyard");
        act(&mut g, Action::Target(obj(a)));
        assert_eq!(object_targets(&g), vec![b], "another card");
        act(&mut g, Action::Target(obj(b)));
        assert_eq!(lands_untapped(&g, 0), 0, "{n} seats");
        settle(&mut g);
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
        assert_eq!(zone(&g, c), Zone::Exile);
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

#[test]
fn coastal_breach_returns_everyones_nonland_permanents() {
    for (n, plains) in [(2, 5), (4, 3)] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Coastal Breach");
        let mine: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Serra Angel")).collect();
        // A stolen one goes to its owner's hand.
        let stolen = put(&mut g, far(n), "Sol Ring");
        g.objects[stolen.0 as usize].controller = 0;
        costs(&g, 0, c, &[("Island", 1), ("Plains", plains)]);
        cast_with(&mut g, c, first);
        for (p, &x) in mine.iter().enumerate() {
            assert_eq!(zone(&g, x), Zone::Hand);
            assert!(g.players[p].hand.contains(&x), "seat {p}'s");
            assert_eq!(g.permanents(p).count(), 25, "lands stay");
        }
        assert!(g.players[far(n)].hand.contains(&stolen));
    }
}

#[test]
fn avatar_of_woe_counts_every_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Avatar of Woe");
        for i in 0..9 {
            graveyard(&mut g, if i % 2 == 0 { 0 } else { far(n) }, "Llanowar Elves");
        }
        graveyard(&mut g, 0, "Opt");
        costs(&g, 0, c, &[("Swamp", 5), ("Plains", 3)]);
        graveyard(&mut g, n - 1, "Llanowar Elves");
        costs(&g, 0, c, &[("Swamp", 2)]);
    }
}

#[test]
fn avatar_of_woe_destroys_without_regeneration_and_has_fear() {
    let mut g = game2();
    let av = put(&mut g, 0, "Avatar of Woe");
    assert!(g.keywords(av).has(Keywords::FEAR));
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(av, 0));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert!(g.obj(av).tapped);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn winged_words_costs_one_less_with_a_flier() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Winged Words");
    put(&mut g, 1, "Serra Angel"); // not yours
    put(&mut g, 0, "Llanowar Elves");
    costs(&g, 0, c, &[("Island", 1), ("Plains", 2)]);
    put(&mut g, 0, "Serra Angel");
    costs(&g, 0, c, &[("Island", 1), ("Plains", 1)]);
    let n = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), n + 1, "two cards for one");
}

#[test]
fn bolt_bend_costs_one_with_a_big_creature_and_changes_the_target() {
    for big in [false, true] {
        let mut g = game2();
        let mine = put(&mut g, 0, if big { "Serra Angel" } else { "Llanowar Elves" });
        let theirs = put(&mut g, 1, "Llanowar Elves");
        put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Bolt Bend");
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        assert!(!can(&g, Action::Cast(c)), "nothing to target");
        until_priority(&mut g, 1);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(mine)));
        until_priority(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(c), &[bolt]), if big { 1 } else { 4 });
        leave(&mut g, 0, &[("Mountain", 1), ("Plains", 2)]);
        assert_eq!(can(&g, Action::Cast(c)), big);
        untap(&mut g, 0);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(bolt)));
        run(&mut g, pick(vec![obj(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert_eq!(zone(&g, mine), Zone::Battlefield);
    }
}

#[test]
fn walking_skyscraper_counts_modified_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Walking Skyscraper");
    costs(&g, 0, c, &[("Plains", 5), ("Swamp", 3)]);
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Llanowar Elves"));
    let theirs = put(&mut g, 1, "Llanowar Elves");
    g.objects[a.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    costs(&g, 0, c, &[("Plains", 5), ("Swamp", 2)]);
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    costs(&g, 0, c, &[("Plains", 5), ("Swamp", 2)]);
    let zcc = g.obj(b).zcc;
    g.objects[boots.0 as usize].attached_to = Some((b, zcc));
    costs(&g, 0, c, &[("Plains", 5), ("Swamp", 1)]);
}

#[test]
fn walking_skyscraper_is_hexproof_untapped() {
    let mut g = game2();
    let sky = put(&mut g, 0, "Walking Skyscraper");
    let murder = hand(&mut g, 1, "Murder");
    assert!(g.keywords(sky).has(Keywords::TRAMPLE));
    until_priority(&mut g, 1);
    assert!(!can(&g, Action::Cast(murder)));
    g.objects[sky.0 as usize].tapped = true;
    act(&mut g, Action::Cast(murder));
    assert_eq!(object_targets(&g), vec![sky]);
}

#[test]
fn lumbering_megasloth_counts_every_counter() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Lumbering Megasloth");
    costs(&g, 0, c, &[("Forest", 5), ("Plains", 5), ("Swamp", 2)]);
    let angel = put(&mut g, 2, "Serra Angel");
    g.objects[angel.0 as usize].counters = 3;
    g.players[3].poison = 2;
    g.players[0].energy = 4;
    costs(&g, 0, c, &[("Forest", 2), ("Plains", 1)]);
    g.players[1].energy = 9;
    costs(&g, 0, c, &[("Forest", 2)]);
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(g.obj(c).tapped);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn fast_forward_counts_attacked_opponents_and_goads_until_your_next_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
        let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
        let c = hand(&mut g, 0, "Fast Forward");
        costs(&g, 0, c, &[("Mountain", 1), ("Plains", 4)]);
        attack(&mut g, &[(a, q), (b, q)]);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        let mut want = vec![40; n];
        want[q] -= 8;
        assert_eq!(life(&g), want, "seat {q} was attacked");
        costs(&g, 0, c, &[("Mountain", 1), ("Plains", 3)]);
        cast_with(&mut g, c, first);
        let goaded = |g: &Game| theirs.iter().filter(|&&x| g.is_goaded(x)).count();
        assert_eq!(goaded(&g), n - 1, "every opponent's");
        assert!(!g.is_goaded(a) && !g.is_goaded(b), "not yours");
        for p in 1..n {
            turn_of(&mut g, p);
            assert_eq!(goaded(&g), n - 1, "still, on seat {p}'s turn");
            let mut h = g.clone();
            while !matches!(h.pending, Pending::DeclareAttackers(_)) {
                act(&mut h, Action::PassPriority);
            }
            assert!(!can(&h, Action::FinishAttacks), "it attacks if able");
            if n > 2 {
                let c = theirs[p - 1];
                assert!(!can(&h, Action::AttackPlayer(c, 0)), "someone else than you");
                assert!(can(&h, Action::AttackPlayer(c, if p == 1 { 2 } else { 1 })));
            }
        }
        turn_of(&mut g, 0);
        assert_eq!(goaded(&g), 0, "until your next turn");
    }
}

#[test]
fn fast_forward_counts_two_attacked_opponents() {
    let mut g = multi(4);
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
    let c = hand(&mut g, 0, "Fast Forward");
    attack(&mut g, &[(a, 2), (b, 3)]);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    costs(&g, 0, c, &[("Mountain", 1), ("Plains", 2)]);
}

#[test]
fn game_over_costs_two_less_when_anyone_is_at_half() {
    for n in [2, 4] {
        for q in [0, far(n)] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Game Over");
            let all: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Serra Angel")).collect();
            g.players[q].life = 21;
            costs(&g, 0, c, &[("Swamp", 2), ("Plains", 3)]);
            g.players[q].life = 20;
            costs(&g, 0, c, &[("Swamp", 2), ("Plains", 1)]);
            cast_with(&mut g, c, first);
            for x in all {
                assert_eq!(zone(&g, x), Zone::Graveyard, "everyone's");
            }
        }
    }
}

#[test]
fn tomik_has_affinity_for_planeswalkers() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tomik, Wielder of Law");
    let walker = "Chandra, Torch of Defiance";
    put(&mut g, 1, walker);
    costs(&g, 0, c, &[("Plains", 2), ("Swamp", 1)]);
    put(&mut g, 0, walker);
    costs(&g, 0, c, &[("Plains", 1), ("Swamp", 1)]);
    put(&mut g, 0, "Jace, the Mind Sculptor");
    costs(&g, 0, c, &[("Plains", 1), ("Swamp", 1)]);
}

#[test]
fn tomik_punishes_the_opponent_who_attacks_you_with_two() {
    for n in [2, 4] {
        for attackers in [1, 2] {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, 0, "Tomik, Wielder of Law");
            let v: Vec<ObjId> = (0..2).map(|_| put(&mut g, q, "Llanowar Elves")).collect();
            turn_of(&mut g, q);
            let mut h = g.clone();
            let cards = g.players[0].hand.len();
            let list: Vec<(ObjId, usize)> = v.iter().take(attackers).map(|&c| (c, 0)).collect();
            attack(&mut g, &list);
            settle(&mut g);
            let hit = attackers == 2;
            let mut want = vec![40; n];
            if hit {
                want[q] = 37;
            }
            assert_eq!(life(&g), want, "{n} seats, {attackers} attackers");
            assert_eq!(g.players[0].hand.len(), cards + hit as usize);
            if n == 4 && hit {
                // One at you and one at someone else, or both at someone else: nothing.
                for second in [0, 3] {
                    let mut k = h.clone();
                    attack(&mut k, &[(v[0], 3), (v[1], second)]);
                    settle(&mut k);
                    assert_eq!(life(&k), vec![40; 4]);
                    assert_eq!(k.players[0].hand.len(), cards);
                }
            }
            let _ = &mut h;
        }
    }
}

#[test]
fn tomik_counts_attackers_at_your_planeswalkers() {
    let mut g = multi(4);
    put(&mut g, 0, "Tomik, Wielder of Law");
    let walker = put(&mut g, 0, "Chandra, Torch of Defiance");
    let v: Vec<ObjId> = (0..2).map(|_| put(&mut g, 2, "Llanowar Elves")).collect();
    turn_of(&mut g, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(v[0], 0));
    act(&mut g, Action::AttackPlaneswalker(v[1], walker));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn avenge_costs_two_less_after_an_attack_at_you() {
    for n in [2, 4] {
        for at in [0, 3] {
            if n == 2 && at != 0 {
                continue;
            }
            let q = far(n);
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Avenge");
            costs(&g, 0, c, &[("Plains", 5), ("Swamp", 1)]);
            let elves = put(&mut g, q, "Llanowar Elves");
            turn_of(&mut g, q);
            attack(&mut g, &[(elves, at)]);
            turn_of(&mut g, 0);
            if at == 0 {
                costs(&g, 0, c, &[("Plains", 4)]);
            } else {
                costs(&g, 0, c, &[("Plains", 5), ("Swamp", 1)]);
            }
            let mine = put(&mut g, 0, "Llanowar Elves");
            let before = life(&g);
            cast_with(&mut g, c, first);
            assert_eq!(
                (zone(&g, mine), zone(&g, elves)),
                (Zone::Graveyard, Zone::Graveyard)
            );
            let mut want = before;
            want[0] += 2;
            assert_eq!(life(&g), want, "1 life for each");
        }
    }
}

// ---- Permanents that change what spells cost ----

#[test]
fn helm_of_awakening_is_for_everyone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = hand(&mut g, 0, "Divination");
        costs(&g, 0, mine, &[("Island", 1), ("Plains", 2)]);
        put(&mut g, 0, "Helm of Awakening");
        costs(&g, 0, mine, &[("Island", 1), ("Plains", 1)]);
        let bolt = hand(&mut g, 0, "Opt");
        costs(&g, 0, bolt, &[("Island", 1)]);
        for q in 1..n {
            let theirs = hand(&mut g, q, "Divination");
            turn_of(&mut g, q);
            costs(&g, q, theirs, &[("Island", 1), ("Plains", 1)]);
        }
    }
}

#[test]
fn aura_of_silence_taxes_opponents_artifacts_and_enchantments() {
    for n in [2, 4] {
        let mut g = multi(n);
        let aura = put(&mut g, 0, "Aura of Silence");
        let mine = hand(&mut g, 0, "Mind Stone");
        costs(&g, 0, mine, &[("Plains", 2)]);
        for q in 1..n {
            let rock = hand(&mut g, q, "Mind Stone");
            let ench = hand(&mut g, q, "Phyrexian Arena");
            let other = hand(&mut g, q, "Divination");
            turn_of(&mut g, q);
            costs(&g, q, rock, &[("Plains", 4)]);
            costs(&g, q, ench, &[("Swamp", 2), ("Plains", 3)]);
            costs(&g, q, other, &[("Island", 1), ("Plains", 2)]);
        }
        let rock = put(&mut g, far(n), "Mind Stone");
        let bear = put(&mut g, far(n), "Llanowar Elves");
        turn_of(&mut g, 0);
        act(&mut g, Action::Activate(aura, 0));
        assert!(object_targets(&g).contains(&rock) && !object_targets(&g).contains(&bear));
        act(&mut g, Action::Target(obj(rock)));
        assert_eq!(zone(&g, aura), Zone::Graveyard, "a cost");
        settle(&mut g);
        assert_eq!(zone(&g, rock), Zone::Graveyard);
    }
}

#[test]
fn ezzaroot_channeler_counts_life_you_gained() {
    let mut g = game2();
    let tree = put(&mut g, 0, "Ezzaroot Channeler");
    assert!(g.keywords(tree).has(Keywords::REACH));
    let angel = hand(&mut g, 0, "Serra Angel");
    let other = hand(&mut g, 0, "Divination");
    costs(&g, 0, angel, &[("Plains", 5)]);
    act(&mut g, Action::Activate(tree, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
    costs(&g, 0, angel, &[("Plains", 3)]);
    costs(&g, 0, other, &[("Island", 1), ("Plains", 2)]);
    g.life_gained_this_turn[0] = 9;
    costs(&g, 0, angel, &[("Plains", 2)]);
    turn_of(&mut g, 0);
    costs(&g, 0, angel, &[("Plains", 5)]);
}

#[test]
fn elderwood_scion_prices_spells_that_target_it() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let scion = put(&mut g, 0, "Elderwood Scion");
        let elves = put(&mut g, 0, "Llanowar Elves");
        assert!(g.keywords(scion).has(Keywords::TRAMPLE.with(Keywords::LIFELINK)));
        let mine = hand(&mut g, 0, "Murder"); // {1}{B}{B}
        assert_eq!(paid(&g, 0, Action::Cast(mine), &[scion]), 2, "the {{1}} only");
        assert_eq!(paid(&g, 0, Action::Cast(mine), &[elves]), 3);
        leave(&mut g, 0, &[("Swamp", 2)]);
        act(&mut g, Action::Cast(mine));
        assert_eq!(
            object_targets(&g),
            vec![scion],
            "two lands pay for the Scion only"
        );
        act(&mut g, Action::Target(obj(scion)));
        assert_eq!(lands_untapped(&g, 0), 0);
        let mut g = multi(n);
        let scion = put(&mut g, 0, "Elderwood Scion");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let c = hand(&mut g, q, "Murder");
        until_priority(&mut g, q);
        assert_eq!(paid(&g, q, Action::Cast(c), &[scion]), 5);
        assert_eq!(paid(&g, q, Action::Cast(c), &[elves]), 3);
        leave(&mut g, q, &[("Swamp", 4)]);
        act(&mut g, Action::Cast(c));
        assert_eq!(object_targets(&g), vec![elves]);
    }
}

#[test]
fn director_nick_fury_helps_heroes() {
    let hero = "Professor Hulk";
    let mut g = game2();
    let fury = put(&mut g, 0, "Director Nick Fury");
    let c = hand(&mut g, 0, hero);
    let other = hand(&mut g, 0, "Serra Angel");
    let full = g.def_of(c).cost.mana_value() as usize;
    assert_eq!(paid(&g, 0, Action::Cast(c), &[]), full - 1);
    assert_eq!(paid(&g, 0, Action::Cast(other), &[]), 5);
    // Four Plains on top and then a Hero among them.
    let top = g.add_card(0, cid(hero), Zone::Library);
    let cards = g.players[0].library.len();
    attack(&mut g, &[(fury, 1)]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::No), "you may");
        assert_eq!(
            l.iter().filter(|a| matches!(a, Action::Pick(_))).count(),
            1,
            "only the Hero"
        );
        Action::Pick(top)
    });
    assert_eq!(zone(&g, top), Zone::Hand);
    assert_eq!(g.players[0].library.len(), cards - 1);
}

// ---- "This turn" ----

#[test]
fn kaza_discounts_the_next_instant_or_sorcery() {
    let mut g = game2();
    let kaza = put(&mut g, 0, "Kaza, Roil Chaser");
    assert!(g.keywords(kaza).has(Keywords::FLYING.with(Keywords::HASTE)));
    put(&mut g, 0, "Snapcaster Mage");
    put(&mut g, 1, "Snapcaster Mage");
    let c = hand(&mut g, 0, "Divination");
    let c2 = hand(&mut g, 0, "Divination");
    let angel = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(kaza, 0));
    settle(&mut g);
    let late = put(&mut g, 0, "Snapcaster Mage"); // not there as it resolved
    costs(&g, 0, c, &[("Island", 1)]);
    costs(&g, 0, angel, &[("Plains", 5)]);
    cast_with(&mut g, angel, first);
    costs(&g, 0, c, &[("Island", 1)]);
    cast_with(&mut g, c, first);
    untap(&mut g, 0);
    costs(&g, 0, c2, &[("Island", 1), ("Plains", 2)]);
    // Unused, it's gone at the end of the turn; and Kaza alone is {1}.
    let mut g = game2();
    let kaza = put(&mut g, 0, "Kaza, Roil Chaser");
    let c = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Activate(kaza, 0));
    settle(&mut g);
    costs(&g, 0, c, &[("Island", 1), ("Plains", 1)]);
    turn_of(&mut g, 0);
    costs(&g, 0, c, &[("Island", 1), ("Plains", 2)]);
    let _ = late;
}

#[test]
fn vox_gives_the_next_artifact_creature_and_spacecraft_undaunted() {
    for n in [2, 4] {
        let less = n - 1;
        let mut g = multi(n);
        let vox = hand(&mut g, 0, "Võx, Child of the Collective");
        cast_with(&mut g, vox, first);
        untap(&mut g, 0);
        let (a, b) = (
            hand(&mut g, 0, "Walking Skyscraper"),
            hand(&mut g, 0, "Walking Skyscraper"),
        );
        let ring = hand(&mut g, 0, "Mind Stone");
        assert_eq!(paid(&g, 0, Action::Cast(a), &[]), 8 - less, "{n} seats");
        assert_eq!(paid(&g, 0, Action::Cast(ring), &[]), 2, "not a creature");
        cast_with(&mut g, a, first);
        untap(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(b), &[]), 8, "the next one only");
        let ship = hand(&mut g, 0, "Starship Enterprise");
        let full = g.def_of(ship).cost.mana_value() as usize;
        assert_eq!(paid(&g, 0, Action::Cast(ship), &[]), full - less, "a Spacecraft");
        // Again each of your turns, not theirs.
        turn_of(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(b), &[]), 8 - less);
    }
}

#[test]
fn traxos_costs_two_less_after_a_noncreature_spell() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Traxos, Academy Guardian");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    untap(&mut g, 0);
    costs(&g, 0, c, &[("Island", 1), ("Plains", 3)]);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    untap(&mut g, 0);
    costs(&g, 0, c, &[("Island", 1), ("Plains", 1)]);
    cast_with(&mut g, c, first);
    untap(&mut g, 0);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!((g.power(c), g.toughness(c)), (2, 6), "prowess");
    assert!(g.keywords(c).has(Keywords::FLYING.with(Keywords::VIGILANCE)));
    let c = hand(&mut g, 0, "Traxos, Academy Guardian");
    turn_of(&mut g, 0);
    costs(&g, 0, c, &[("Island", 1), ("Plains", 3)]);
}

#[test]
fn thalia_the_survivor_taxes_opponents_noncreature_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let thalia = put(&mut g, 0, "Thalia, the Survivor");
        assert!(g.keywords(thalia).has(Keywords::LIFELINK));
        let mine = hand(&mut g, 0, "Divination");
        costs(&g, 0, mine, &[("Island", 1), ("Plains", 2)]);
        for q in 1..n {
            let (a, b) = (hand(&mut g, q, "Divination"), hand(&mut g, q, "Serra Angel"));
            turn_of(&mut g, q);
            costs(&g, q, a, &[("Island", 1), ("Plains", 3)]);
            costs(&g, q, b, &[("Plains", 5)]);
        }
    }
}

#[test]
fn rowan_discounts_black_and_red_spells_by_the_life_lost() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rowan = put(&mut g, 0, "Rowan, Scion of War");
        assert!(g.keywords(rowan).has(Keywords::MENACE));
        let black = hand(&mut g, 0, "Phyrexian Arena"); // {1}{B}{B}
        let red = hand(&mut g, 0, "Shivan Dragon"); // {4}{R}{R}
        let blue = hand(&mut g, 0, "Divination");
        let turn = g.turn;
        g.life_lost_turn[far(n)] = (turn, 9); // not yours
        g.life_lost_turn[0] = (turn, 2);
        act(&mut g, Action::Activate(rowan, 0));
        settle(&mut g);
        g.life_lost_turn[0] = (turn, 3); // X was fixed as it resolved
        assert_eq!(paid(&g, 0, Action::Cast(red), &[]), 4);
        costs(&g, 0, black, &[("Swamp", 2)]);
        costs(&g, 0, blue, &[("Island", 1), ("Plains", 2)]);
        cast_with(&mut g, black, first);
        untap(&mut g, 0);
        assert_eq!(
            paid(&g, 0, Action::Cast(red), &[]),
            4,
            "every such spell this turn"
        );
        turn_of(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(red), &[]), 6);
        // Only as a sorcery.
        let mut g = multi(n);
        let rowan = put(&mut g, 0, "Rowan, Scion of War");
        turn_of(&mut g, 1);
        until_priority(&mut g, 0);
        assert!(!can(&g, Action::Activate(rowan, 0)));
    }
}
