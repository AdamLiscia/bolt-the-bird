//! Cards push 4, core piece "reduce". Scripts in src/scripts/w4_c_reduce.rs; the rules are bolt-core
//! game/w3c_d.rs and game/w4c_reduce.rs. Helpers copied from tests/w3_c_d.rs.
//!
//! Not here yet:
//! Tezzeret, Betrayer of Flesh: [needs:cost] "the first activated ability of an artifact you activate
//! each turn costs {2} less" counts mana abilities too, and those with a cost (Dimir Signet, Prismatic
//! Lens: `CardDef::paid_mana`) are paid for in the mana solver, which has no cost changes. Also his -2:
//! an artifact becomes a creature for good, a Vehicle keeping its own power and toughness.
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

/// Player `p`'s basic lands named `name`.
fn basics(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    named(g, p, name)
}

/// `multi` with ten of each basic land per player.
fn rich(n: usize) -> Game {
    let mut g = game_with(n, 10);
    g.multi_combat = n > 2;
    g
}

fn cards_in_hand(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_REDUCE_SCRIPTED {
        supported(name);
    }
}

#[test]
fn tamiyos_logbook_counts_your_other_artifacts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let book = put(&mut g, 0, "Tamiyo's Logbook");
        for p in 1..n {
            put(&mut g, p, "Loxodon Warhammer"); // not yours
        }
        let a = Action::Activate(book, 0);
        assert_eq!(paid(&g, 0, a, &[]), 6, "it doesn't count itself");
        put(&mut g, 0, "Tamiyo's Logbook");
        put(&mut g, 0, "Loxodon Warhammer");
        assert_eq!(paid(&g, 0, a, &[]), 4);
        leave(&mut g, 0, &[("Island", 1), ("Plains", 2)]);
        assert!(!can(&g, a));
        leave(&mut g, 0, &[("Plains", 5)]);
        assert!(!can(&g, a), "{{U}} stays");
        leave(&mut g, 0, &[("Island", 1), ("Plains", 3)]);
        let before = cards_in_hand(&g, 0);
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(cards_in_hand(&g, 0), before + 1);
        // Never less than {U}.
        for _ in 0..7 {
            put(&mut g, 0, "Swiftfoot Boots");
        }
        turn_of(&mut g, 0);
        assert_eq!(paid(&g, 0, a, &[]), 1);
    }
}

#[test]
fn professor_hojo_makes_the_first_ability_at_your_creature_cheaper() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hojo = put(&mut g, 0, "Professor Hojo");
        let theirs = put(&mut g, far(n), "Serra Angel");
        let ship = put(&mut g, 0, "Predator, Flagship"); // {2}: target creature gains flying
        let hammer = put(&mut g, 0, "Loxodon Warhammer"); // equip {3}
        let fly = Action::Activate(ship, 0);
        let equip = Action::Activate(hammer, 0);
        assert_eq!(paid(&g, 0, fly, &[hojo]), 0);
        assert_eq!(paid(&g, 0, fly, &[theirs]), 2);
        assert_eq!(paid(&g, 0, equip, &[hojo]), 1);
        // With no mana the ability can only be aimed at your creature.
        let mut h = g.clone();
        leave(&mut h, 0, &[]);
        act(&mut h, fly);
        assert_eq!(object_targets(&h), vec![hojo]);
        // One at another player's creature isn't the first of these, and draws nothing.
        let before = cards_in_hand(&g, 0);
        act(&mut g, fly);
        act(&mut g, Action::Target(obj(theirs)));
        settle(&mut g);
        assert_eq!(cards_in_hand(&g, 0), before);
        assert_eq!(paid(&g, 0, equip, &[hojo]), 1);
        act(&mut g, equip);
        act(&mut g, Action::Target(obj(hojo)));
        settle(&mut g);
        assert_eq!(g.obj(hammer).attached_to.map(|e| e.0), Some(hojo));
        assert_eq!(cards_in_hand(&g, 0), before + 1);
        // The second costs its full price and draws nothing more.
        untap(&mut g, 0);
        assert_eq!(paid(&g, 0, fly, &[hojo]), 2);
        act(&mut g, fly);
        act(&mut g, Action::Target(obj(hojo)));
        settle(&mut g);
        assert_eq!(cards_in_hand(&g, 0), before + 1);
        // On another player's turn nothing is cheaper.
        turn_of(&mut g, far(n));
        until_priority(&mut g, 0);
        assert_eq!(paid(&g, 0, fly, &[hojo]), 2);
        // Your next turn is a new one.
        turn_of(&mut g, 0);
        assert_eq!(paid(&g, 0, fly, &[hojo]), 0);
    }
}

