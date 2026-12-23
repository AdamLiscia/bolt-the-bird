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
    // Parked: the cost half can be scripted now (game/w3c_d.rs); this is what each still needs.
    // Price of Fame: [needs:choice] needs surveil order choice (surveil 2)
    // Ephara's Dispersal: [needs:choice] needs surveil order choice (surveil 2)
    // Mizzix of the Izmagnus: [needs:other] trigger: you cast an instant or sorcery with mana value greater than your experience counters
    // Zimone, Infinite Analyst: [needs:other][needs:counters] trigger: you cast your first {X} spell each turn, counters equal to X
    // Pearl-Ear, Imperial Advisor: [needs:other] trigger: you cast an Aura that targets a modified permanent
    // Rakdos, Lord of Riots: [needs:other] can't be cast unless an opponent lost life this turn
    // Aven Interrupter: [needs:zone-cast] exile target spell, which becomes plotted
    // Kadena, Slinking Sorcerer: [needs:other] trigger: a face-down creature you control enters
    // Baru, Wurmspeaker: [needs:token=4/4 green Wurm creature] and a count of the greatest power among Wurms
    // Visions of Glory: [needs:token=1/1 white Human creature] and a count of a commander's greatest mana value, for flashback only
    // Cantankerous Keepers: [needs:other] mill, then put Elf cards from among the milled cards into your hand
    // Raging Battle Mouse: [needs:other] celebration (two or more nonland permanents entered under your control this turn)
    // Mutated Cultist: [needs:counters] remove all counters from up to one target permanent or opponent
    // Cheering Fanatic: [needs:choice] choose a card name, for spells with that name
    // Cemetery Prowler: [needs:other] a count of card types shared with cards exiled with it
    // Seal of the Guildpact: [needs:choice] as it enters, choose two colors
    // Rooftop Storm: [needs:choice] a granted {0} the player may decline, next to a card's own alternative costs
    // As Foretold: [needs:choice] a granted {0} once each turn, combined with modes, kicker and targets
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

// ---- What activated abilities cost ----

/// Ability `n` of `id` costs `p` exactly this: what's paid, enough with it, not with one less.
fn ability_costs(g: &Game, p: usize, a: Action, n: usize) {
    assert_eq!(paid(g, p, a, &[]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, p, &[("Plains", n)]);
    assert!(can(&h, a), "with {n}");
    if n > 0 {
        leave(&mut h, p, &[("Plains", n - 1)]);
        assert!(!can(&h, a), "not with {}", n - 1);
    }
}

#[test]
fn mobilized_district_counts_legends() {
    let mut g = game2();
    let land = put(&mut g, 0, "Mobilized District");
    g.objects[land.0 as usize].tapped = true; // it can't pay for itself here
    let a = Action::Activate(land, 0);
    ability_costs(&g, 0, a, 4);
    put(&mut g, 0, "Serra Angel"); // not legendary
    put(&mut g, 1, "Tomik, Wielder of Law"); // not yours
    ability_costs(&g, 0, a, 4);
    put(&mut g, 0, "Tomik, Wielder of Law");
    put(&mut g, 0, "Chandra, Torch of Defiance");
    ability_costs(&g, 0, a, 2);
    for name in [
        "Kaza, Roil Chaser",
        "Doc Aurlock, Grizzled Genius",
        "Director Nick Fury",
    ] {
        put(&mut g, 0, name);
    }
    ability_costs(&g, 0, a, 0);
    act(&mut g, a);
    settle(&mut g);
    let t = g.types_of(land);
    assert!(t.creature && t.land && g.has_subtype(land, "Citizen"));
    assert_eq!((g.power(land), g.toughness(land)), (3, 3));
    assert!(g.keywords(land).has(Keywords::VIGILANCE));
    turn_of(&mut g, 1);
    assert!(!g.types_of(land).creature);
}

#[test]
fn towashi_guide_bot_counts_modified_creatures() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let bot = hand(&mut g, 0, "Towashi Guide-Bot");
    act(&mut g, Action::Cast(bot));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&theirs));
        Action::Target(obj(elves))
    });
    assert_eq!(g.power(elves), 2);
    turn_of(&mut g, 0);
    ability_costs(&g, 0, Action::Activate(bot, 0), 3);
    g.objects[theirs.0 as usize].counters = 1;
    g.objects[bot.0 as usize].counters = 1;
    ability_costs(&g, 0, Action::Activate(bot, 0), 2);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(bot, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn belt_of_giant_strength_costs_less_by_the_targets_power() {
    let mut g = game2();
    let belt = put(&mut g, 0, "Belt of Giant Strength");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let equip = Action::Activate(belt, 0);
    assert_eq!(paid(&g, 0, equip, &[elves]), 9);
    let angel = put(&mut g, 0, "Serra Angel");
    put(&mut g, 1, "Lumbering Megasloth"); // not yours
    assert_eq!(paid(&g, 0, equip, &[elves]), 9);
    assert_eq!(paid(&g, 0, equip, &[angel]), 6);
    leave(&mut g, 0, &[("Plains", 5)]);
    assert!(!can(&g, equip), "five is one short for the best target");
    leave(&mut g, 0, &[("Plains", 5), ("Swamp", 1)]);
    act(&mut g, equip);
    assert_eq!(object_targets(&g), vec![angel], "the Elves would cost nine");
    act(&mut g, Action::Target(obj(angel)));
    assert_eq!(lands_untapped(&g, 0), 0);
    settle(&mut g);
    assert_eq!((g.power(angel), g.toughness(angel)), (10, 10));
    // Equipped, it has power 10: free.
    assert_eq!(paid(&g, 0, equip, &[angel]), 0);
}

#[test]
fn suppression_field_taxes_everyones_abilities_but_not_mana_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let stones: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Mind Stone")).collect();
        let draw = |g: &Game, id: ObjId| {
            (0..g.def_of(id).activated.len())
                .map(|k| Action::Activate(id, k))
                .find(|&a| can(g, a))
                .expect("its draw ability")
        };
        let a = draw(&g, stones[0]);
        assert_eq!(paid(&g, 0, a, &[]), 1);
        put(&mut g, 0, "Suppression Field");
        for (q, &stone) in stones.iter().enumerate() {
            turn_of(&mut g, q);
            let a = draw(&g, stone);
            assert_eq!(paid(&g, q, a, &[]), 3, "seat {q}");
            leave(&mut g, q, &[("Plains", 2)]);
            // Its own mana can't pay for it: it's tapped for the cost.
            assert!(!can(&g, a));
            // The Stone's mana ability isn't taxed: two lands and it cast a three-drop.
            leave(&mut g, q, &[("Island", 1), ("Plains", 1)]);
            let c = hand(&mut g, q, "Divination");
            assert!(can(&g, Action::Cast(c)));
            untap(&mut g, q);
        }
    }
}

#[test]
fn suppression_field_taxes_loyalty_abilities() {
    let mut g = game2();
    let jace = put(&mut g, 0, "Jace, the Mind Sculptor");
    let start = g.obj(jace).loyalty;
    put(&mut g, 1, "Suppression Field");
    leave(&mut g, 0, &[("Plains", 1)]);
    let is = |a: &Action| matches!(a, Action::Loyalty(x, _) if *x == jace);
    assert!(!g.legal_actions().iter().any(is), "{{2}} isn't there");
    leave(&mut g, 0, &[("Plains", 3)]);
    act(&mut g, Action::Loyalty(jace, 1)); // 0: draw three, put two back
    assert_eq!(lands_untapped(&g, 0), 1);
    assert_eq!(g.obj(jace).loyalty, start);
    settle(&mut g);
    // The +2 has a target: paid once it's chosen.
    turn_of(&mut g, 0);
    leave(&mut g, 0, &[("Plains", 3)]);
    act(&mut g, Action::Loyalty(jace, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(lands_untapped(&g, 0), 1);
    assert_eq!(g.obj(jace).loyalty, start + 2);
}

#[test]
fn bladegraft_aspirant_helps_equipment() {
    let mut g = game2();
    let asp = put(&mut g, 0, "Bladegraft Aspirant");
    assert!(g.keywords(asp).has(Keywords::MENACE));
    let elves = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Loxodon Warhammer"); // {3}, equip {3}
    assert_eq!(paid(&g, 0, Action::Cast(c), &[]), 2);
    let other = hand(&mut g, 0, "Mind Stone");
    assert_eq!(paid(&g, 0, Action::Cast(other), &[]), 2);
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let equip = Action::Activate(hammer, 0);
    assert_eq!(paid(&g, 0, equip, &[asp]), 2);
    assert_eq!(paid(&g, 0, equip, &[elves]), 3);
    leave(&mut g, 0, &[("Plains", 1)]);
    assert!(!can(&g, equip));
    leave(&mut g, 0, &[("Plains", 2)]);
    act(&mut g, equip);
    assert_eq!(object_targets(&g), vec![asp]);
    act(&mut g, Action::Target(obj(asp)));
    settle(&mut g);
    assert_eq!(g.obj(hammer).attached_to.map(|e| e.0), Some(asp));
    assert_eq!(lands_untapped(&g, 0), 0);
}

#[test]
fn forensic_gadgeteer_investigates_and_keeps_one_mana() {
    let mut g = game2();
    put(&mut g, 0, "Forensic Gadgeteer");
    let c = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, c, first);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    let theirs = put(&mut g, 1, "Loxodon Warhammer");
    let bear = put(&mut g, 1, "Llanowar Elves");
    untap(&mut g, 0);
    g.objects[c.0 as usize].tapped = true; // the Stone's mana isn't a land's
    ability_costs(&g, 0, Action::Activate(clue[0], 0), 1);
    // {1} stays {1}; {3} is {2}.
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let mine = named(&g, 0, "Forensic Gadgeteer")[0];
    assert_eq!(paid(&g, 0, Action::Activate(boots, 0), &[mine]), 1);
    assert_eq!(paid(&g, 0, Action::Activate(hammer, 0), &[mine]), 2);
    turn_of(&mut g, 1);
    assert_eq!(paid(&g, 1, Action::Activate(theirs, 0), &[bear]), 3);
}

#[test]
fn fluctuator_is_for_cycling_only() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Decree of Pain"); // cycling {3}{B}{B}
    let boseiju = hand(&mut g, 0, "Boseiju, Who Endures"); // channel, {1}{G}
    put(&mut g, 1, "Sol Ring");
    let cycle = Action::Activate(c, 0);
    assert_eq!(paid(&g, 0, cycle, &[]), 5);
    put(&mut g, 0, "Fluctuator");
    assert_eq!(paid(&g, 0, cycle, &[]), 3);
    leave(&mut g, 0, &[("Swamp", 2), ("Plains", 1)]);
    assert!(can(&g, cycle));
    leave(&mut g, 0, &[("Swamp", 1), ("Plains", 4)]);
    assert!(!can(&g, cycle), "{{B}}{{B}} stays");
    leave(&mut g, 0, &[("Forest", 1)]);
    assert!(!can(&g, Action::Activate(boseiju, 0)), "channel isn't cycling");
    leave(&mut g, 0, &[("Forest", 1), ("Plains", 1)]);
    assert!(can(&g, Action::Activate(boseiju, 0)));
}

/// `W3cDAbilityCost::is_cycling` tells cycling from the other abilities that discard their card from
/// hand (channel, bloodrush, ...), for every card in the pool.
#[test]
fn cycling_is_recognized_on_every_card() {
    let s = set("CMD").unwrap();
    let (mut seen, mut wrong) = (0, Vec::new());
    for o in s.oracle.iter() {
        let Some(k) = s.index_of(&o.name).filter(|&k| s.supported[k]) else {
            continue;
        };
        // "Cycling {2}", "Basic landcycling {1}{R}": each a line of its own.
        let text = o.oracle_text.as_deref().unwrap_or("");
        let printed = text
            .lines()
            .flat_map(|l| l.split(", ")) // "Mountaincycling {2}, forestcycling {2}"
            .filter(|l| {
                let words: Vec<&str> = l
                    .split(['{', '—'])
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect();
                words
                    .last()
                    .is_some_and(|w| w.to_lowercase().ends_with("cycling"))
                    && words.len() <= 2
            })
            .count();
        let ours = s.defs[k]
            .activated
            .iter()
            .filter(|a| bolt_core::W3cDAbilityCost::is_cycling(&s.defs[k], a))
            .count();
        if ours != printed {
            wrong.push(format!("{}: {ours}, printed {printed}", o.name));
        }
        seen += ours;
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(seen > 20, "{seen}");
}

#[test]
fn convergence_of_dominion_needs_your_commander() {
    let mut g = game2();
    let c = put(&mut g, 0, "Convergence of Dominion");
    let bones = graveyard(&mut g, 0, "Reassembling Skeleton"); // {1}{B}
    let a = Action::Activate(bones, 0);
    assert_eq!(paid(&g, 0, a, &[]), 2);
    let chief = g.commanders[0].expect("a commander");
    assert_eq!(g.obj(chief).zone, Zone::Command);
    g.command.retain(|&x| x != chief);
    g.objects[chief.0 as usize].zone = Zone::Battlefield;
    g.battlefield.push(chief);
    assert_eq!(paid(&g, 0, a, &[]), 1, "{{1}}{{B}} is {{B}}: one mana stays");
    ability_costs(&g, 0, Action::Activate(c, 0), 3);
    let n = g.players[0].graveyard.len();
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), n + 3);
}

#[test]
fn doc_aurlock_discounts_the_graveyard_exile_and_plotting() {
    let mut g = game2();
    let looting = graveyard(&mut g, 0, "Faithless Looting"); // flashback {2}{R}
    let fresh = hand(&mut g, 0, "Divination");
    let plot = hand(&mut g, 0, "Outcaster Trailblazer"); // plot {2}{G}
    assert_eq!(paid(&g, 0, Action::CastFlashback(looting), &[]), 3);
    assert_eq!(paid(&g, 0, Action::Activate(plot, 0), &[]), 3);
    put(&mut g, 0, "Doc Aurlock, Grizzled Genius");
    assert_eq!(paid(&g, 0, Action::CastFlashback(looting), &[]), 1);
    leave(&mut g, 0, &[("Mountain", 1)]);
    assert!(can(&g, Action::CastFlashback(looting)));
    leave(&mut g, 0, &[("Forest", 1)]);
    assert!(can(&g, Action::Activate(plot, 0)));
    assert!(!can(&g, Action::CastFlashback(looting)), "{{R}} stays");
    untap(&mut g, 0);
    assert_eq!(paid(&g, 0, Action::Activate(plot, 0), &[]), 1);
    assert_eq!(paid(&g, 0, Action::Cast(fresh), &[]), 3, "from hand");
}