#[test]
fn professor_hojo_counts_an_ability_activated_before_he_came() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let ship = put(&mut g, 0, "Predator, Flagship");
    let hojo = hand(&mut g, 0, "Professor Hojo");
    let fly = Action::Activate(ship, 0);
    act(&mut g, fly);
    act(&mut g, Action::Target(obj(elves)));
    settle(&mut g);
    untap(&mut g, 0);
    cast_with(&mut g, hojo, first);
    untap(&mut g, 0);
    assert_eq!(paid(&g, 0, fly, &[elves]), 2, "it would be the second");
    let before = cards_in_hand(&g, 0);
    act(&mut g, fly);
    act(&mut g, Action::Target(obj(elves)));
    settle(&mut g);
    assert_eq!(cards_in_hand(&g, 0), before + 1, "the first he saw");
}

#[test]
fn professor_hojo_sees_every_players_abilities_but_no_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hojo = put(&mut g, 0, "Professor Hojo");
        let staff = put(&mut g, far(n), "Staff of Nin"); // {T}: 1 damage to any target
        let bolt = hand(&mut g, 0, "Shock");
        let angel = put(&mut g, 0, "Serra Angel");
        let before = cards_in_hand(&g, 0);
        cast_with(&mut g, bolt, pick(vec![obj(angel)]));
        assert_eq!(cards_in_hand(&g, 0), before - 1, "a spell isn't an ability");
        turn_of(&mut g, far(n));
        let before = cards_in_hand(&g, 0);
        let ping = (0..g.def_of(staff).activated.len())
            .map(|k| Action::Activate(staff, k))
            .find(|&a| can(&g, a))
            .expect("the Staff's ability");
        // At a player: nothing.
        let mut h = g.clone();
        act(&mut h, ping);
        act(&mut h, Action::Target(Target::Player(0)));
        settle(&mut h);
        assert_eq!(cards_in_hand(&h, 0), before);
        act(&mut g, ping);
        act(&mut g, Action::Target(obj(hojo)));
        settle(&mut g);
        assert_eq!(cards_in_hand(&g, 0), before + 1);
        assert_eq!(g.obj(hojo).damage, 1);
    }
}

#[test]
fn pteramander_adapts_for_less() {
    let mut g = game2();
    let drake = put(&mut g, 0, "Pteramander");
    assert!(g.keywords(drake).has(Keywords::FLYING));
    let a = Action::Activate(drake, 0);
    assert_eq!(paid(&g, 0, a, &[]), 8);
    graveyard(&mut g, 1, "Shock"); // not yours
    graveyard(&mut g, 0, "Serra Angel");
    assert_eq!(paid(&g, 0, a, &[]), 8);
    for name in ["Shock", "Damnation", "Opt"] {
        graveyard(&mut g, 0, name);
    }
    assert_eq!(paid(&g, 0, a, &[]), 5);
    leave(&mut g, 0, &[("Island", 1), ("Plains", 3)]);
    assert!(!can(&g, a));
    leave(&mut g, 0, &[("Island", 1), ("Plains", 4)]);
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((g.power(drake), g.toughness(drake)), (5, 5));
    for _ in 0..9 {
        graveyard(&mut g, 0, "Shock");
    }
    untap(&mut g, 0);
    assert_eq!(paid(&g, 0, a, &[]), 1, "{{U}} stays");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.power(drake), 5, "it has counters already");
}