#[test]
fn kopala_taxes_spells_and_abilities_aimed_at_your_merfolk() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let kopala = put(&mut g, 0, "Kopala, Warden of Waves");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let own = put(&mut g, q, "Merfolk Looter"); // their Merfolk
        let murder = hand(&mut g, q, "Murder");
        let masticore = put(&mut g, q, "Lesser Masticore"); // {4}
        turn_of(&mut g, q);
        let kill = Action::Cast(murder);
        assert_eq!(paid(&g, q, kill, &[kopala]), 5);
        assert_eq!(paid(&g, q, kill, &[elves]), 3);
        assert_eq!(paid(&g, q, kill, &[own]), 3, "not yours");
        let boom = Action::Activate(masticore, 0);
        assert_eq!(paid(&g, q, boom, &[kopala]), 6);
        assert_eq!(paid(&g, q, boom, &[elves]), 4);
        leave(&mut g, q, &[("Plains", 5)]);
        act(&mut g, boom);
        let mut offered = object_targets(&g);
        offered.sort();
        let mut want = vec![elves, own, masticore];
        want.sort();
        assert_eq!(offered, want, "five lands");
    }
}

// ---- Alternative costs ----

/// Player `p`'s basic lands named `name`.
fn basics(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    named(g, p, name)
}

#[test]
fn mine_collapse_sacrifices_a_mountain_on_your_turn_only() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mine Collapse");
    let angel = put(&mut g, 1, "Serra Angel");
    let mountains = basics(&g, 0, "Mountain");
    assert_eq!(paid(&g, 0, Action::Cast(c), &[angel]), 4, "for its mana cost");
    leave(&mut g, 0, &[]);
    assert!(!can(&g, Action::Cast(c)));
    let mut offered: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastWith(x, m) if x == c => Some(m),
            _ => None,
        })
        .collect();
    offered.sort();
    assert_eq!(offered, mountains, "the player picks the Mountain");
    assert!(!can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastWith(c, mountains[2]));
    act(&mut g, Action::Target(obj(angel)));
    assert_eq!(zone(&g, mountains[2]), Zone::Graveyard, "sacrificed as a cost");
    assert_eq!(basics(&g, 0, "Mountain").len(), 4);
    assert_eq!(life(&g), vec![40, 40], "no life paid");
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);

    // Another player's turn: its mana cost only.
    let mut g = game2();
    let c = hand(&mut g, 0, "Mine Collapse");
    put(&mut g, 1, "Serra Angel");
    turn_of(&mut g, 1);
    until_priority(&mut g, 0);
    assert!(can(&g, Action::Cast(c)));
    let alt = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastWith(..) | Action::CastAlternative(_)))
    };
    assert!(!alt(&g));
    // Your turn, but no Mountain.
    let mut g = game2();
    hand(&mut g, 0, "Mine Collapse");
    put(&mut g, 1, "Serra Angel");
    assert!(alt(&g));
    for m in basics(&g, 0, "Mountain") {
        g.battlefield.retain(|&x| x != m);
        g.objects[m.0 as usize].zone = Zone::Graveyard;
        g.players[0].graveyard.push(m);
    }
    assert!(!alt(&g));
}

/// The named basics of `p` go to the graveyard.
fn lose_basics(g: &mut Game, p: usize, name: &str) {
    for m in named(g, p, name) {
        g.battlefield.retain(|&x| x != m);
        g.objects[m.0 as usize].zone = Zone::Graveyard;
        g.players[p].graveyard.push(m);
    }
}

#[test]
fn mogg_salvage_is_free_against_islands_with_a_mountain() {
    for n in [2, 4] {
        for (island, mountain) in [(true, true), (false, true), (true, false)] {
            let q = far(n);
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Mogg Salvage");
            let ring = put(&mut g, q, "Sol Ring");
            for p in 1..n {
                if p != q || !island {
                    lose_basics(&mut g, p, "Island");
                }
            }
            if !mountain {
                lose_basics(&mut g, 0, "Mountain");
            }
            let free = Action::CastAlternative(c);
            assert_eq!(can(&g, free), island && mountain, "{n} {island} {mountain}");
            assert_eq!(can(&g, Action::Cast(c)), mountain, "its mana cost needs {{R}}");
            if island && mountain {
                leave(&mut g, 0, &[]);
                assert!(!can(&g, Action::Cast(c)));
                act(&mut g, free);
                act(&mut g, Action::Target(obj(ring)));
                settle(&mut g);
                assert_eq!(zone(&g, ring), Zone::Graveyard);
                assert_eq!(life(&g), vec![40; n], "no life paid");
            }
        }
    }
}

#[test]
fn whiplash_trap_costs_one_after_two_creatures_entered() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Whiplash Trap");
        let (a, b) = (put(&mut g, q, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
        // Your own creatures don't count.
        for _ in 0..2 {
            let e = hand(&mut g, 0, "Llanowar Elves");
            cast_with(&mut g, e, first);
        }
        untap(&mut g, 0);
        let trap = Action::CastAlternative(c);
        assert!(!can(&g, trap));
        assert_eq!(paid(&g, 0, Action::Cast(c), &[a, b]), 5);
        turn_of(&mut g, q);
        for k in 0..2 {
            let e = hand(&mut g, q, "Llanowar Elves");
            cast_with(&mut g, e, first);
            let mut h = g.clone();
            until_priority(&mut h, 0);
            assert_eq!(can(&h, trap), k == 1, "{} entered", k + 1);
        }
        until_priority(&mut g, 0);
        leave(&mut g, 0, &[("Island", 1)]);
        assert!(!can(&g, Action::Cast(c)));
        act(&mut g, trap);
        act(&mut g, Action::Target(obj(a)));
        assert!(!object_targets(&g).contains(&a), "two creatures");
        act(&mut g, Action::Target(obj(b)));
        assert_eq!(lands_untapped(&g, 0), 0);
        settle(&mut g);
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
        assert!(g.players[q].hand.contains(&a) && g.players[0].hand.contains(&b));
        assert_eq!(life(&g), vec![40; n], "no life paid");
        // The next turn it's over.
        turn_of(&mut g, 0);
        untap(&mut g, 0);
        let c = hand(&mut g, 0, "Whiplash Trap");
        assert!(!can(&g, Action::CastAlternative(c)));
    }
}

// ---- The search for targets a spell can be paid with ----