#[test]
fn rumbleweed_counts_your_land_cards_and_pumps_the_others() {
    for n in [2, 4] {
        let mut g = rich(n);
        let weed = hand(&mut g, 0, "Rumbleweed");
        costs(&g, 0, weed, &[("Forest", 1), ("Plains", 10)]);
        graveyard(&mut g, far(n), "Forest"); // not yours
        graveyard(&mut g, 0, "Shock");
        for _ in 0..4 {
            graveyard(&mut g, 0, "Island");
        }
        costs(&g, 0, weed, &[("Forest", 1), ("Plains", 6)]);
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, far(n), "Serra Angel");
        cast_with(&mut g, weed, first);
        assert_eq!((g.power(weed), g.toughness(weed)), (8, 8), "not itself");
        for k in [Keywords::REACH, Keywords::VIGILANCE, Keywords::TRAMPLE] {
            assert!(g.keywords(weed).has(k));
        }
        assert_eq!((g.power(elves), g.toughness(elves)), (4, 4));
        assert!(g.keywords(elves).has(Keywords::TRAMPLE));
        assert_eq!(g.power(theirs), 4);
        turn_of(&mut g, 1);
        assert_eq!((g.power(elves), g.toughness(elves)), (1, 1));
        assert!(!g.keywords(elves).has(Keywords::TRAMPLE));
    }
}

#[test]
fn blood_for_the_blood_god_counts_this_turns_dead() {
    for n in [2, 4] {
        let mut g = rich(n);
        let blood = hand(&mut g, 0, "Blood for the Blood God!");
        hand(&mut g, 0, "Opt");
        costs(&g, 0, blood, &[("Swamp", 2), ("Mountain", 1), ("Plains", 8)]);
        put(&mut g, 0, "Llanowar Elves");
        for _ in 0..2 {
            put(&mut g, far(n), "Serra Angel");
        }
        put(&mut g, 1, "Loxodon Warhammer"); // no creature
        let wrath = hand(&mut g, 0, "Damnation");
        cast_with(&mut g, wrath, first);
        untap(&mut g, 0);
        costs(&g, 0, blood, &[("Swamp", 2), ("Mountain", 1), ("Plains", 5)]);
        // Next turn they're forgotten.
        let mut h = g.clone();
        turn_of(&mut h, 1);
        until_priority(&mut h, 0);
        assert_eq!(paid(&h, 0, Action::Cast(blood), &[]), 11);
        cast_with(&mut g, blood, first);
        assert_eq!(cards_in_hand(&g, 0), 8);
        let mut want = vec![32; n];
        want[0] = 40;
        assert_eq!(life(&g), want);
        assert_eq!(zone(&g, blood), Zone::Exile);
    }
}

#[test]
fn hour_of_revelation_counts_every_players_nonlands() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hour = hand(&mut g, 0, "Hour of Revelation");
        for k in 0..9 {
            put(&mut g, k % n, ["Loxodon Warhammer", "Serra Angel"][k % 2]);
        }
        costs(&g, 0, hour, &[("Plains", 3), ("Island", 3)]);
        put(&mut g, far(n), "Swiftfoot Boots"); // the tenth
        costs(&g, 0, hour, &[("Plains", 3)]);
        let lands: Vec<usize> = (0..n)
            .map(|p| g.permanents(p).filter(|&x| g.def_of(x).types.land).count())
            .collect();
        cast_with(&mut g, hour, first);
        for p in 0..n {
            assert_eq!(g.permanents(p).count(), lands[p], "seat {p} keeps only its lands");
        }
    }
}