/// Every supported spell with two or more targets, against a board of 40 creatures where targets
/// both lower and raise costs, with too little, just too little and enough mana: the search looks at a
/// few hundred choices at most, though the worst card has more combinations than fit in a u64
/// (Firestorm, up to 20 targets).
#[test]
fn the_target_search_is_short_on_every_card() {
    let mut g = multi(4);
    put(&mut g, 0, "Elderwood Scion");
    put(&mut g, 1, "Kopala, Warden of Waves");
    for _ in 0..9 {
        put(&mut g, 0, "Serra Angel");
        put(&mut g, 1, "Merfolk Looter");
        put(&mut g, 2, "Serra Angel");
        put(&mut g, 3, "Mind Stone");
        put(&mut g, 3, "Serra Angel");
    }
    for _ in 0..12 {
        put(&mut g, 0, "City of Brass");
    }
    g.players[0].hand.clear();
    let s = set("CMD").unwrap();
    let (mut cards, mut worst) = (0, (0, String::new()));
    for (k, d) in s.defs.iter().enumerate() {
        let several = d.spell.iter().chain(d.modes.iter()).any(|a| a.targets.len() > 1);
        if !several || !s.supported.get(k).copied().unwrap_or(false) {
            continue;
        }
        cards += 1;
        let mv = d.cost.mana_value() as usize;
        for lands in [mv.saturating_sub(3), mv.saturating_sub(2), mv] {
            let mut h = g.clone();
            h.add_card(0, k, Zone::Hand);
            leave(&mut h, 0, &[("City of Brass", lands.min(12))]);
            h.w3cd.take_steps();
            h.legal_actions();
            worst = worst.max((h.w3cd.take_steps(), d.name.clone()));
        }
    }
    assert!(cards > 100, "{cards}");
    assert!(worst.0 > 0 && worst.0 < 1000, "{worst:?}");
}

#[test]
fn an_equip_cost_two_creatures_lower_needs_one_of_them() {
    let mut g = game2();
    let asp = put(&mut g, 0, "Bladegraft Aspirant"); // {1} less
    let cloud = put(&mut g, 0, "Cloud, Planet's Champion"); // {2} less
    let equip = Action::Activate(put(&mut g, 0, "Loxodon Warhammer"), 0); // {3}
    assert_eq!(paid(&g, 0, equip, &[asp]), 2);
    assert_eq!(paid(&g, 0, equip, &[cloud]), 1);
    leave(&mut g, 0, &[]);
    assert!(!can(&g, equip), "neither is free");
    leave(&mut g, 0, &[("Plains", 1)]);
    act(&mut g, equip);
    assert_eq!(object_targets(&g), vec![cloud]);
}

// ---- Older reductions and the increases added last (CR 601.2f) ----

/// `paid`, and that exactly the lands in `exact` are enough while one fewer of any isn't.
fn costs_at(g: &Game, p: usize, card: ObjId, target: ObjId, exact: &[(&str, usize)]) {
    let n: usize = exact.iter().map(|e| e.1).sum();
    let a = Action::Cast(card);
    assert_eq!(paid(g, p, a, &[target]), n, "the mana paid");
    let castable = |lands: &[(&str, usize)]| {
        let mut h = g.clone();
        leave(&mut h, p, lands);
        if !can(&h, a) {
            return false;
        }
        act(&mut h, a);
        object_targets(&h).contains(&target)
    };
    assert!(castable(exact), "castable with {exact:?}");
    for i in 0..exact.len() {
        let mut less = exact.to_vec();
        less[i].1 -= 1;
        assert!(!castable(&less), "not castable with {less:?}");
    }
}

#[test]
fn reductions_cover_a_tax_on_opponents_only() {
    // Lightning Strike {1}{R}; Ruby Medallion: red spells {1} less.
    for (taxer, tax) in [("God-Pharaoh's Statue", 2), ("Grand Arbiter Augustin IV", 1)] {
        let mut g = multi(4);
        put(&mut g, 2, taxer);
        let bear = put(&mut g, 3, "Serra Angel");
        let c = hand(&mut g, 0, "Lightning Strike");
        costs_at(&g, 0, c, bear, &[("Mountain", 2 + tax)]);
        for _ in 0..=tax {
            put(&mut g, 0, "Ruby Medallion");
        }
        costs_at(&g, 0, c, bear, &[("Mountain", 1)]); // 1 + tax - (1 + tax), and {R}
                                                      // Seat 1, another opponent with no Medallion, pays the tax; its controller doesn't.
        let (theirs, own) = (
            hand(&mut g, 1, "Lightning Strike"),
            hand(&mut g, 2, "Lightning Strike"),
        );
        until_priority(&mut g, 1);
        costs_at(&g, 1, theirs, bear, &[("Mountain", 2 + tax)]);
        until_priority(&mut g, 2);
        costs_at(&g, 2, own, bear, &[("Mountain", 2)]);
    }
}

#[test]
fn reductions_cover_a_tax_for_the_target() {
    for taxer in ["Charix, the Raging Isle", "Jubilant Skybonder"] {
        let mut g = multi(4);
        let taxed = put(&mut g, 2, taxer);
        let other = put(&mut g, 3, "Merfolk Looter");
        let c = hand(&mut g, 0, "Lightning Strike");
        costs_at(&g, 0, c, taxed, &[("Mountain", 4)]);
        costs_at(&g, 0, c, other, &[("Mountain", 2)]);
        for _ in 0..3 {
            put(&mut g, 0, "Ruby Medallion");
        }
        costs_at(&g, 0, c, taxed, &[("Mountain", 1)]); // 1 + 2 - 3, and {R}
        costs_at(&g, 0, c, other, &[("Mountain", 1)]);
        // Its controller's own spell isn't taxed.
        let own = hand(&mut g, 2, "Lightning Strike");
        until_priority(&mut g, 2);
        costs_at(&g, 2, own, taxed, &[("Mountain", 2)]);
    }
}

#[test]
fn reductions_cover_defense_grid() {
    // Defense Grid: each spell costs {3} more except during its controller's turn.
    let mut g = multi(4);
    put(&mut g, 0, "Defense Grid");
    let bear = put(&mut g, 3, "Serra Angel");
    let mine = hand(&mut g, 0, "Lightning Strike");
    costs_at(&g, 0, mine, bear, &[("Mountain", 2)]);
    for _ in 0..4 {
        put(&mut g, 2, "Ruby Medallion");
    }
    let (full, less) = (
        hand(&mut g, 1, "Lightning Strike"),
        hand(&mut g, 2, "Lightning Strike"),
    );
    until_priority(&mut g, 1);
    costs_at(&g, 1, full, bear, &[("Mountain", 5)]);
    until_priority(&mut g, 2);
    costs_at(&g, 2, less, bear, &[("Mountain", 1)]); // 1 + 3 - 4, and {R}
}

#[test]
fn a_reduction_smaller_than_the_generic_mana_costs_what_it_did() {
    // Luminous Rebuke {4}{W}, {3} less for a tapped creature: under each increase, 4 + tax - 3 and {W}.
    for (taxer, tax) in [
        ("God-Pharaoh's Statue", 2),
        ("Grand Arbiter Augustin IV", 1),
        ("Thalia, Guardian of Thraben", 1),
    ] {
        let mut g = multi(4);
        let t = put(&mut g, 2, taxer);
        let target = if g.def_of(t).types.creature {
            t
        } else {
            put(&mut g, 2, "Serra Angel")
        };
        let c = hand(&mut g, 0, "Luminous Rebuke");
        costs_at(&g, 0, c, target, &[("Plains", 5), ("Island", tax)]);
        g.objects[target.0 as usize].tapped = true;
        costs_at(&g, 0, c, target, &[("Plains", 1), ("Island", 1 + tax)]);
    }
    // Lightning Strike {1}{R} with one Medallion: 1 + tax - 1 and {R}.
    for (taxer, tax) in [("Charix, the Raging Isle", 2), ("Jubilant Skybonder", 2)] {
        let mut g = multi(4);
        let t = put(&mut g, 2, taxer);
        put(&mut g, 0, "Ruby Medallion");
        let c = hand(&mut g, 0, "Lightning Strike");
        costs_at(&g, 0, c, t, &[("Mountain", 1 + tax)]);
    }
    let mut g = multi(4);
    put(&mut g, 0, "Defense Grid");
    let bear = put(&mut g, 3, "Serra Angel");
    put(&mut g, 2, "Ruby Medallion");
    let c = hand(&mut g, 2, "Lightning Strike");
    until_priority(&mut g, 2);
    costs_at(&g, 2, c, bear, &[("Mountain", 4)]); // 1 + 3 - 1, and {R}
}

// ---- Two older faults in which casts are offered ----

/// Finishes choosing targets for the spell being cast, taking the first offered each time.
fn any_targets(g: &mut Game) {
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = g.legal_actions();
        let first = a.iter().copied().find(|a| matches!(a, Action::Target(_)));
        act(g, first.unwrap_or(Action::No));
    }
}

#[test]
fn comet_storm_kicks_use_the_whole_discount() {
    // {X}{R}{R}, {1} more a kick: X + kicks + tax - Medallions (at least 0) and {R}{R}.
    for n in [2, 4] {
        for (medallions, tax) in [(0, 0), (1, 0), (2, 0), (3, 0), (1, 2), (3, 2)] {
            let mut g = multi(n);
            for _ in 0..medallions {
                put(&mut g, 0, "Ruby Medallion");
            }
            if tax > 0 {
                put(&mut g, far(n), "God-Pharaoh's Statue");
            }
            for _ in 0..6 {
                put(&mut g, far(n), "Merfolk Looter");
            }
            let c = hand(&mut g, 0, "Comet Storm");
            for lands in 1..=5usize {
                for x in 0..3usize {
                    let price = |kicks: usize| 2 + (x + kicks + tax).saturating_sub(medallions);
                    let mut h = g.clone();
                    leave(&mut h, 0, &[("Mountain", lands)]);
                    let cast = Action::CastX(c, x as u8);
                    assert_eq!(can(&h, cast), price(0) <= lands, "X {x}, {lands} lands");
                    if !can(&h, cast) {
                        continue;
                    }
                    act(&mut h, cast);
                    let want: Vec<Action> = (0..=8)
                        .filter(|&k| price(k) <= lands)
                        .map(|k| Action::Amount(k as u8))
                        .collect();
                    let at = format!("{medallions} Medallions, tax {tax}, X {x}, {lands} lands");
                    assert_eq!(h.legal_actions(), want, "{at}");
                    for (k, &a) in want.iter().enumerate() {
                        let mut h = h.clone();
                        act(&mut h, a);
                        any_targets(&mut h);
                        assert_eq!(lands - lands_untapped(&h, 0), price(k), "{at}, {k} kicks");
                        assert_eq!(zone(&h, c), Zone::Stack);
                    }
                }
            }
        }
    }
}

/// What `c` can target with exactly `lands`; none if it can't be cast.
fn targets_with(g: &Game, p: usize, c: ObjId, lands: &[(&str, usize)]) -> Vec<ObjId> {
    let mut h = g.clone();
    leave(&mut h, p, lands);
    if !can(&h, Action::Cast(c)) {
        return Vec::new();
    }
    act(&mut h, Action::Cast(c));
    let mut v = object_targets(&h);
    v.sort();
    assert!(!v.is_empty(), "cast with no target it can be paid for");
    v
}

#[test]
fn a_tax_on_one_target_doesnt_hide_a_discount_for_another() {
    // Luminous Rebuke {4}{W}, {3} less for a tapped creature; {2} more for the opponent's flier or Charix.
    for n in [2, 4] {
        for taxer in ["Charix, the Raging Isle", "Jubilant Skybonder"] {
            let q = far(n);
            let mut g = multi(n);
            let taxed = put(&mut g, q, taxer);
            let (tapped, whole) = (put(&mut g, q, "Merfolk Looter"), put(&mut g, q, "Merfolk Looter"));
            g.objects[tapped.0 as usize].tapped = true;
            let c = hand(&mut g, 0, "Luminous Rebuke");
            let with = |g: &Game, k: usize| targets_with(g, 0, c, &[("Plains", k)]);
            assert_eq!(with(&g, 1), vec![], "{taxer}");
            for k in 2..5 {
                assert_eq!(
                    with(&g, k),
                    vec![tapped],
                    "{taxer}, {k} lands: only the cheap one"
                );
            }
            assert_eq!(with(&g, 5), vec![tapped, whole], "{taxer}");
            // Tapped, the taxed one costs 4.
            g.objects[taxed.0 as usize].tapped = true;
            assert_eq!(with(&g, 3), vec![tapped]);
            assert_eq!(with(&g, 4), vec![taxed, tapped]);
            // With no tapped creature it's 5, and nothing less is offered.
            for x in [taxed, tapped] {
                g.objects[x.0 as usize].tapped = false;
            }
            assert_eq!(with(&g, 4), vec![]);
            assert_eq!(with(&g, 5), vec![tapped, whole]);
        }
    }
}

#[test]
fn mystical_dispute_is_cheap_against_blue_beside_charix() {
    // {2}{U}, {2} less for a blue spell.
    for n in [2, 4] {
        for taxer in ["Charix, the Raging Isle", "Jubilant Skybonder"] {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, q, taxer);
            let angel = put(&mut g, 0, "Serra Angel");
            let blue = hand(&mut g, q, "Divination");
            let red = hand(&mut g, q, "Lightning Strike");
            let c = hand(&mut g, 0, "Mystical Dispute");
            turn_of(&mut g, q);
            let mut only_red = g.clone();
            act(&mut g, Action::Cast(blue));
            for g in [&mut g, &mut only_red] {
                act(g, Action::Cast(red));
                act(g, Action::Target(obj(angel)));
                until_priority(g, 0);
            }
            assert_eq!(targets_with(&g, 0, c, &[]), vec![]);
            for k in 1..3 {
                assert_eq!(
                    targets_with(&g, 0, c, &[("Island", k)]),
                    vec![blue],
                    "{taxer}, {k}"
                );
                assert_eq!(targets_with(&only_red, 0, c, &[("Island", k)]), vec![]);
            }
            let mut both = vec![blue, red];
            both.sort();
            assert_eq!(targets_with(&g, 0, c, &[("Island", 3)]), both);
            assert_eq!(targets_with(&only_red, 0, c, &[("Island", 3)]), vec![red]);
        }
    }
}