#[test]
fn arm_mounted_anchor_equips_free_with_an_empty_hand() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let anchor = put(&mut g, 0, "Arm-Mounted Anchor");
    let equip = Action::Activate(anchor, 0);
    for c in g.players[0].hand.clone() {
        g.move_card(c, Zone::Graveyard);
    }
    assert_eq!(paid(&g, 0, equip, &[elves]), 0);
    hand(&mut g, 0, "Opt");
    assert_eq!(paid(&g, 0, equip, &[elves]), 0);
    hand(&mut g, 0, "Opt");
    assert_eq!(paid(&g, 0, equip, &[elves]), 2);
    leave(&mut g, 0, &[("Plains", 1)]);
    assert!(!can(&g, equip));
    leave(&mut g, 0, &[("Plains", 2)]);
    act(&mut g, equip);
    act(&mut g, Action::Target(obj(elves)));
    settle(&mut g);
    assert_eq!((g.power(elves), g.toughness(elves)), (3, 3));
    assert!(g.keywords(elves).has(Keywords::MENACE));
}

#[test]
fn arm_mounted_anchor_lets_you_keep_a_card_for_a_pirate() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elves = put(&mut g, 0, "Llanowar Elves");
        let anchor = put(&mut g, 0, "Arm-Mounted Anchor");
        for c in g.players[0].hand.clone() {
            g.move_card(c, Zone::Graveyard);
        }
        let pirate = hand(&mut g, 0, "Spectral Sailor");
        act(&mut g, Action::Activate(anchor, 0));
        act(&mut g, Action::Target(obj(elves)));
        settle(&mut g);
        let opt = hand(&mut g, 0, "Opt");
        attack(&mut g, &[(elves, far(n))]);
        while !matches!(g.pending, Pending::Decide(_)) {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        let mut want = vec![40; n];
        want[far(n)] = 37;
        assert_eq!(life(&g), want);
        assert_eq!(cards_in_hand(&g, 0), 4, "two drawn");
        assert_eq!(g.legal_actions().len(), 4, "any card first");
        // The Pirate is enough.
        let mut one = g.clone();
        act(&mut one, Action::Discard(pirate));
        assert_eq!(one.legal_actions().len(), 4, "another, or no more");
        assert!(!can(&one, Action::Discard(pirate)));
        let mut both = one.clone();
        act(&mut one, Action::No);
        assert_eq!((zone(&one, pirate), cards_in_hand(&one, 0)), (Zone::Graveyard, 3));
        // But two cards are allowed as well.
        act(&mut both, Action::Discard(opt));
        assert_eq!(
            (zone(&both, pirate), zone(&both, opt)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(cards_in_hand(&both, 0), 2);
        // Without it, two.
        act(&mut g, Action::Discard(opt));
        assert_eq!(zone(&g, opt), Zone::Hand, "both go together");
        assert!(!can(&g, Action::No));
        assert_eq!(g.legal_actions().len(), 3);
        let other = g
            .legal_actions()
            .into_iter()
            .find(|&a| a != Action::Discard(pirate))
            .unwrap();
        act(&mut g, other);
        assert_eq!((zone(&g, opt), zone(&g, pirate)), (Zone::Graveyard, Zone::Hand));
        assert_eq!(cards_in_hand(&g, 0), 2);
    }
}

/// Casts `card` at these targets and resolves everything.
fn cast_at(g: &mut Game, card: ObjId, targets: &[ObjId]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(obj(t)));
    }
    settle(g);
}

#[test]
fn sentry_bot_counts_the_creatures_attacking_you() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bot = hand(&mut g, 0, "Sentry Bot");
        costs(&g, 0, bot, &[("Plains", 5)]);
        let q = far(n);
        let mut attackers: Vec<(ObjId, usize)> = (0..2).map(|_| (put(&mut g, q, "Serra Angel"), 0)).collect();
        if n > 2 {
            attackers.push((put(&mut g, q, "Serra Angel"), 1)); // attacks someone else
        }
        turn_of(&mut g, q);
        attack(&mut g, &attackers);
        until_priority(&mut g, 0);
        let before = g.players[0].energy;
        costs(&g, 0, bot, &[("Plains", 3)]);
        cast_with(&mut g, bot, first);
        assert_eq!(zone(&g, bot), Zone::Battlefield);
        assert_eq!(g.players[0].energy, before + 2);
    }
}