#[test]
fn not_of_this_world_is_free_for_a_big_creature_beside_charix() {
    // {7}, {7} less against what targets a creature you control with power 7 or greater.
    for n in [2, 4] {
        for taxer in ["Charix, the Raging Isle", "Jubilant Skybonder"] {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, q, taxer);
            let (big, small) = (
                put(&mut g, 0, "Ghalta, Primal Hunger"),
                put(&mut g, 0, "Serra Angel"),
            );
            let (a, b) = (hand(&mut g, q, "Murder"), hand(&mut g, q, "Murder"));
            let c = hand(&mut g, 0, "Not of This World");
            turn_of(&mut g, q);
            act(&mut g, Action::Cast(b));
            act(&mut g, Action::Target(obj(small)));
            let mut only_small = g.clone();
            until_priority(&mut only_small, 0);
            act(&mut g, Action::Cast(a));
            act(&mut g, Action::Target(obj(big)));
            until_priority(&mut g, 0);
            for k in [0, 5] {
                assert_eq!(targets_with(&g, 0, c, &[("Plains", k)]), vec![a], "{taxer}, {k}");
                assert_eq!(targets_with(&only_small, 0, c, &[("Plains", k)]), vec![]);
            }
            let seven = [("Plains", 5), ("Island", 2)];
            let mut both = vec![a, b];
            both.sort();
            assert_eq!(targets_with(&g, 0, c, &seven), both);
            assert_eq!(targets_with(&only_small, 0, c, &seven), vec![b]);
        }
    }
}

#[test]
fn pricing_each_target_beside_charix_is_short() {
    // 40 creatures to price, none cheap: one step for each and one to start.
    let mut g = multi(4);
    put(&mut g, 2, "Charix, the Raging Isle");
    for q in 0..3 {
        for _ in 0..13 {
            put(&mut g, q, "Serra Angel");
        }
    }
    let c = hand(&mut g, 0, "Luminous Rebuke");
    leave(&mut g, 0, &[("Plains", 4)]);
    g.w3cd.take_steps();
    assert!(!can(&g, Action::Cast(c)));
    assert_eq!(g.w3cd.take_steps(), 41);
    leave(&mut g, 0, &[("Plains", 1)]);
    assert!(!can(&g, Action::Cast(c)));
    assert_eq!(g.w3cd.take_steps(), 1, "no target can make it that cheap");
}

// ---- Delve for a spell its targets price ----

/// Finishes the cast that's under way in every way there is: each choice of delve and of targets.
/// Every one must end with the spell on the stack.
fn every_way(g: Game, c: ObjId, out: &mut Vec<Game>) {
    let choices = match g.pending {
        Pending::ChooseTarget(_) => g.legal_actions(),
        Pending::Decide(_) if zone(&g, c) != Zone::Stack => {
            let l = g.legal_actions();
            if l.iter().all(|a| matches!(a, Action::Amount(_))) {
                l
            } else {
                l[..1].to_vec() // which cards to exile: they're all alike
            }
        }
        _ => {
            assert_eq!(zone(&g, c), Zone::Stack, "the cast was dropped");
            return out.push(g);
        }
    };
    assert!(!choices.is_empty(), "nothing to choose at {:?}", g.pending);
    for a in choices {
        let mut h = g.clone();
        act(&mut h, a);
        every_way(h, c, out);
    }
}

#[test]
fn a_spell_priced_by_its_target_can_be_cast_with_delve() {
    for n in [2, 4] {
        let q = far(n);
        // (spell, its land, its colored mana, what's on the battlefield)
        for (name, land, colored, board) in [
            ("Luminous Rebuke", "Plains", 1, "tapped"),
            ("Luminous Rebuke", "Plains", 1, "scion"),
            ("Luminous Rebuke", "Plains", 1, "charix"),
            ("Bitter Downfall", "Swamp", 1, "hurt"),
            ("Murder", "Swamp", 2, "scion"),
            ("Murder", "Swamp", 2, "charix"),
            ("Dragon's Prey", "Swamp", 1, "dragon"),
        ] {
            let mut g = multi(n);
            let teval = put(&mut g, 0, "Teval, Arbiter of Virtue");
            let mut creatures = vec![teval, put(&mut g, q, "Merfolk Looter")];
            let one = match board {
                "scion" => put(&mut g, 0, "Elderwood Scion"),
                "charix" => put(&mut g, q, "Charix, the Raging Isle"),
                "dragon" => put(&mut g, q, "Shivan Dragon"),
                _ => put(&mut g, q, "Serra Angel"),
            };
            creatures.push(one);
            match board {
                "tapped" => g.objects[one.0 as usize].tapped = true,
                "hurt" => g.objects[one.0 as usize].damage = 1,
                _ => {}
            }
            let c = hand(&mut g, 0, name);
            let prices: Vec<usize> = creatures
                .iter()
                .map(|&t| paid(&g, 0, Action::Cast(c), &[t]))
                .collect();
            assert!(
                prices.iter().any(|&p| p != prices[1]),
                "{name}, {board}: {prices:?}"
            );
            for cards in 0..4 {
                let mut g = g.clone();
                for _ in 0..cards {
                    graveyard(&mut g, 0, "Plains");
                }
                for lands in 0..=5 {
                    let mut h = g.clone();
                    leave(&mut h, 0, &[(land, lands)]);
                    let at = format!("{name}, {board}, {cards} cards, {lands} lands, {n} seats");
                    // Every target, with each number of cards that pays for generic mana.
                    let mut want = Vec::new();
                    for (i, &p) in prices.iter().enumerate() {
                        for k in 0..=cards.min(p - colored) {
                            if p - k <= lands {
                                want.push((creatures[i], k));
                            }
                        }
                    }
                    want.sort();
                    assert_eq!(can(&h, Action::Cast(c)), !want.is_empty(), "{at}");
                    if want.is_empty() {
                        continue;
                    }
                    act(&mut h, Action::Cast(c));
                    let mut ways = Vec::new();
                    every_way(h, c, &mut ways);
                    let mut got = Vec::new();
                    for w in &ways {
                        let spell = w.items.iter().find(|i| i.source == c).expect("cast");
                        let Some(&bolt_core::game::Chosen::Object(t, _)) = spell.targets.first() else {
                            panic!("no target");
                        };
                        let k = cards - w.players[0].graveyard.len();
                        let i = creatures.iter().position(|&x| x == t).unwrap();
                        assert_eq!(lands - lands_untapped(w, 0), prices[i] - k, "{at}");
                        got.push((t, k));
                    }
                    got.sort();
                    assert_eq!(got, want, "{at}");
                }
            }
        }
    }
}