#[test]
fn sentry_bot_pays_three_energy_for_counters() {
    let mut g = game2();
    let bot = put(&mut g, 0, "Sentry Bot");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    for (energy, answer, counters) in [(2, None, 0), (3, Some(Action::No), 0), (4, Some(Action::Yes), 1)] {
        let mut h = g.clone();
        h.players[0].energy = energy;
        while !matches!(h.pending, Pending::Decide(_) | Pending::DeclareAttackers(_)) {
            act(&mut h, Action::PassPriority);
        }
        if let Some(a) = answer {
            act(&mut h, a);
        } else {
            assert!(!can(&h, Action::Yes), "two aren't enough");
        }
        assert_eq!(h.players[0].energy, energy - 3 * counters as u32);
        assert_eq!((h.obj(bot).counters, h.obj(elves).counters), (counters, counters));
        assert_eq!(h.obj(theirs).counters, 0);
    }
}

#[test]
fn strong_back_helps_auras_and_equip_at_its_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elves = put(&mut g, 0, "Llanowar Elves");
        let other = put(&mut g, 0, "Serra Angel");
        let hammer = put(&mut g, 0, "Loxodon Warhammer"); // equip {3}
        let wings = hand(&mut g, 0, "Almost Perfect"); // {4}{G}{W}
        let shock = hand(&mut g, 0, "Shock");
        let equip = Action::Activate(hammer, 0);
        assert_eq!(paid(&g, 0, Action::Cast(wings), &[elves]), 6);
        let back = hand(&mut g, 0, "Strong Back");
        assert_eq!(paid(&g, 0, Action::Cast(back), &[elves]), 3);
        cast_at(&mut g, back, &[elves]);
        assert_eq!((g.power(elves), g.toughness(elves)), (3, 3), "it counts itself");
        untap(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(wings), &[elves]), 3);
        assert_eq!(paid(&g, 0, Action::Cast(wings), &[other]), 6);
        assert_eq!(paid(&g, 0, Action::Cast(shock), &[elves]), 1);
        assert_eq!(paid(&g, 0, equip, &[elves]), 0);
        assert_eq!(paid(&g, 0, equip, &[other]), 3);
        let mut h = g.clone();
        leave(&mut h, 0, &[("Plains", 2), ("Forest", 1)]);
        act(&mut h, Action::Cast(wings));
        assert_eq!(object_targets(&h), vec![elves]);
        leave(&mut g, 0, &[]);
        act(&mut g, equip);
        assert_eq!(object_targets(&g), vec![elves]);
        act(&mut g, Action::Target(obj(elves)));
        settle(&mut g);
        assert_eq!(
            (g.power(elves), g.toughness(elves)),
            (8, 5),
            "two attached, and the Warhammer's +3/+0"
        );
        // Another player's Aura gets nothing off.
        let theirs = hand(&mut g, far(n), "Almost Perfect");
        turn_of(&mut g, far(n));
        assert_eq!(paid(&g, far(n), Action::Cast(theirs), &[elves]), 6);
    }
}

#[test]
fn epharas_dispersal_is_cheap_at_an_attacker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let attacker = put(&mut g, q, "Serra Angel");
        let home = put(&mut g, q, "Llanowar Elves");
        let spell = hand(&mut g, 0, "Ephara's Dispersal");
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[attacker]), 3);
        turn_of(&mut g, q);
        // It attacks another player at four seats: attacking is enough.
        attack(&mut g, &[(attacker, if n == 2 { 0 } else { 1 })]);
        until_priority(&mut g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[home]), 3);
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[attacker]), 1);
        leave(&mut g, 0, &[("Plains", 1)]);
        assert!(!can(&g, Action::Cast(spell)));
        leave(&mut g, 0, &[("Island", 1)]);
        act(&mut g, Action::Cast(spell));
        assert_eq!(object_targets(&g), vec![attacker]);
        act(&mut g, Action::Target(obj(attacker)));
        settle(&mut g);
        assert_eq!(zone(&g, attacker), Zone::Hand);
    }
}