#[test]
fn no_legal_action_leaves_the_game_as_it_was() {
    // Teval gives spells delve; each action offered must lead somewhere (f3's rule).
    for n in [2, 4] {
        for (name, land) in [("Luminous Rebuke", "Plains"), ("Bitter Downfall", "Swamp")] {
            let mut g = multi(n);
            put(&mut g, 0, "Teval, Arbiter of Virtue");
            let t = put(&mut g, far(n), "Serra Angel");
            g.objects[t.0 as usize].tapped = true;
            g.objects[t.0 as usize].damage = 1;
            let c = hand(&mut g, 0, name);
            for cards in 0..4 {
                for lands in 0..=5 {
                    let mut h = g.clone();
                    for _ in 0..cards {
                        graveyard(&mut h, 0, "Plains");
                    }
                    leave(&mut h, 0, &[(land, lands)]);
                    let offered = h.legal_actions();
                    for a in offered {
                        let mut after = h.clone();
                        act(&mut after, a);
                        let at = format!("{a:?}: {name}, {cards} cards, {lands} lands, {n} seats");
                        let same = after.pending == h.pending
                            && after.items.len() == h.items.len()
                            && after.battlefield == h.battlefield
                            && after.players[0].hand == h.players[0].hand
                            && after.players[0].graveyard == h.players[0].graveyard;
                        assert!(!same, "nothing happened: {at}");
                        if a == Action::Cast(c) {
                            assert!(!after.legal_actions().is_empty(), "{at}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn delve_of_a_spell_with_one_price_is_as_it_was() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, far(n), "Charix, the Raging Isle"); // no targets: no tax
        let c = hand(&mut g, 0, "Treasure Cruise"); // {7}{U}
        for _ in 0..5 {
            graveyard(&mut g, 0, "Plains");
        }
        leave(&mut g, 0, &[("Island", 1), ("Plains", 4)]);
        act(&mut g, Action::Cast(c));
        assert_eq!(g.legal_actions(), (3..6).map(Action::Amount).collect::<Vec<_>>());
        let mut g = multi(n);
        put(&mut g, 0, "Teval, Arbiter of Virtue");
        put(&mut g, 0, "Merfolk Looter");
        let c = hand(&mut g, 0, "Murder"); // {1}{B}{B}
        graveyard(&mut g, 0, "Plains");
        graveyard(&mut g, 0, "Plains");
        act(&mut g, Action::Cast(c));
        assert_eq!(g.legal_actions(), vec![Action::Amount(0), Action::Amount(1)]);
    }
}

// ---- "Another target" can't be a player already chosen ----

/// Casts Comet Storm with X, kicked `kicks` times.
fn storm(g: &mut Game, c: ObjId, x: u8, kicks: u8) {
    act(g, Action::CastX(c, x));
    act(g, Action::Amount(kicks));
}

/// The most kicks offered for Comet Storm with X.
fn most_kicks(g: &Game, c: ObjId, x: u8) -> Option<u8> {
    let mut h = g.clone();
    act(&mut h, Action::CastX(c, x));
    let kicks = h.legal_actions().into_iter().filter_map(|a| match a {
        Action::Amount(k) => Some(k),
        _ => None,
    });
    kicks.max()
}

#[test]
fn comet_storm_takes_different_targets_for_its_kicks() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let (a, b) = (put(&mut g, q, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
        let c = hand(&mut g, 0, "Comet Storm");
        let every: Vec<Target> = (0..n).map(Target::Player).chain([obj(b), obj(a)]).collect();
        for kicks in 1..3u8 {
            for order in [
                [Target::Player(q), obj(a), Target::Player(0)],
                [obj(a), Target::Player(q), obj(b)],
                [Target::Player(q), Target::Player(0), obj(a)],
            ] {
                let mut h = g.clone();
                leave(&mut h, 0, &[("Mountain", 5), ("Plains", 1)]);
                storm(&mut h, c, 2, kicks);
                let picked = &order[..=kicks as usize];
                for (i, &t) in picked.iter().enumerate() {
                    let offered = h.legal_actions();
                    for &e in &every {
                        let free = !picked[..i].contains(&e);
                        assert_eq!(
                            offered.contains(&Action::Target(e)),
                            free,
                            "{e:?} after {i} of {order:?}"
                        );
                    }
                    assert!(!offered.contains(&Action::No), "one target for each kick");
                    act(&mut h, Action::Target(t));
                }
                settle(&mut h);
                let mut want = vec![40; n];
                for t in picked {
                    if let Target::Player(p) = t {
                        want[*p] = 38;
                    }
                }
                assert_eq!(life(&h), want, "2 to each, once");
                assert_eq!(h.obj(a).damage, 2 * picked.contains(&obj(a)) as i32);
                assert_eq!(h.obj(b).damage, 2 * picked.contains(&obj(b)) as i32);
            }
        }
    }
}

#[test]
fn comet_storm_isnt_kicked_past_its_targets() {
    // CR 601.2c: every kick needs a target of its own. With only players there are n - 1 kicks.
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Comet Storm");
        assert_eq!(most_kicks(&g, c, 1), Some(n as u8 - 1));
        storm(&mut g, c, 1, n as u8 - 1);
        any_targets(&mut g);
        settle(&mut g);
        assert_eq!(life(&g), vec![39; n]);
        // Its text has no limit, the script's is eight targets.
        let mut g = multi(n);
        for _ in 0..12 {
            put(&mut g, far(n), "Serra Angel");
        }
        let c = hand(&mut g, 0, "Comet Storm");
        assert_eq!(most_kicks(&g, c, 1), Some(7));
    }
}

#[test]
fn comet_storms_kicks_count_only_targets_it_can_pay_for() {
    // Two players and Charix ({2} more): the second kick needs Charix.
    let mut g = multi(2);
    let charix = put(&mut g, 1, "Charix, the Raging Isle");
    let c = hand(&mut g, 0, "Comet Storm");
    for (lands, kicks) in [(2, 0), (3, 1), (4, 1), (5, 1), (6, 2), (7, 2)] {
        let mut h = g.clone();
        leave(&mut h, 0, &[("Mountain", 2), ("Plains", lands - 2)]);
        assert_eq!(most_kicks(&h, c, 0), Some(kicks), "{lands} lands");
        storm(&mut h, c, 0, kicks);
        assert_eq!(
            object_targets(&h).contains(&charix),
            lands >= 6 || (kicks == 1 && lands == 5)
        );
        any_targets(&mut h);
        assert_eq!(zone(&h, c), Zone::Stack);
        let tax = if h.items.iter().any(|i| i.targets.len() == 3) {
            2
        } else {
            0
        };
        assert_eq!(lands_untapped(&h, 0), lands - 2 - kicks as usize - tax);
    }
}

#[test]
fn drakuseths_other_targets_are_different_players() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let d = put(&mut g, 0, "Drakuseth, Maw of Flames");
        attack(&mut g, &[(d, q)]);
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            let a = first(&g);
            act(&mut g, a);
        }
        act(&mut g, Action::Target(Target::Player(q)));
        assert!(!can(&g, Action::Target(Target::Player(q))), "other targets");
        assert!(can(&g, Action::No), "up to two");
        act(&mut g, Action::Target(Target::Player(0)));
        assert!(!can(&g, Action::Target(Target::Player(0))));
        assert!(!can(&g, Action::Target(Target::Player(q))));
        act(&mut g, Action::Target(obj(d)));
        let before = life(&g);
        resolve_all(&mut g, &[]);
        let after = life(&g);
        assert_eq!((before[q] - after[q], before[0] - after[0]), (4, 3));
    }
}

#[test]
fn boulder_dashes_other_target_is_another_player() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Boulder Dash");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(q)));
        assert!(!can(&g, Action::Target(Target::Player(q))), "any other target");
        act(&mut g, Action::Target(Target::Player(0)));
        settle(&mut g);
        let mut want = vec![40; n];
        want[q] = 38;
        want[0] = 39;
        assert_eq!(life(&g), want);
    }
}

/// Chooses players `q` then 0 for the spell being cast; neither can be chosen again.
fn two_players(g: &mut Game, q: usize) {
    act(g, Action::Target(Target::Player(q)));
    assert!(!can(g, Action::Target(Target::Player(q))), "one \"target\" word");
    act(g, Action::Target(Target::Player(0)));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert!(!can(g, Action::Target(Target::Player(q))) && !can(g, Action::Target(Target::Player(0))));
        act(g, Action::No);
    }
    settle(g);
}