#[test]
fn price_of_fame_is_cheap_at_a_legend() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let azami = put(&mut g, q, "Azami, Lady of Scrolls");
        let angel = put(&mut g, q, "Serra Angel");
        let spell = hand(&mut g, 0, "Price of Fame");
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[angel]), 4);
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[azami]), 2);
        leave(&mut g, 0, &[("Swamp", 1), ("Plains", 2)]);
        act(&mut g, Action::Cast(spell));
        assert_eq!(object_targets(&g), vec![azami]);
        act(&mut g, Action::Target(obj(azami)));
        settle(&mut g);
        assert_eq!(
            (zone(&g, azami), zone(&g, angel)),
            (Zone::Graveyard, Zone::Battlefield)
        );
    }
}

#[test]
fn savage_stomp_is_cheap_with_your_dinosaur() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let dino = put(&mut g, 0, "Thrashing Brontodon"); // 3/4
        let elves = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, q, "Serra Angel"); // 4/4
        let their_dino = put(&mut g, q, "Thrashing Brontodon");
        let spell = hand(&mut g, 0, "Savage Stomp");
        assert_eq!(
            paid(&g, 0, Action::Cast(spell), &[elves, their_dino]),
            3,
            "not yours"
        );
        assert_eq!(paid(&g, 0, Action::Cast(spell), &[dino, theirs]), 1);
        leave(&mut g, 0, &[("Forest", 1), ("Plains", 1)]);
        act(&mut g, Action::Cast(spell));
        assert_eq!(object_targets(&g), vec![dino]);
        act(&mut g, Action::Target(obj(dino)));
        act(&mut g, Action::Target(obj(theirs)));
        settle(&mut g);
        assert_eq!((g.power(dino), g.toughness(dino), g.obj(dino).damage), (4, 5, 4));
        assert_eq!(zone(&g, theirs), Zone::Graveyard, "4 damage kills it");
    }
}

#[test]
fn mutated_cultist_turns_counters_into_a_discount() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let mine = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, q, "Serra Angel");
        g.objects[theirs.0 as usize].counters = 3;
        g.players[q].poison = 2;
        g.players[0].poison = 1;
        let cultist = hand(&mut g, 0, "Mutated Cultist");
        let next = hand(&mut g, 0, "Damnation"); // {2}{B}{B}
        let after = hand(&mut g, 0, "Divination"); // {2}{U}
        act(&mut g, Action::Cast(cultist));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        // Any permanent, any opponent, or nothing; not yourself.
        assert!(can(&g, Action::No));
        for p in 0..n {
            assert_eq!(can(&g, Action::Target(Target::Player(p))), p != 0, "seat {p}");
        }
        assert!(can(&g, Action::Target(obj(mine))) && can(&g, Action::Target(obj(theirs))));
        let end = |g: &Game, a: Action| {
            let mut h = g.clone();
            act(&mut h, a);
            settle(&mut h);
            untap(&mut h, 0);
            assert_eq!(zone(&h, cultist), Zone::Battlefield);
            h
        };
        let mut h = end(&g, Action::No);
        assert_eq!(paid(&h, 0, Action::Cast(next), &[]), 4);
        assert_eq!(h.obj(theirs).counters, 3);
        h = end(&g, Action::Target(Target::Player(q)));
        assert_eq!((h.players[q].poison, h.players[0].poison), (0, 1));
        assert_eq!(paid(&h, 0, Action::Cast(after), &[]), 1);
        h = end(&g, Action::Target(obj(theirs)));
        assert_eq!(h.obj(theirs).counters, 0);
        assert!(h.keywords(cultist).has(Keywords::DEATHTOUCH));
        // Three less, but only from generic mana, and only the next spell.
        costs(&h, 0, next, &[("Swamp", 2)]);
        cast_with(&mut h, next, first);
        untap(&mut h, 0);
        assert_eq!(paid(&h, 0, Action::Cast(after), &[]), 3);
        // Unused, it ends with the turn.
        h = end(&g, Action::Target(obj(theirs)));
        turn_of(&mut h, 0);
        assert_eq!(paid(&h, 0, Action::Cast(after), &[]), 3);
    }
}