#[test]
fn prismari_charm_pings_two_different_players() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Prismari Charm");
        act(&mut g, Action::CastModal(c, 1));
        two_players(&mut g, q);
        let mut want = vec![40; n];
        (want[q], want[0]) = (39, 39);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn jayas_inferno_burns_different_players() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Doc Aurlock, Grizzled Genius"); // a legendary creature
        let c = hand(&mut g, 0, "Jaya's Immolating Inferno");
        act(&mut g, Action::CastX(c, 2));
        two_players(&mut g, q);
        let mut want = vec![40; n];
        (want[q], want[0]) = (38, 38);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn firestorm_burns_x_different_targets() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        g.players[0].hand.clear();
        let c = hand(&mut g, 0, "Firestorm");
        for _ in 0..6 {
            hand(&mut g, 0, "Plains");
        }
        // With only the players to choose, X is at most their number.
        let most = |g: &Game| {
            let l = g.legal_actions();
            let xs = l.iter().filter_map(|a| match a {
                Action::CastX(x, k) if *x == c => Some(*k as usize),
                _ => None,
            });
            xs.max()
        };
        assert_eq!(most(&g), Some(n));
        let mut h = g.clone();
        put(&mut h, q, "Serra Angel");
        assert_eq!(most(&h), Some(n + 1));
        act(&mut g, Action::CastX(c, 2));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            let a = first(&g); // the discards
            act(&mut g, a);
        }
        two_players(&mut g, q);
        let mut want = vec![40; n];
        (want[q], want[0]) = (38, 38);
        assert_eq!(life(&g), want);
        assert_eq!(g.players[0].hand.len(), 4);
    }
}

// ---- Older reductions under the other increases ----

#[test]
fn reductions_cover_redirect_lightnings_additional_cost() {
    // {R}, and 5 life or {2}.
    for n in [2, 4] {
        for (medallions, price) in [(0, 3), (1, 2), (2, 1), (3, 1)] {
            let mut g = multi(n);
            for _ in 0..medallions {
                put(&mut g, 0, "Ruby Medallion");
            }
            let angel = put(&mut g, 0, "Serra Angel");
            let strike = hand(&mut g, far(n), "Lightning Strike");
            let c = hand(&mut g, 0, "Redirect Lightning");
            until_priority(&mut g, far(n));
            act(&mut g, Action::Cast(strike));
            act(&mut g, Action::Target(obj(angel)));
            until_priority(&mut g, 0);
            costs_at(&g, 0, c, strike, &[("Mountain", price)]);
            let mut h = g.clone();
            act(&mut h, Action::Cast(c));
            act(&mut h, Action::Target(obj(strike)));
            assert_eq!(life(&h), vec![40; n], "no life paid");
        }
    }
}

#[test]
fn reductions_cover_dragons_prey_on_a_dragon() {
    // {2}{B}, {2} more for a Dragon.
    for (medallions, dragon, other) in [(0, 5, 3), (1, 4, 2), (3, 2, 1), (4, 1, 1)] {
        let mut g = multi(4);
        for _ in 0..medallions {
            put(&mut g, 0, "Jet Medallion");
        }
        let (d, o) = (put(&mut g, 2, "Shivan Dragon"), put(&mut g, 2, "Merfolk Looter"));
        let c = hand(&mut g, 0, "Dragon's Prey");
        costs_at(&g, 0, c, d, &[("Swamp", dragon)]);
        costs_at(&g, 0, c, o, &[("Swamp", other)]);
    }
}

#[test]
fn reductions_cover_tithe_taker_on_its_controllers_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let taker = put(&mut g, q, "Tithe Taker");
        let c = hand(&mut g, 0, "Lightning Strike");
        costs_at(&g, 0, c, taker, &[("Mountain", 2)]); // your turn: no tax
        turn_of(&mut g, q);
        until_priority(&mut g, 0);
        costs_at(&g, 0, c, taker, &[("Mountain", 3)]);
        for _ in 0..2 {
            put(&mut g, 0, "Ruby Medallion");
        }
        costs_at(&g, 0, c, taker, &[("Mountain", 1)]); // 1 + 1 - 2, and {R}
    }
}

#[test]
fn reductions_cover_lane_ds_increases() {
    for n in [2, 4] {
        let q = far(n);
        for (taxer, tax) in [
            ("Kopala, Warden of Waves", 2),
            ("Elderwood Scion", 2),
            ("Thalia, the Survivor", 1),
        ] {
            let mut g = multi(n);
            let t = put(&mut g, q, taxer);
            let c = hand(&mut g, 0, "Lightning Strike");
            costs_at(&g, 0, c, t, &[("Mountain", 2 + tax)]);
            put(&mut g, 0, "Ruby Medallion");
            costs_at(&g, 0, c, t, &[("Mountain", 1 + tax)]); // smaller than the generic mana
            for _ in 0..tax {
                put(&mut g, 0, "Ruby Medallion");
            }
            costs_at(&g, 0, c, t, &[("Mountain", 1)]);
        }
        // Mind Stone {2}, {2} more under their Aura of Silence; Etherium Sculptor: artifacts {1} less.
        let mut g = multi(n);
        put(&mut g, q, "Aura of Silence");
        let c = hand(&mut g, 0, "Mind Stone");
        for sculptors in 0..5 {
            costs(&g, 0, c, &[("Plains", 4 - sculptors)]);
            put(&mut g, 0, "Etherium Sculptor");
        }
    }
}

#[test]
fn only_cycling_counts_as_a_cycling_ability() {
    // Channel, transmute and the like discard their card too, but aren't cycling.
    for n in [2, 4] {
        let mut g = multi(n);
        let land = graveyard(&mut g, 0, "Tranquil Thicket");
        for name in [
            "Otawara, Soaring City",
            "Tolaria West",
            "Greater Tanuki",
            "The Masters of Evil",
        ] {
            let c = graveyard(&mut g, 0, name);
            assert!(g
                .def_of(c)
                .activated
                .iter()
                .any(|a| a.from_hand_discard && !a.cycling));
        }
        let typed = graveyard(&mut g, 0, "Ash Barrens"); // basic landcycling
        let moloch = hand(&mut g, 0, "Rooting Moloch");
        act(&mut g, Action::Cast(moloch));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        let mut offered = object_targets(&g);
        offered.sort();
        assert_eq!(offered, vec![land, typed]);
    }
}

#[test]
fn a_triggers_target_doesnt_price_its_sources_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let asp = put(&mut g, 0, "Bladegraft Aspirant");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let maul = hand(&mut g, 0, "Maul of the Skyclaves");
        // It enters and attaches to the Elves.
        cast_with(&mut g, maul, pick(vec![obj(elves)]));
        assert_eq!(g.obj(maul).attached_to.map(|e| e.0), Some(elves));
        untap(&mut g, 0);
        // Equip {2}{W}{W}: {1} less for the Aspirant, whatever the trigger targeted.
        let equip = Action::Activate(maul, 0);
        assert_eq!(paid(&g, 0, equip, &[asp]), 3);
        leave(&mut g, 0, &[("Plains", 3)]);
        act(&mut g, equip);
        assert_eq!(object_targets(&g), vec![asp]);
    }
}