#[test]
fn nyxborn_behemoth_counts_the_mana_value_of_noncreature_enchantments() {
    supported("Nyxborn Behemoth");
    for n in [2, 4] {
        let mut g = multi(n);
        for _ in 0..5 {
            put(&mut g, 0, "Plains"); // ten, for the full cost
        }
        let behemoth = hand(&mut g, 0, "Nyxborn Behemoth"); // {10}{G}{G}
        costs(&g, 0, behemoth, &[("Forest", 2), ("Plains", 10)]);
        // Not an opponent's, an enchantment creature, another permanent or a card elsewhere.
        put(&mut g, far(n), "Rhystic Study");
        put(&mut g, 0, "Courser of Kruphix");
        put(&mut g, 0, "Mind Stone");
        graveyard(&mut g, 0, "Glorious Anthem");
        for x in named(&g, 0, "Mind Stone") {
            g.objects[x.0 as usize].tapped = true;
        }
        costs(&g, 0, behemoth, &[("Forest", 2), ("Plains", 10)]);
        put(&mut g, 0, "Rhystic Study"); // 3
        costs(&g, 0, behemoth, &[("Forest", 2), ("Plains", 7)]);
        put(&mut g, 0, "Glorious Anthem"); // and 3
        costs(&g, 0, behemoth, &[("Forest", 2), ("Plains", 4)]);
        // 11 in all: only the generic mana goes.
        put(&mut g, 0, "Doubling Season");
        costs(&g, 0, behemoth, &[("Forest", 2)]);
        cast_with(&mut g, behemoth, first);
        assert_eq!(zone(&g, behemoth), Zone::Battlefield);
        assert!(g.keywords(behemoth).has(Keywords::TRAMPLE));
        assert_eq!(
            (g.power(behemoth), g.toughness(behemoth)),
            (11, 11),
            "with the Anthem"
        );
    }
}

#[test]
fn nyxborn_behemoth_sacrifices_another_enchantment_to_be_indestructible() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let behemoth = put(&mut g, 0, "Nyxborn Behemoth");
        let theirs = put(&mut g, q, "Rhystic Study");
        let stone = put(&mut g, 0, "Mind Stone");
        g.objects[stone.0 as usize].tapped = true;
        let with = |x| Action::ActivateWith(behemoth, 0, x);
        assert!(!can(&g, with(behemoth)), "another enchantment");
        let study = put(&mut g, 0, "Rhystic Study");
        let courser = put(&mut g, 0, "Courser of Kruphix");
        for (x, offered) in [
            (study, true),
            (courser, true),
            (behemoth, false),
            (theirs, false),
            (stone, false),
        ] {
            assert_eq!(can(&g, with(x)), offered, "{}", g.def_of(x).name);
        }
        assert_eq!(paid(&g, 0, with(study), &[]), 2);
        let mut h = g.clone();
        leave(&mut h, 0, &[("Plains", 2)]);
        assert!(!can(&h, with(study)), "no green mana");
        act(&mut g, with(study));
        assert_eq!(zone(&g, study), Zone::Graveyard, "a cost");
        assert!(
            !g.keywords(behemoth).has(Keywords::INDESTRUCTIBLE),
            "not yet resolved"
        );
        settle(&mut g);
        assert!(g.keywords(behemoth).has(Keywords::INDESTRUCTIBLE));
        untap(&mut g, 0);
        let wrath = hand(&mut g, 0, "Damnation");
        cast_with(&mut g, wrath, first);
        assert_eq!(
            (zone(&g, behemoth), zone(&g, courser)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        turn_of(&mut g, 0);
        assert!(
            !g.keywords(behemoth).has(Keywords::INDESTRUCTIBLE),
            "until end of turn"
        );
    }
}
