//! Cards push 4, core lane atktrig (attack triggers that know attacker and defender). Scripts in
//! src/scripts/w4_c_atktrig.rs. Helpers copied from tests/w3_c_f.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{LpPbWhy, MAX_SEATS};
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
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on these definitions: the pool's, then made-up ones.
fn game_of(defs: std::sync::Arc<Vec<bolt_core::CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

#[test]
fn every_lane_atktrig_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ATKTRIG_SCRIPTED {
        supported(name);
    }
    // Parked:
    // Kytheon, Hero of Akros: [needs:lane-restrict] Gideon's +2 is `W4cRestrictRule::MustAttack`
    // with the goal `Source`; his 0 also needs "prevent all damage that would be dealt to him".
    // The end of combat trigger could read `W4cAtktrigState::attacks`.
}

// ---- Helpers of this lane ----

/// `aura` (or an Equipment), controlled by `p`, attached to `c`.
fn attach(g: &mut Game, p: usize, name: &str, c: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(c).zcc;
    g.objects[x.0 as usize].attached_to = Some((c, zcc));
    x
}

/// A Curse of `p`'s on the player `q`.
fn cursed(g: &mut Game, p: usize, name: &str, q: usize) -> ObjId {
    let x = put(g, p, name);
    g.objects[x.0 as usize].enchanted_player = Some(q);
    x
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let w = put(g, p, "Jace, the Mind Sculptor");
    g.objects[w.0 as usize].loyalty = 5;
    w
}

/// What a creature attacks.
#[derive(Clone, Copy)]
enum At {
    P(usize),
    W(ObjId),
}

/// Declares these attacks, without resolving anything.
fn declare(g: &mut Game, who: &[(ObjId, At)]) {
    to_attacks(g);
    for &(c, at) in who {
        let a = match at {
            At::P(q) if g.n_players() > 2 => Action::AttackPlayer(c, q),
            At::P(_) => Action::Attack(c),
            At::W(w) => Action::AttackPlaneswalker(c, w),
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Resolves the attack triggers, declares `pairs` of (blocker, attacker) and resolves the triggers
/// of that.
fn block(g: &mut Game, pairs: &[(ObjId, ObjId)]) {
    block_with(g, pairs, first);
}

/// `block`, answering the triggers of the blocks with `f`.
fn block_with(g: &mut Game, pairs: &[(ObjId, ObjId)], f: impl FnMut(&Game) -> Action) {
    settle(g);
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        match g.pending {
            Pending::DeclareBlockers(_) => {
                for &(blocker, attacker) in pairs {
                    let b = Action::Block { blocker, attacker };
                    if g.legal_actions().contains(&b) {
                        act(g, b);
                    }
                }
                act(g, Action::FinishBlocks);
            }
            Pending::Priority(_) if g.step == Step::DeclareBlockers => break,
            Pending::Priority(_) => {
                act(g, Action::PassPriority);
            }
            _ => {
                let a = first(g);
                act(g, a);
            }
        }
    }
    run(g, f);
}

/// Resolves everything with `f`, returning who was asked each decision of this lane, in order.
fn asked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) -> Vec<usize> {
    let mut who = Vec::new();
    run(g, |g| {
        if let (Pending::Decide(p), Some(Decision::LpPbAsk { player, why, .. })) = (&g.pending, &g.decision) {
            if matches!(why, LpPbWhy::W4cAtktrig(_)) {
                assert_eq!(p, player);
                who.push(*player);
            }
        }
        f(g)
    });
    who
}

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|q| g.t8.rad[q].0).collect()
}

/// `g.items`' triggers of `src`.
fn waiting(g: &Game, src: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == src).count()
}

// ---- Nothing changes without these cards ----

#[test]
fn without_these_cards_the_lane_does_nothing() {
    let defs = &set("CMD").unwrap().defs;
    let mine = bolt_cards::scripts::W4_C_ATKTRIG_SCRIPTED;
    for d in defs.iter() {
        // Scriv's token has a trigger of this lane.
        if mine.contains(&d.name.as_str()) || (d.token && d.name == "Contract") {
            continue;
        }
        assert_eq!(
            d.lp_pb.w4c_atktrig,
            bolt_core::W4cAtktrigExt::default(),
            "{}",
            d.name
        );
        assert!(
            !d.triggers
                .iter()
                .any(|t| matches!(t.when, bolt_core::When::W4cAtktrig(_))),
            "{}",
            d.name
        );
    }
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        attach(&mut g, 0, "Captain America's Shield", a);
        let b = put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 1, "Armory Mice");
        assert!(!g.w4cat.on);
        declare(&mut g, &[(a, At::P(1)), (b, At::P(far(n)))]);
        block(&mut g, &[]);
        assert!(!g.w4cat.on && g.w4cat.attacks.is_empty(), "{n} seats");
    }
}

// ---- Defending player ----

#[test]
fn acquired_mutation_gives_rad_to_each_creatures_own_defending_player() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 1, "Acquired Mutation", a);
    attach(&mut g, 2, "Acquired Mutation", b);
    assert_eq!((g.power(a), g.toughness(a)), (4, 4));
    assert!(g.is_goaded(a));
    to_attacks(&mut g);
    // Goaded by the Aura's controller: not that player.
    assert!(!g.legal_actions().contains(&Action::AttackPlayer(a, 1)));
    act(&mut g, Action::AttackPlayer(a, 3));
    act(&mut g, Action::AttackPlayer(b, 1));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(rad(&g), vec![0, 2, 0, 2]);
}

#[test]
fn acquired_mutation_gives_rad_to_its_own_controller_with_two_players() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 1, "Acquired Mutation", a);
    declare(&mut g, &[(a, At::P(1))]);
    settle(&mut g);
    assert_eq!(rad(&g), vec![0, 2], "the player attacked controls the Aura");
}

#[test]
fn acquired_mutations_rad_counters_mill_as_the_players_main_phase_begins() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        attach(&mut g, 1, "Acquired Mutation", a);
        declare(&mut g, &[(a, At::P(q))]);
        settle(&mut g);
        assert_eq!(rad(&g)[q], 2);
        advance(&mut g, |g| g.step == Step::Main2);
        // From the top: the card drawn that turn, then the two milled.
        let stone = g.add_card(q, cid("Mind Stone"), Zone::Library);
        let land = g.add_card(q, cid("Plains"), Zone::Library);
        let drawn = g.add_card(q, cid("Plains"), Zone::Library);
        let mut want = life(&g);
        turn_of(&mut g, q);
        assert_eq!(g.obj(drawn).zone, Zone::Hand);
        assert_eq!(g.obj(stone).zone, Zone::Graveyard);
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
        want[q] -= 1; // one nonland card
        assert_eq!(life(&g), want);
        assert_eq!(rad(&g)[q], 1);
    }
}

#[test]
fn lothlorien_blade_targets_only_the_defending_players_creatures() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Armory Mice");
    let blade = attach(&mut g, 0, "Lothlórien Blade", a);
    let far_one = put(&mut g, 2, "Grizzly Bears");
    let far_two = put(&mut g, 2, "Aegis Turtle");
    // Seat 2 stole this one from seat 1: it's what seat 2 controls that counts.
    let stolen = put(&mut g, 1, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 2;
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(a, At::P(2)), (other, At::P(3))]);
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    let mut want = vec![far_one, far_two, stolen];
    want.sort_by_key(|x| x.0);
    assert_eq!(offered, want);
    run(&mut g, pick(vec![obj(far_two)]));
    assert_eq!(g.obj(far_two).damage, 3);
    assert_eq!(waiting(&g, blade), 0);
}

#[test]
fn lothlorien_blade_knows_the_defending_player_behind_a_planeswalker() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Armory Mice");
    attach(&mut g, 0, "Lothlórien Blade", a);
    let w = walker(&mut g, 2);
    let x = put(&mut g, 2, "Aegis Turtle");
    let y = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Aegis Turtle");
    declare(&mut g, &[(a, At::W(w))]);
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![x, y]);
    run(&mut g, pick(vec![obj(x)]));
    assert_eq!(g.obj(x).damage, 3);
}

#[test]
fn lothlorien_blade_on_a_creature_another_player_controls() {
    // Seat 0 took the creature seat 1's Blade is on, and attacks seat 1 with it.
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 1, "Armory Mice");
        g.objects[a.0 as usize].controller = 0;
        attach(&mut g, 1, "Lothlórien Blade", a);
        let x = put(&mut g, 1, "Aegis Turtle");
        let y = put(&mut g, 1, "Aegis Turtle");
        put(&mut g, 0, "Aegis Turtle");
        declare(&mut g, &[(a, At::P(1))]);
        assert_eq!(
            g.pending,
            Pending::ChooseTarget(1),
            "the Blade's controller chooses"
        );
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, vec![x, y], "{n} seats: their own creatures");
    }
}

#[test]
fn lothlorien_blade_uses_the_power_the_creature_last_had() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Armory Mice");
    attach(&mut g, 0, "Lothlórien Blade", a);
    attach(&mut g, 0, "Bonesplitter", a);
    let x = put(&mut g, 2, "Quakestrider Ceratops");
    let m = hand(&mut g, 0, "Murder");
    declare(&mut g, &[(a, At::P(2))]);
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(x)));
    }
    assert_eq!(g.power(a), 5);
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![obj(a)]));
    assert_ne!(g.obj(a).zone, Zone::Battlefield);
    assert_eq!(g.obj(x).damage, 5);
}

#[test]
fn lothlorien_blade_costs_less_on_an_elf() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    let blade = put(&mut g, 0, "Lothlórien Blade");
    let mice = put(&mut g, 0, "Armory Mice");
    assert!(!g.legal_actions().contains(&Action::Activate(blade, 0)), "no Elf");
    assert!(
        !g.legal_actions().contains(&Action::Activate(blade, 1)),
        "five mana"
    );
    let elf = put(&mut g, 0, "Elvish Warrior");
    act(&mut g, Action::Activate(blade, 0));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&mice));
        first(g)
    });
    assert_eq!(g.obj(blade).attached_to.map(|e| e.0), Some(elf));
}

#[test]
fn mage_slayer_hits_the_player_or_the_planeswalker_attacked() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Armory Mice");
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Mage Slayer", a);
    attach(&mut g, 0, "Mage Slayer", b);
    let w = walker(&mut g, 3);
    declare(&mut g, &[(a, At::P(2)), (b, At::W(w))]);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(g.obj(w).loyalty, 3);
}

#[test]
fn mage_slayer_does_nothing_once_the_planeswalker_is_gone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Armory Mice");
        attach(&mut g, 0, "Mage Slayer", a);
        let w = walker(&mut g, far(n));
        g.objects[w.0 as usize].loyalty = 3;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        declare(&mut g, &[(a, At::W(w))]);
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![obj(w)]));
        assert_ne!(g.obj(w).zone, Zone::Battlefield);
        assert_eq!(life(&g), vec![40; n], "{n} seats: not the player instead");
    }
}

// ---- "Has 'whenever this creature attacks'" ----

#[test]
fn animal_friend_counts_the_other_auras_and_equipment() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    // Seat 1 enchants seat 0's creature: the ability is the creature's, so seat 0 gets the token.
    attach(&mut g, 1, "Animal Friend", a);
    declare(&mut g, &[(a, At::P(2))]);
    settle(&mut g);
    assert!(tokens(&g, 1, "Squirrel").is_empty());
    let t = tokens(&g, 0, "Squirrel");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));

    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Animal Friend", a);
    attach(&mut g, 0, "Animal Friend", a);
    attach(&mut g, 0, "Bonesplitter", a);
    declare(&mut g, &[(a, At::P(2))]);
    settle(&mut g);
    // Each one's trigger counts the Bonesplitter and the other Animal Friend.
    let t = tokens(&g, 0, "Squirrel");
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|&x| g.obj(x).counters == 2));
}

#[test]
fn animal_friend_counts_what_was_attached_as_the_creature_left() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Animal Friend", a);
    attach(&mut g, 0, "Bonesplitter", a);
    let m = hand(&mut g, 0, "Murder");
    declare(&mut g, &[(a, At::P(1))]);
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![obj(a)]));
    assert_ne!(g.obj(a).zone, Zone::Battlefield);
    let t = tokens(&g, 0, "Squirrel");
    assert_eq!(t.len(), 1);
    assert_eq!(g.obj(t[0]).counters, 1);
}

#[test]
fn hunters_axe_gives_the_creatures_controllers_choice() {
    for trample in [true, false] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Grizzly Bears");
        // Seat 1's Axe on a creature seat 0 controls: seat 0's ability, seat 0's choice.
        attach(&mut g, 1, "Hunter's Axe", a);
        assert_eq!(g.power(a), 4);
        declare(&mut g, &[(a, At::P(2))]);
        let who = asked(&mut g, if trample { yes_or_first } else { no_or_first });
        assert_eq!(who, vec![0]);
        assert_eq!(g.keywords(a).has(Keywords::TRAMPLE), trample);
        assert_eq!(g.keywords(a).has(Keywords::DEATHTOUCH), !trample);
        turn_of(&mut g, 1);
        assert!(!g.keywords(a).has(Keywords::TRAMPLE) && !g.keywords(a).has(Keywords::DEATHTOUCH));
    }
}

#[test]
fn shield_spy_kit_needs_a_lone_attacker() {
    for alone in [true, false] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        attach(&mut g, 0, "S.H.I.E.L.D. Spy Kit", a);
        assert_eq!((g.power(a), g.toughness(a)), (3, 3));
        let top = g.add_card(0, cid("Mind Stone"), Zone::Library);
        let mut who = vec![(a, At::P(2))];
        if !alone {
            who.push((b, At::P(3)));
        }
        declare(&mut g, &who);
        assert!(g.obj(a).tapped);
        let mut scried = Vec::new();
        run(&mut g, |g| {
            if let (Pending::Decide(p), Some(Decision::Scry { cards, .. })) = (&g.pending, &g.decision) {
                scried.push((*p, cards.clone()));
                return Action::Yes; // to the bottom
            }
            first(g)
        });
        assert_eq!(g.obj(a).tapped, !alone);
        let library = &g.players[0].library;
        if alone {
            assert_eq!(scried, vec![(0, vec![top])], "scry 1");
            assert_eq!(library.first(), Some(&top));
        } else {
            assert!(scried.is_empty());
            assert_eq!(library.last(), Some(&top));
        }
    }
}

// ---- The attacking player ----

#[test]
fn curse_of_chaos_asks_the_attacking_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        // With two players the Curse's controller enchants the opponent of the attacker: themselves.
        let q = far(n);
        let curse = cursed(&mut g, 1, "Curse of Chaos", q);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Mind Stone");
        let (mine, theirs) = (hand_len(&g, 0), hand_len(&g, 1));
        declare(&mut g, &[(a, At::P(q)), (b, At::P(q))]);
        assert_eq!(waiting(&g, curse), 1, "once, however many attack");
        let who = asked(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(c)) {
                assert_eq!(l.len(), hand_len(g, 0) + 1, "their whole hand, or no");
                Action::Pick(c)
            } else {
                l[0]
            }
        });
        assert_eq!(who, vec![0], "{n} seats");
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), mine, "discarded one, drew one");
        assert_eq!(hand_len(&g, 1), theirs);
    }
}

#[test]
fn curse_of_chaos_may_be_declined_and_needs_a_card() {
    let mut g = multi(4);
    cursed(&mut g, 1, "Curse of Chaos", 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Mind Stone");
    let before = g.players[0].hand.clone();
    declare(&mut g, &[(a, At::P(2))]);
    assert_eq!(asked(&mut g, no_or_first), vec![0]);
    assert_eq!(g.players[0].hand, before);

    let mut g = multi(4);
    cursed(&mut g, 1, "Curse of Chaos", 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let cards = std::mem::take(&mut g.players[0].hand);
    for c in cards {
        g.objects[c.0 as usize].zone = Zone::Exile;
        g.exile.push(c);
    }
    declare(&mut g, &[(a, At::P(2))]);
    assert!(asked(&mut g, first).is_empty(), "nothing to discard");
    assert_eq!(hand_len(&g, 0), 0, "and no card drawn");
}

#[test]
fn a_curse_waits_for_an_attack_on_the_enchanted_player_itself() {
    let mut g = multi(4);
    let curse = cursed(&mut g, 1, "Curse of Shallow Graves", 2);
    let w = walker(&mut g, 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    // Another player, and the enchanted player's planeswalker.
    declare(&mut g, &[(a, At::P(3)), (b, At::W(w))]);
    assert_eq!(waiting(&g, curse), 0);
    settle(&mut g);
    assert!(tokens(&g, 0, "Zombie").is_empty());
}

#[test]
fn curse_of_shallow_graves_offers_the_attacker_a_tapped_zombie() {
    for (controller, take) in [(1, true), (1, false), (0, true)] {
        let mut g = multi(4);
        // Seat 0 attacks a player cursed by seat 1, or by themselves.
        cursed(&mut g, controller, "Curse of Shallow Graves", 2);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[(a, At::P(2)), (b, At::P(3))]);
        let who = asked(&mut g, if take { yes_or_first } else { no_or_first });
        assert_eq!(who, vec![0]);
        let t = tokens(&g, 0, "Zombie");
        assert_eq!(t.len(), usize::from(take));
        assert!(t
            .iter()
            .all(|&x| g.obj(x).tapped && g.power(x) == 2 && g.toughness(x) == 2));
        assert!((1..4).all(|q| tokens(&g, q, "Zombie").is_empty()));
    }
}

#[test]
fn curse_of_bounty_untaps_for_its_controller_and_the_attacking_opponent() {
    let mut g = multi(4);
    cursed(&mut g, 1, "Curse of Bounty", 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let stones: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
    let land = put(&mut g, 1, "Plains");
    for &x in stones.iter().chain([&land]) {
        g.objects[x.0 as usize].tapped = true;
    }
    declare(&mut g, &[(a, At::P(2))]);
    assert!(g.obj(a).tapped);
    settle(&mut g);
    assert!(!g.obj(a).tapped, "the attacker is a nonland permanent too");
    let tapped: Vec<bool> = stones.iter().map(|&x| g.obj(x).tapped).collect();
    assert_eq!(tapped, vec![false, false, true, true]);
    assert!(g.obj(land).tapped);
}

// ---- Your attackers ----

#[test]
fn inniaz_passes_a_permanent_chosen_by_you_to_each_player_on_the_left() {
    let mut g = multi(4);
    let inniaz = put(&mut g, 0, "Inniaz, the Gale Force");
    let hawks: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Healer's Hawk")).collect();
    let mut own: Vec<ObjId> = vec![hawks[1]];
    for p in 1..4 {
        own.push(put(&mut g, p, "Mind Stone"));
        put(&mut g, p, "Bonesplitter");
    }
    // Three different players attacked: still one attack with three fliers.
    declare(
        &mut g,
        &[(inniaz, At::P(1)), (hawks[0], At::P(2)), (hawks[1], At::P(3))],
    );
    assert_eq!(waiting(&g, inniaz), 1);
    let wanted = own.clone();
    let who = asked(&mut g, |g| {
        let l = g.legal_actions();
        // Nothing has moved while choices are still being made.
        assert!(wanted.iter().enumerate().all(|(p, &x)| g.obj(x).controller == p));
        assert!(l
            .iter()
            .all(|a| matches!(a, Action::Pick(x) if !g.def_of(*x).types.land)));
        wanted
            .iter()
            .map(|&x| Action::Pick(x))
            .find(|a| l.contains(a))
            .expect("one of the four")
    });
    assert_eq!(who, vec![0; 4], "you choose for every player");
    // Seat p's permanent goes to the player on their left, whose right-hand neighbour p is.
    for (p, &x) in own.iter().enumerate() {
        assert_eq!(g.obj(x).controller, (p + 1) % 4, "seat {p}'s");
    }
    let attackers = &g.combat.as_ref().expect("in combat").attackers;
    assert_eq!(attackers, &vec![inniaz, hawks[0]], "CR 506.4");
}

#[test]
fn inniaz_swaps_with_two_players_and_skips_who_has_nothing() {
    let mut g = game2();
    let inniaz = put(&mut g, 0, "Inniaz, the Gale Force");
    let hawks: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Healer's Hawk")).collect();
    let stone = put(&mut g, 1, "Mind Stone");
    declare(&mut g, &[inniaz, hawks[0], hawks[1]].map(|c| (c, At::P(1))));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(hawks[0])) {
            Action::Pick(hawks[0])
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(stone).controller, 0, "the only choice");
    assert_eq!(g.obj(hawks[0]).controller, 1);

    let mut g = game2();
    let inniaz = put(&mut g, 0, "Inniaz, the Gale Force");
    let hawks: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Healer's Hawk")).collect();
    declare(&mut g, &[inniaz, hawks[0], hawks[1]].map(|c| (c, At::P(1))));
    settle(&mut g);
    let given = [inniaz, hawks[0], hawks[1]]
        .iter()
        .filter(|&&x| g.obj(x).controller == 1)
        .count();
    assert_eq!(given, 1, "they had nothing, you still give one");
}

#[test]
fn inniaz_needs_three_fliers_and_pumps_only_attacking_fliers() {
    let mut g = multi(4);
    let inniaz = put(&mut g, 0, "Inniaz, the Gale Force");
    let hawk = put(&mut g, 0, "Healer's Hawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Healer's Hawk");
    declare(&mut g, &[(inniaz, At::P(1)), (hawk, At::P(2)), (bears, At::P(2))]);
    assert_eq!(waiting(&g, inniaz), 0, "two fliers and a bear");
    act(&mut g, Action::Activate(inniaz, 0));
    settle(&mut g);
    assert_eq!((g.power(inniaz), g.toughness(inniaz)), (5, 5));
    assert_eq!((g.power(hawk), g.toughness(hawk)), (2, 2));
    assert_eq!(g.power(bears), 2);
    assert_eq!(g.power(home), 1);
}

#[test]
fn janice_rand_sees_a_commander_you_control_attack() {
    let mut g = multi(4);
    put(&mut g, 0, "Janice Rand, Essential Aide");
    let mine = put(&mut g, 0, "Grizzly Bears");
    // Seat 3's commander, which seat 0 has taken, and a creature that isn't a commander.
    let taken = put(&mut g, 3, "Grizzly Bears");
    g.objects[taken.0 as usize].controller = 0;
    let other = put(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(mine);
    g.commanders[3] = Some(taken);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    let before = lands(&g);
    declare(&mut g, &[(mine, At::P(1)), (taken, At::P(2)), (other, At::P(2))]);
    settle(&mut g);
    assert_eq!(g.obj(mine).counters, 1);
    assert_eq!(g.obj(taken).counters, 1, "you control it");
    assert_eq!(g.obj(other).counters, 0);
    assert_eq!(lands(&g), before + 2, "a land for each");
}

#[test]
fn janice_rand_sees_a_commander_you_control_enter() {
    let mut g = multi(4);
    put(&mut g, 0, "Janice Rand, Essential Aide");
    // Not for another player's commander.
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    g.commanders[1] = Some(theirs);
    let c = hand(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(c);
    // The top card isn't a land: it goes to the bottom, the Plains under it onto the battlefield.
    let top = g.add_card(0, cid("Mind Stone"), Zone::Library);
    let plains = g.players[0].library[g.players[0].library.len() - 2];
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 1);
    assert_eq!(g.obj(plains).zone, Zone::Battlefield);
    assert!(g.obj(plains).tapped);
    assert_eq!(g.players[0].library[0], top);
    let n = g.players[0].library.len();
    turn_of(&mut g, 1);
    cast_with(&mut g, theirs, first);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).counters, 0);
    assert_eq!(g.players[0].library.len(), n);
}

#[test]
fn janice_rand_as_your_commander_sees_herself_enter() {
    let mut g = multi(4);
    let j = hand(&mut g, 0, "Janice Rand, Essential Aide");
    g.commanders[0] = Some(j);
    cast_with(&mut g, j, first);
    assert_eq!(g.obj(j).counters, 1);
}

// ---- "Attacks and isn't blocked" ----

#[test]
fn stinkdrinker_bandit_pumps_your_unblocked_rogues() {
    let mut g = multi(4);
    let bandit = put(&mut g, 0, "Stinkdrinker Bandit");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let daredevil = put(&mut g, 0, "Stinkdrinker Daredevil");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = walker(&mut g, 3);
    let wall = put(&mut g, 2, "Aegis Turtle");
    declare(
        &mut g,
        &[
            (bandit, At::P(1)),
            (looter, At::W(w)),
            (daredevil, At::P(2)),
            (bears, At::P(1)),
        ],
    );
    block(&mut g, &[(wall, daredevil)]);
    assert_eq!((g.power(bandit), g.toughness(bandit)), (4, 2), "itself too");
    assert_eq!(
        (g.power(looter), g.toughness(looter)),
        (3, 2),
        "at a planeswalker"
    );
    assert_eq!((g.power(daredevil), g.toughness(daredevil)), (1, 3), "blocked");
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 2), "no Rogue");
}

#[test]
fn stinkdrinker_bandit_ignores_other_players_rogues() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Stinkdrinker Bandit");
        let looter = put(&mut g, 0, "Merfolk Looter");
        declare(&mut g, &[(looter, At::P(far(n)))]);
        block(&mut g, &[]);
        assert_eq!(g.power(looter), 1, "{n} seats");
    }
}

#[test]
fn stinkdrinker_bandit_has_prowl() {
    let mut g = multi(4);
    let looter = put(&mut g, 0, "Merfolk Looter");
    let c = hand(&mut g, 0, "Stinkdrinker Bandit");
    assert!(!g.legal_actions().contains(&Action::CastAlternative(c)));
    declare(&mut g, &[(looter, At::P(2))]);
    advance(&mut g, |g| g.step == Step::Main2);
    let mana = g.mana_sources(0).len();
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.mana_sources(0).len(), mana - 2);
}

#[test]
fn cybermat_counts_attacking_artifact_creatures_even_at_a_planeswalker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let mat = put(&mut g, 0, "Cybermat");
        let memnite = put(&mut g, 0, "Memnite");
        let bears = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Memnite"); // stays home
        let w = walker(&mut g, q);
        declare(&mut g, &[(mat, At::W(w)), (memnite, At::P(q)), (bears, At::P(q))]);
        block(&mut g, &[]);
        assert_eq!((g.power(mat), g.toughness(mat)), (4, 1), "{n} seats");
        assert_eq!(g.power(memnite), 1);
    }
}

#[test]
fn cybermat_has_skulk_and_gets_nothing_when_blocked() {
    let mut g = multi(4);
    let mat = put(&mut g, 0, "Cybermat");
    let big = put(&mut g, 2, "Armory Mice"); // power 3
    let equal = put(&mut g, 2, "Grizzly Bears");
    declare(&mut g, &[(mat, At::P(2))]);
    settle(&mut g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let l = g.legal_actions();
    let with = |blocker| Action::Block {
        blocker,
        attacker: mat,
    };
    assert!(!l.contains(&with(big)));
    assert!(l.contains(&with(equal)));
    block(&mut g, &[(equal, mat)]);
    assert_eq!(g.power(mat), 2);
}

#[test]
fn guiltfeeder_counts_the_graveyard_of_the_player_it_attacks() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Guiltfeeder");
    let w = walker(&mut g, 3);
    for _ in 0..3 {
        graveyard(&mut g, 3, "Mind Stone");
    }
    graveyard(&mut g, 1, "Mind Stone");
    // At seat 3's planeswalker: seat 3 is the defending player.
    declare(&mut g, &[(a, At::W(w))]);
    block(&mut g, &[]);
    assert_eq!(life(&g), vec![40, 40, 40, 37]);
}

// ---- Creatures put onto the battlefield attacking ----

/// Raph & Mikey attack `at` (with `others`) and put `name`, the top card of the library, onto the
/// battlefield attacking. Resolves the attack triggers; returns that creature and who was asked
/// this lane's decisions.
fn enters_attacking(g: &mut Game, name: &str, at: At, others: &[(ObjId, At)]) -> (ObjId, Vec<usize>) {
    let rm = put(g, 0, "Raph & Mikey, Troublemakers");
    let c = g.add_card(0, cid(name), Zone::Library);
    enter_with(g, rm, c, at, others)
}

fn enter_with(g: &mut Game, rm: ObjId, c: ObjId, at: At, others: &[(ObjId, At)]) -> (ObjId, Vec<usize>) {
    let mut who = vec![(rm, at)];
    who.extend_from_slice(others);
    declare(g, &who);
    assert_eq!(
        g.obj(c).zone,
        Zone::Library,
        "not there as attackers are declared"
    );
    let who = asked(g, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.combat.as_ref().expect("in combat").attackers.contains(&c));
    if g.w4cat.on {
        assert!(
            g.w4cat.attacks.iter().all(|a| a.creature != c),
            "never declared as an attacker"
        );
    }
    (c, who)
}

/// CR 509.3g, on "attacks and isn't blocked": "It will trigger even if the creature was never
/// declared as an attacker (for example, if it entered the battlefield attacking)."
#[test]
fn a_creature_that_entered_attacking_attacks_and_isnt_blocked() {
    for n in [2, 4] {
        // Another creature's trigger.
        let mut g = multi(n);
        put(&mut g, 0, "Stinkdrinker Bandit");
        let (looter, _) = enters_attacking(&mut g, "Merfolk Looter", At::P(far(n)), &[]);
        assert_eq!(
            (g.power(looter), g.toughness(looter)),
            (1, 1),
            "not before blocks"
        );
        block(&mut g, &[]);
        assert_eq!((g.power(looter), g.toughness(looter)), (3, 2), "once, {n} seats");

        // Not if it's blocked.
        let mut g = multi(n);
        put(&mut g, 0, "Stinkdrinker Bandit");
        let walls: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Aegis Turtle")).collect();
        let (looter, _) = enters_attacking(&mut g, "Merfolk Looter", At::P(far(n)), &[]);
        let wall = walls[g.defending_player(looter) - 1];
        block(&mut g, &[(wall, looter)]);
        assert!(g.combat.as_ref().expect("in combat").is_blocked(looter));
        assert_eq!((g.power(looter), g.toughness(looter)), (1, 1), "{n} seats");

        // Its own trigger, about the player it's attacking.
        let mut g = multi(n);
        for q in 0..n {
            for _ in 0..=q {
                graveyard(&mut g, q, "Mind Stone");
            }
        }
        let (feeder, _) = enters_attacking(&mut g, "Guiltfeeder", At::P(far(n)), &[]);
        let q = g.defending_player(feeder);
        let mut want = life(&g);
        want[q] -= q as i32 + 1;
        block(&mut g, &[]);
        assert_eq!(life(&g), want, "{n} seats");
    }
}

/// CR 508.3a, on "whenever [a creature] attacks": "Such abilities won't trigger if a creature is
/// put onto the battlefield attacking".
#[test]
fn a_creature_that_entered_attacking_didnt_attack() {
    for n in [2, 4] {
        // A commander: Janice Rand sees it enter, but not attack.
        let mut g = multi(n);
        put(&mut g, 0, "Janice Rand, Essential Aide");
        let rm = put(&mut g, 0, "Raph & Mikey, Troublemakers");
        let c = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        g.commanders[0] = Some(c);
        let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
        let before = lands(&g);
        enter_with(&mut g, rm, c, At::P(far(n)), &[]);
        assert_eq!(g.obj(c).counters, 1, "once, {n} seats");
        assert_eq!(lands(&g), before + 1);

        // The third flier.
        let mut g = multi(n);
        let inniaz = put(&mut g, 0, "Inniaz, the Gale Force");
        let hawk = put(&mut g, 0, "Healer's Hawk");
        for q in 1..n {
            put(&mut g, q, "Mind Stone");
            put(&mut g, q, "Bonesplitter");
        }
        let at = At::P(far(n));
        let (_, who) = enters_attacking(&mut g, "Healer's Hawk", at, &[(inniaz, at), (hawk, at)]);
        let attackers = &g.combat.as_ref().expect("in combat").attackers;
        let fliers = attackers
            .iter()
            .filter(|&&a| g.keywords(a).has(Keywords::FLYING))
            .count();
        assert_eq!(fliers, 3);
        assert!(who.is_empty(), "nothing to choose, {n} seats");
        for q in 1..n {
            assert_eq!(named(&g, q, "Mind Stone").len(), 1);
            assert_eq!(named(&g, q, "Bonesplitter").len(), 1);
        }

        // Every opponent is cursed. Only a planeswalker was attacked by a declared creature; the
        // one that entered is attacking a player.
        let mut g = multi(n);
        for q in 1..n {
            cursed(&mut g, 1, "Curse of Shallow Graves", q);
        }
        let w = walker(&mut g, far(n));
        let (_, who) = enters_attacking(&mut g, "Grizzly Bears", At::W(w), &[]);
        assert!(who.is_empty(), "no token offered, {n} seats");
        assert!((0..n).all(|q| tokens(&g, q, "Zombie").is_empty()));
    }
}

/// Inniaz: "each player gains control of a nonland permanent of your choice controlled by the
/// player to their right." Turns go to the left, so the player to the right is
/// the one before them in turn order.
#[test]
fn inniaz_takes_from_the_player_before_in_turn_order() {
    use bolt_core::game::w4c_atktrig::W4cAtktrigPick;
    for me in [0, 2] {
        let mut g = multi(4);
        let inniaz = put(&mut g, me, "Inniaz, the Gale Force");
        let hawks: Vec<ObjId> = (0..2).map(|_| put(&mut g, me, "Healer's Hawk")).collect();
        let stones: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
        let axes: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Bonesplitter")).collect();
        if me != 0 {
            turn_of(&mut g, me);
        }
        let at = At::P((me + 1) % 4);
        declare(&mut g, &[inniaz, hawks[0], hawks[1]].map(|c| (c, at)));
        let mut pairs = Vec::new();
        let who = asked(&mut g, |g| {
            let Some(Decision::LpPbAsk {
                why: LpPbWhy::W4cAtktrig(W4cAtktrigPick::TakenFromTheRight { to, from }),
                ..
            }) = &g.decision
            else {
                return first(g);
            };
            pairs.push((*to, *from));
            // Only what the player to their right controls is on offer.
            assert!(g
                .legal_actions()
                .iter()
                .all(|a| matches!(a, Action::Pick(x) if g.obj(*x).controller == *from)));
            Action::Pick(stones[*from])
        });
        assert_eq!(who, vec![me; 4], "you choose for every player");
        pairs.sort_unstable();
        assert_eq!(
            pairs,
            vec![(0, 3), (1, 0), (2, 1), (3, 2)],
            "(taker, on their right)"
        );
        // Seat 0 has seat 3's, seat 1 seat 0's, seat 2 seat 1's and seat 3 seat 2's.
        for (to, from) in [(0, 3), (1, 0), (2, 1), (3, 2)] {
            assert_eq!(
                g.obj(stones[from]).controller,
                to,
                "seat {from}'s goes to seat {to}"
            );
        }
        for (p, &x) in axes.iter().enumerate() {
            assert_eq!(g.obj(x).controller, p, "not chosen");
        }
    }
}

// ---- Attacks alone, or with others ----

/// `name` at home with a Grizzly Bears that attacks alone, resolved with `f`: (game, it, bears).
fn alone(name: &str, n: usize, f: impl FnMut(&Game) -> Action) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let x = put(&mut g, 0, name);
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, At::P(far(n)))]);
    run(&mut g, f);
    (g, x, bears)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

#[test]
fn attacks_alone_means_the_only_creature_declared() {
    // CR 506.5, and "you control".
    for name in [
        "Altar of the Goyf",
        "Thoughtweft Imbuer",
        "Team Avatar",
        "Agent 13, Sharon Carter",
        "Black Widow, Double Agent",
        "Spider-Man Noir",
    ] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, name);
        let theirs = put(&mut g, 1, name);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[(a, At::P(1)), (b, At::P(2))]);
        assert_eq!((waiting(&g, mine), waiting(&g, theirs)), (0, 0), "{name}");

        let mut g = multi(4);
        let mine = put(&mut g, 0, name);
        let theirs = put(&mut g, 1, name);
        let a = put(&mut g, 0, "Grizzly Bears");
        let w = walker(&mut g, 2);
        declare(&mut g, &[(a, At::W(w))]);
        assert_eq!((waiting(&g, mine), waiting(&g, theirs)), (1, 0), "{name}");
    }
}

#[test]
fn altar_of_the_goyf_counts_card_types_in_all_graveyards() {
    let mut g = multi(4);
    put(&mut g, 0, "Altar of the Goyf");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let goyf = put(&mut g, 0, "Tarmogoyf");
    let theirs = put(&mut g, 1, "Tarmogoyf");
    assert!(g.keywords(goyf).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    graveyard(&mut g, 0, "Mind Stone");
    graveyard(&mut g, 2, "Mind Stone");
    graveyard(&mut g, 2, "Memnite"); // artifact and creature
    graveyard(&mut g, 3, "Plains");
    declare(&mut g, &[(bears, At::P(2))]);
    settle(&mut g);
    assert_eq!(pt(&g, bears), (5, 5), "artifact, creature, land");
}

#[test]
fn altar_of_the_goyf_is_a_lhurgoyf_itself_once_its_a_creature() {
    let mut g = multi(4);
    let altar = put(&mut g, 0, "Altar of the Goyf");
    let theirs = put(&mut g, 1, "Altar of the Goyf");
    assert!(!g.keywords(altar).has(Keywords::TRAMPLE));
    let shine = hand(&mut g, 0, "Rise and Shine");
    cast_with(&mut g, shine, pick(vec![obj(altar)]));
    assert_eq!(pt(&g, altar), (4, 4));
    assert!(g.keywords(altar).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE), "not a creature");
}

#[test]
fn thoughtweft_imbuer_counts_your_kithkin() {
    let mut g = multi(4);
    put(&mut g, 0, "Thoughtweft Imbuer"); // a Kithkin itself
    put(&mut g, 0, "Timid Shieldbearer");
    put(&mut g, 1, "Timid Shieldbearer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, At::P(2))]);
    settle(&mut g);
    assert_eq!(pt(&g, bears), (4, 4));
}

#[test]
fn team_avatar_counts_your_creatures_for_both_abilities() {
    let mut g = multi(4);
    put(&mut g, 0, "Team Avatar");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Llanowar Elves");
    declare(&mut g, &[(bears, At::P(2))]);
    settle(&mut g);
    assert_eq!(pt(&g, bears), (4, 4));

    let mut g = multi(4);
    let c = hand(&mut g, 0, "Team Avatar");
    for _ in 0..2 {
        put(&mut g, 0, "Llanowar Elves");
    }
    let turtle = put(&mut g, 2, "Aegis Turtle"); // 0/5
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(turtle)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(turtle).damage, 2);
}

#[test]
fn agent_13_investigates() {
    for n in [2, 4] {
        let (g, _, _) = alone("Agent 13, Sharon Carter", n, first);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1, "{n} seats");
    }
}

#[test]
fn black_widow_gives_first_strike_and_menace_until_end_of_turn() {
    let both = Keywords::FIRST_STRIKE.with(Keywords::MENACE);
    let (mut g, _, bears) = alone("Black Widow, Double Agent", 4, first);
    assert!(g.keywords(bears).has(both));
    turn_of(&mut g, 1);
    assert!(!g.keywords(bears).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(bears).has(Keywords::MENACE));
}

#[test]
fn luke_cage_only_when_he_attacks_alone_himself() {
    for (who, power) in [(0, 4), (1, 2)] {
        let mut g = multi(4);
        let luke = put(&mut g, 0, "Luke Cage, Power Man");
        let bears = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[([luke, bears][who], At::P(3))]);
        settle(&mut g);
        assert_eq!(pt(&g, luke), (power, 5));
        assert_eq!(g.keywords(luke).has(Keywords::INDESTRUCTIBLE), who == 0);
    }
}

#[test]
fn spider_man_noir_surveils_for_each_counter() {
    // (net +1/+1 counters, stun counters, a flying counter, whether it leaves first, X)
    for (net, stun, flying, leaves, x) in [
        (2, 0, false, false, 3),
        (1, 1, true, false, 4),
        // As it last was: no counter was put on it, every kind counts, -1/-1 counters too.
        (2, 1, true, true, 4),
        (-2, 0, false, true, 2),
    ] {
        let mut g = multi(4);
        put(&mut g, 0, "Spider-Man Noir");
        let c = put(&mut g, 0, "Aegis Turtle");
        let o = &mut g.objects[c.0 as usize];
        (o.counters, o.stun) = (net, stun);
        if flying {
            o.keyword_counters = Keywords::FLYING;
        }
        // The last one added is the top card.
        let cards: Vec<ObjId> = (0..6)
            .map(|_| g.add_card(0, cid("Mind Stone"), Zone::Library))
            .collect();
        let murder = hand(&mut g, 0, "Murder");
        declare(&mut g, &[(c, At::P(2))]);
        if leaves {
            act(&mut g, Action::Cast(murder));
        }
        // `Yes` puts each card looked at into the graveyard.
        run(&mut g, |g| match g.decision {
            Some(Decision::Surveil { .. }) => Action::Yes,
            _ => pick(vec![obj(c)])(g),
        });
        assert_eq!(g.obj(c).zone == Zone::Battlefield, !leaves);
        if !leaves {
            assert_eq!(g.obj(c).counters, net + 1);
        }
        let looked_at: Vec<bool> = cards.iter().map(|&k| g.obj(k).zone == Zone::Graveyard).collect();
        let top: Vec<bool> = (0..6).map(|i| i >= 6 - x).collect();
        assert_eq!(looked_at, top, "surveil {x}");
    }
}

#[test]
fn sokka_draws_when_attacking_with_another_creature() {
    for (with, drawn) in [(true, 1), (false, 0)] {
        let mut g = multi(4);
        let sokka = put(&mut g, 0, "Sokka, Lateral Strategist");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let mut who = vec![(sokka, At::P(1))];
        if with {
            who.extend([(a, At::P(2)), (b, At::P(3))]);
        }
        to_attacks(&mut g);
        let cards = hand_len(&g, 0);
        declare(&mut g, &who);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + drawn);
    }
    // Without Sokka.
    let mut g = multi(4);
    let sokka = put(&mut g, 0, "Sokka, Lateral Strategist");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(a, At::P(2)), (b, At::P(3))]);
    assert_eq!(waiting(&g, sokka), 0);
}

// ---- Which creatures attack, and whom ----

#[test]
fn mavren_fein_wants_a_nontoken_vampire() {
    let mut g = multi(4);
    let mavren = put(&mut g, 0, "Mavren Fein, Dusk Apostle");
    let a = put(&mut g, 0, "Vampire Interloper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(mavren, At::P(1)), (a, At::P(2)), (bears, At::P(3))]);
    assert_eq!(waiting(&g, mavren), 1, "once, however many attack");
    settle(&mut g);
    let t = tokens(&g, 0, "Vampire");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 1));
    assert!(g.keywords(t[0]).has(Keywords::LIFELINK));
    turn_of(&mut g, 0);
    declare(&mut g, &[(t[0], At::P(2)), (bears, At::P(3))]);
    assert_eq!(waiting(&g, mavren), 0, "a token and a Bear");
}

#[test]
fn attuma_draws_for_each_player_merfolk_attack() {
    let mut g = multi(4);
    let attuma = put(&mut g, 0, "Attuma, Atlantean Warlord");
    let fish: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Merfolk Looter")).collect();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = walker(&mut g, 3);
    assert_eq!(pt(&g, fish[0]), (2, 2));
    assert_eq!(pt(&g, attuma), (3, 4), "other Merfolk");
    to_attacks(&mut g);
    let cards = hand_len(&g, 0);
    declare(
        &mut g,
        &[
            (fish[0], At::P(1)),
            (fish[1], At::P(1)),
            (fish[2], At::P(2)),
            (fish[3], At::W(w)), // not a player
            (bears, At::P(3)),   // no Merfolk
        ],
    );
    assert_eq!(waiting(&g, attuma), 2, "seats 1 and 2");
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), cards + 2);
}

#[test]
fn killian_draws_for_creatures_enchanted_by_your_auras() {
    // Your Aura on seat 1's creature; seat 2's Aura on another.
    for (controller, drawn) in [(0, 1), (2, 0)] {
        let mut g = multi(4);
        put(&mut g, 0, "Killian, Decisive Mentor");
        let a = put(&mut g, 1, "Grizzly Bears");
        let b = put(&mut g, 1, "Grizzly Bears");
        attach(&mut g, controller, "Animal Friend", a);
        attach(&mut g, controller, "Animal Friend", b);
        attach(&mut g, 0, "Bonesplitter", b); // Equipment is no Aura
        turn_of(&mut g, 1);
        to_attacks(&mut g);
        let cards = hand_len(&g, 0);
        declare(&mut g, &[(a, At::P(3)), (b, At::P(2))]);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + drawn, "once, for anyone's creatures");
    }
}

#[test]
fn killian_taps_and_goads_as_an_enchantment_enters() {
    let mut g = multi(4);
    put(&mut g, 0, "Killian, Decisive Mentor");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Team Avatar");
    cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
    assert!(g.obj(theirs).tapped);
    assert!(g.is_goaded(theirs));
}

#[test]
fn j_jonah_jameson_pays_for_each_attacker_with_menace() {
    let mut g = multi(4);
    let menace = put(&mut g, 0, "Grizzly Bears");
    let suspect = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Infantry Shield", menace);
    let c = hand(&mut g, 0, "J. Jonah Jameson");
    cast_with(&mut g, c, pick(vec![Target::Object(suspect)]));
    assert!(g.keywords(suspect).has(Keywords::MENACE), "suspected");
    declare(
        &mut g,
        &[(menace, At::P(1)), (suspect, At::P(2)), (plain, At::P(2))],
    );
    assert_eq!(waiting(&g, c), 2);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn shadow_puppeteers_make_a_flier_a_red_dragon_too() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Shadow Puppeteers");
    let hawk = put(&mut g, 0, "Healer's Hawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[hawk.0 as usize].counters = 1;
    declare(&mut g, &[(hawk, At::P(1)), (bears, At::P(2))]);
    assert_eq!(waiting(&g, c), 1);
    run(&mut g, yes_or_first);
    assert_eq!(pt(&g, hawk), (5, 5), "base 4/4 and a counter");
    assert!(g.has_subtype(hawk, "Dragon") && g.has_subtype(hawk, "Bird"));
    assert_eq!(g.colors_of(hawk), [true, false, false, true, false]);
    assert!(g.keywords(hawk).has(Keywords::FLYING.with(Keywords::LIFELINK)));
    turn_of(&mut g, 1);
    assert_eq!(pt(&g, hawk), (2, 2));
    assert!(!g.has_subtype(hawk, "Dragon"));

    // You may.
    let mut g = multi(4);
    put(&mut g, 0, "Shadow Puppeteers");
    let hawk = put(&mut g, 0, "Healer's Hawk");
    declare(&mut g, &[(hawk, At::P(1))]);
    run(&mut g, no_or_first);
    assert_eq!(pt(&g, hawk), (1, 1));
}

#[test]
fn shadow_puppeteers_bring_two_faeries() {
    let mut g = multi(4);
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let c = hand(&mut g, 0, "Shadow Puppeteers");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Faerie Rogue").len(), 2);
}

#[test]
fn tegan_jovanka_targets_an_attacking_historic_creature() {
    let mut g = multi(4);
    let tegan = put(&mut g, 0, "Tegan Jovanka"); // legendary, at home
    let memnite = put(&mut g, 0, "Memnite");
    let sokka = put(&mut g, 0, "Sokka, Lateral Strategist");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(
        &mut g,
        &[(memnite, At::P(1)), (sokka, At::P(2)), (bears, At::P(3))],
    );
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
            return Action::Target(Target::Object(memnite));
        }
        first(g)
    });
    offered.sort_unstable();
    assert_eq!(offered, vec![memnite, sokka]);
    assert_eq!(pt(&g, memnite), (2, 2));
    assert!(g.keywords(memnite).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.power(tegan), 2);
}

#[test]
fn the_spear_of_bashenga_makes_you_the_monarch_only_if_there_is_none() {
    for before in [None, Some(2)] {
        let mut g = multi(4);
        let c = hand(&mut g, 0, "The Spear of Bashenga");
        g.monarch = before.map(|q| (q, c));
        cast_with(&mut g, c, first);
        let want = before.unwrap_or(0);
        assert_eq!(g.monarch.map(|(q, _)| q), Some(want));
    }
}

#[test]
fn the_spear_of_bashenga_destroys_a_tapped_permanent_of_the_monarch() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let spear = attach(&mut g, 0, "The Spear of Bashenga", a);
    assert_eq!(pt(&g, a), (4, 4));
    g.monarch = Some((2, spear));
    let stones: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
    put(&mut g, 2, "Mind Stone"); // untapped
    for &s in &stones {
        g.objects[s.0 as usize].tapped = true;
    }
    let land = g.permanents(2).find(|&x| g.def_of(x).types.land).expect("a land");
    g.objects[land.0 as usize].tapped = true;
    declare(&mut g, &[(a, At::P(2))]);
    assert!(!g.obj(a).tapped, "vigilance");
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        first(g)
    });
    assert!(offered.is_empty() || offered == vec![stones[2]], "{offered:?}");
    let on: Vec<bool> = stones
        .iter()
        .map(|&s| g.obj(s).zone == Zone::Battlefield)
        .collect();
    assert_eq!(on, vec![true, true, false, true]);

    // Not for another player, nor for the monarch's planeswalker.
    for walkers in [false, true] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Grizzly Bears");
        let spear = attach(&mut g, 0, "The Spear of Bashenga", a);
        g.monarch = Some((2, spear));
        let w = walker(&mut g, 2);
        g.objects[w.0 as usize].tapped = true;
        let at = if walkers { At::W(w) } else { At::P(1) };
        declare(&mut g, &[(a, at)]);
        assert_eq!(waiting(&g, spear), 0);
    }
}

// ---- Onto the battlefield attacking (CR 508.4) ----

/// The players and permanents offered for what a creature attacks.
fn attackable(g: &Game) -> Option<(Vec<usize>, Vec<ObjId>)> {
    use bolt_core::game::w4c_atktrig::W4cAtktrigPick;
    let Some(Decision::LpPbAsk {
        why: LpPbWhy::W4cAtktrig(W4cAtktrigPick::WhatItAttacks),
        ..
    }) = &g.decision
    else {
        return None;
    };
    let l = g.legal_actions();
    let players = l.iter().filter_map(|a| match a {
        Action::ChoosePlayer(q) => Some(*q),
        _ => None,
    });
    let cards = l.iter().filter_map(|a| match a {
        Action::Pick(x) => Some(*x),
        _ => None,
    });
    Some((players.collect(), cards.collect()))
}

#[test]
fn infantry_shield_mobilizes_the_creatures_power() {
    // Seat 0's Shield on seat 1's creature: seat 1 has the ability, chooses, and gets the tokens.
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    attach(&mut g, 0, "Infantry Shield", a);
    attach(&mut g, 0, "Bonesplitter", a); // 4/2
    let w = walker(&mut g, 3);
    assert!(g.keywords(a).has(Keywords::MENACE));
    turn_of(&mut g, 1);
    declare(&mut g, &[(a, At::P(2))]);
    let mut left = vec![
        Action::ChoosePlayer(0),
        Action::ChoosePlayer(2),
        Action::Pick(w),
        Action::ChoosePlayer(3),
    ];
    let who = asked(&mut g, |g| {
        if let Some((mut players, cards)) = attackable(g) {
            players.sort_unstable();
            assert_eq!((players, cards), (vec![0, 2, 3], vec![w]));
            assert_eq!(tokens(g, 1, "Warrior").len(), 4, "asked for each of them in turn");
            return left.remove(0);
        }
        first(g)
    });
    assert_eq!(who, vec![1; 4], "for each of the four");
    let t = tokens(&g, 1, "Warrior");
    assert_eq!(t.len(), 4);
    let c = g.combat.as_ref().expect("in combat");
    assert!(t.iter().all(|x| c.attackers.contains(x) && g.obj(*x).tapped));
    let at: Vec<usize> = t.iter().map(|&x| g.defending_player(x)).collect();
    assert_eq!(at, vec![0, 2, 3, 3]);
    assert_eq!(c.at_planeswalker, vec![(t[2], w)]);
    turn_of(&mut g, 2);
    assert!(tokens(&g, 1, "Warrior").is_empty(), "sacrificed");
}

#[test]
fn infantry_shield_has_nothing_to_ask_with_one_opponent() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Infantry Shield", a);
    declare(&mut g, &[(a, At::P(1))]);
    assert!(asked(&mut g, first).is_empty());
    assert_eq!(tokens(&g, 0, "Warrior").len(), 2);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 36]);
}

/// `name` attacks seat 1; its token attacks seat 3 or seat 2's planeswalker, and is exiled at end of
/// combat.
fn token_until_end_of_combat(name: &str, token: &str, size: (i32, i32)) {
    for at_walker in [false, true] {
        let mut g = multi(4);
        let a = put(&mut g, 0, name);
        let w = walker(&mut g, 2);
        declare(&mut g, &[(a, At::P(1))]);
        let who = asked(&mut g, |g| match attackable(g) {
            Some(_) if at_walker => Action::Pick(w),
            Some(_) => Action::ChoosePlayer(3),
            None => first(g),
        });
        assert_eq!(who, vec![0], "you choose");
        let t = tokens(&g, 0, token);
        assert_eq!(t.len(), 1);
        let t = t[0];
        assert_eq!(pt(&g, t), size);
        assert!(g.obj(t).tapped);
        assert_eq!(g.defending_player(t), if at_walker { 2 } else { 3 });
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(tokens(&g, 0, token).is_empty(), "exiled");
        let hit = life(&g);
        assert_eq!(hit[1], 40 - g.power(a));
        assert_eq!(hit[2], 40);
        assert_eq!(hit[3], if at_walker { 40 } else { 40 - size.0 });
        let loyalty = g.obj(w).loyalty;
        if at_walker {
            assert_eq!(loyalty, (5 - size.0).max(0));
        } else {
            assert_eq!(loyalty, 5);
        }
    }
}

#[test]
fn kari_zev_brings_ragavan_for_the_combat() {
    token_until_end_of_combat("Kari Zev, Skyship Raider", "Ragavan", (2, 1));
}

#[test]
fn geist_of_saint_traft_brings_an_angel_for_the_combat() {
    token_until_end_of_combat("Geist of Saint Traft", "Angel", (4, 4));
}

#[test]
fn zara_takes_a_creature_from_the_defending_players_hand() {
    for at_walker in [false, true] {
        let mut g = multi(4);
        let zara = put(&mut g, 0, "Zara, Renegade Recruiter");
        let w = walker(&mut g, 2);
        let other = walker(&mut g, 3);
        let turtle = hand(&mut g, 2, "Aegis Turtle");
        let hawk = hand(&mut g, 2, "Healer's Hawk");
        hand(&mut g, 2, "Mind Stone");
        hand(&mut g, 3, "Grizzly Bears");
        // Attacking seat 2 or their planeswalker, seat 2 is the defending player (CR 508.5).
        declare(&mut g, &[(zara, if at_walker { At::W(w) } else { At::P(2) })]);
        let mut cards = Vec::new();
        let who = asked(&mut g, |g| {
            if let Some((players, walkers)) = attackable(g) {
                assert_eq!((players, walkers), (vec![2], vec![w]), "not {other:?} or seat 3");
                return if at_walker {
                    Action::ChoosePlayer(2)
                } else {
                    Action::Pick(w)
                };
            }
            let l = g.legal_actions();
            if l.contains(&Action::Pick(hawk)) {
                cards = l;
                return Action::Pick(hawk);
            }
            first(g)
        });
        assert_eq!(who, vec![0, 0], "the card, then what it attacks");
        assert_eq!(cards.len(), 3);
        assert!(cards.contains(&Action::Pick(turtle)) && cards.contains(&Action::No));
        assert_eq!(g.obj(hawk).controller, 0);
        assert!(g.obj(hawk).tapped);
        let c = g.combat.as_ref().expect("in combat");
        assert!(c.attackers.contains(&hawk));
        assert_eq!(c.at_planeswalker.contains(&(hawk, w)), !at_walker);
        assert_eq!(g.defending_player(hawk), 2);
        turn_of(&mut g, 1);
        assert_eq!(g.obj(hawk).zone, Zone::Hand);
        assert!(g.players[2].hand.contains(&hawk), "its owner's hand");
    }
}

#[test]
fn zara_may_take_nothing() {
    for creature in [true, false] {
        let mut g = game2();
        let zara = put(&mut g, 0, "Zara, Renegade Recruiter");
        hand(&mut g, 1, if creature { "Healer's Hawk" } else { "Mind Stone" });
        let before = g.players[1].hand.clone();
        declare(&mut g, &[(zara, At::P(1))]);
        assert_eq!(asked(&mut g, no_or_first).len(), usize::from(creature));
        assert_eq!(g.players[1].hand, before);
    }
}

#[test]
fn nyssa_leaves_you_no_maximum_hand_size() {
    for n in [2, 4] {
        for nyssa in [true, false] {
            let mut g = multi(n);
            if nyssa {
                put(&mut g, 0, "Nyssa of Traken");
            }
            for _ in 0..9 {
                hand(&mut g, 0, "Mind Stone");
            }
            let cards = hand_len(&g, 0);
            turn_of(&mut g, 1); // past the cleanup step of your turn
            assert_eq!(hand_len(&g, 0), if nyssa { cards } else { 7 });
        }
    }
}

#[test]
fn nyssa_taps_and_draws_for_each_artifact_sacrificed() {
    for given in [2, 0] {
        let mut g = multi(4);
        let nyssa = put(&mut g, 0, "Nyssa of Traken");
        let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Mind Stone")).collect();
        let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        put(&mut g, 1, "Mind Stone");
        to_attacks(&mut g);
        let cards = hand_len(&g, 0);
        declare(&mut g, &[(nyssa, At::P(2))]);
        let mut n = 0;
        let who = asked(&mut g, |g| {
            let l = g.legal_actions();
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                // Seats 1 and 2's creatures, then nothing more.
                return theirs[..2]
                    .iter()
                    .map(|&x| Action::Target(Target::Object(x)))
                    .find(|a| l.contains(a))
                    .unwrap_or_else(|| *l.last().expect("an answer"));
            }
            if !matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                return l[0];
            }
            assert!(
                stones.iter().all(|&s| g.obj(s).zone == Zone::Battlefield),
                "all at once"
            );
            assert_eq!(l.len(), 3 - n + 1, "your artifacts left, or done");
            if n < given {
                n += 1;
                Action::Pick(stones[n - 1])
            } else {
                Action::No
            }
        });
        assert_eq!(who, vec![0; given + 1]);
        let gone = stones
            .iter()
            .filter(|&&s| g.obj(s).zone == Zone::Graveyard)
            .count();
        assert_eq!(gone, given);
        assert_eq!(hand_len(&g, 0), cards + given);
        let tapped: Vec<bool> = theirs.iter().map(|&x| g.obj(x).tapped).collect();
        assert_eq!(tapped, vec![given > 0, given > 0, false]);
    }
}

// ---- Lane pc11's parked cards ----

#[test]
fn landroval_triggers_for_each_player_two_creatures_attack() {
    let mut g = multi(4);
    let landroval = put(&mut g, 0, "Landroval, Horizon Witness");
    let bears: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let hawk = put(&mut g, 0, "Healer's Hawk");
    let home = put(&mut g, 0, "Grizzly Bears");
    let w = walker(&mut g, 3);
    declare(
        &mut g,
        &[
            (bears[0], At::P(1)),
            (bears[1], At::P(1)),
            (bears[2], At::P(2)),
            (hawk, At::P(2)),
            (bears[3], At::P(3)), // one at the player, one at their planeswalker
            (bears[4], At::W(w)),
        ],
    );
    let mut offered = Vec::new();
    let mut want = vec![bears[4], bears[0]];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(object_targets(g));
            return Action::Target(Target::Object(want.pop().expect("two triggers")));
        }
        first(g)
    });
    assert_eq!(offered.len(), 2, "seats 1 and 2");
    assert!(!offered[0].contains(&hawk) && !offered[0].contains(&home));
    let flying: Vec<bool> = bears
        .iter()
        .map(|&b| g.keywords(b).has(Keywords::FLYING))
        .collect();
    assert_eq!(flying, vec![true, false, false, false, true]);
    assert_eq!(waiting(&g, landroval), 0);
}

#[test]
fn mirkwood_trapper_shrinks_an_attacker_or_lets_the_attacking_player_pump_one() {
    // (the Trapper's seat, whether its planeswalker is attacked, attacked player)
    for (seat, at_walker, q) in [(1, false, 1), (1, false, 2), (1, true, 1), (0, false, 2)] {
        let mut g = multi(4);
        let trapper = put(&mut g, seat, "Mirkwood Trapper");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let w = walker(&mut g, 1);
        let at = if at_walker { At::W(w) } else { At::P(q) };
        declare(&mut g, &[(a, at), (b, At::P(3))]);
        assert_eq!(waiting(&g, trapper), 1, "one of the two");
        let who = asked(&mut g, |g| {
            let l = g.legal_actions();
            [Action::Pick(b), Action::Target(Target::Object(b))]
                .into_iter()
                .find(|x| l.contains(x))
                .unwrap_or(l[0])
        });
        let attacks_you = seat == q && !at_walker;
        // The attacking player chooses, also when that's the Trapper's controller.
        assert_eq!(who, if attacks_you { vec![] } else { vec![0] });
        assert_eq!(pt(&g, b), (if attacks_you { 0 } else { 4 }, 2));
        assert_eq!(pt(&g, a), (2, 2));
    }
}

#[test]
fn vulpine_harvester_compares_the_total_power_of_the_phyrexians_that_attacked() {
    // Mana value 4 against power 3, 3 and a Bear's 2, then 3 + 3.
    for (two, back) in [(false, false), (true, true)] {
        let mut g = multi(4);
        let fox = put(&mut g, 0, "Vulpine Harvester");
        let other = put(&mut g, 0, "Vulpine Harvester");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let card = graveyard(&mut g, 0, "Solemn Simulacrum"); // {4}
        let mut who = vec![(fox, At::P(1)), (bears, At::P(2))];
        if two {
            who.push((other, At::P(3)));
        }
        declare(&mut g, &who);
        assert_eq!(waiting(&g, fox), 1);
        run(&mut g, pick(vec![Target::Object(card)]));
        assert_eq!(g.obj(card).zone == Zone::Battlefield, back);
    }
}

#[test]
fn kangee_pumps_fliers_attacking_and_blocking() {
    let mut g = multi(4);
    let kangee = put(&mut g, 0, "Kangee, Sky Warden");
    let hawk = put(&mut g, 0, "Healer's Hawk");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(kangee, At::P(1)), (hawk, At::P(2)), (bears, At::P(2))]);
    settle(&mut g);
    assert_eq!(
        (pt(&g, kangee), pt(&g, hawk), pt(&g, bears)),
        ((5, 3), (3, 1), (2, 2))
    );

    let mut g = multi(4);
    let kangee = put(&mut g, 2, "Kangee, Sky Warden");
    let hawk = put(&mut g, 2, "Healer's Hawk");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let home = put(&mut g, 2, "Healer's Hawk");
    let a: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Aegis Turtle")).collect();
    declare(&mut g, &[a[0], a[1], a[2]].map(|c| (c, At::P(2))));
    block(&mut g, &[(kangee, a[0]), (hawk, a[1]), (bears, a[2])]);
    assert_eq!((pt(&g, kangee), pt(&g, hawk)), ((3, 5), (1, 3)));
    assert_eq!((pt(&g, bears), pt(&g, home)), ((2, 2), (1, 1)));
}

#[test]
fn noxious_assault_poisons_each_blockers_controller_this_turn() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let blockers = [
        put(&mut g, 1, "Aegis Turtle"),
        put(&mut g, 1, "Aegis Turtle"),
        put(&mut g, 2, "Aegis Turtle"),
    ];
    put(&mut g, 2, "Aegis Turtle"); // doesn't block
    let c = hand(&mut g, 0, "Noxious Assault");
    cast_with(&mut g, c, first);
    assert_eq!((pt(&g, a), pt(&g, b)), ((4, 4), (4, 4)));
    declare(&mut g, &[(a, At::P(1)), (b, At::P(2))]);
    block(&mut g, &[(blockers[0], a), (blockers[1], a), (blockers[2], b)]);
    let poison = |g: &Game| -> Vec<i32> { (0..4).map(|p| g.players[p].poison).collect() };
    assert_eq!(poison(&g), vec![0, 2, 1, 0]);

    // Only this turn.
    turn_of(&mut g, 1);
    let mine = put(&mut g, 1, "Grizzly Bears");
    let wall = put(&mut g, 3, "Aegis Turtle");
    declare(&mut g, &[(mine, At::P(3))]);
    block(&mut g, &[(wall, mine)]);
    assert!(g.combat.as_ref().expect("in combat").is_blocked(mine));
    assert_eq!(poison(&g), vec![0, 2, 1, 0]);
}

#[test]
fn noxious_assault_ends_with_its_caster_out_of_the_game() {
    for leaves in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Vedalken Orrery"); // to cast the sorcery in another player's turn
        let c = hand(&mut g, 0, "Noxious Assault");
        let mine = put(&mut g, 1, "Grizzly Bears");
        let wall = put(&mut g, 3, "Aegis Turtle");
        turn_of(&mut g, 1);
        while g.pending != Pending::Priority(0) {
            assert_eq!(g.step, Step::Main1);
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "resolved");
        if leaves {
            g.concede(0);
        }
        declare(&mut g, &[(mine, At::P(3))]);
        block(&mut g, &[(wall, mine)]);
        assert!(g.combat.as_ref().expect("in combat").is_blocked(mine));
        // CR 800.4d: no trigger of a player who has left.
        assert_eq!(g.players[3].poison, i32::from(!leaves));
        assert_eq!(g.players[1].poison, 0);
    }
}

#[test]
fn mirkwood_trapper_isnt_attacked_when_only_its_controllers_planeswalker_is() {
    let mut g = multi(4);
    let trapper = put(&mut g, 1, "Mirkwood Trapper");
    let w = walker(&mut g, 1);
    let a = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(a, At::W(w))]);
    // "Whenever a player attacks you" doesn't trigger; "if they aren't attacking you" does.
    let kinds: Vec<_> = g
        .items
        .iter()
        .filter(|i| i.source == trapper)
        .map(|i| i.kind)
        .collect();
    assert_eq!(kinds, vec![bolt_core::StackKind::Trigger(1)]);
    settle(&mut g);
    assert_eq!(pt(&g, a), (4, 2));
}

/// Answers what tokens attack from `at` in order, and everything else with the first legal action.
/// Returns who was asked.
fn aim(g: &mut Game, at: &[Action]) -> Vec<usize> {
    let mut left = at.to_vec();
    let who = asked(g, |g| {
        if attackable(g).is_some() {
            left.remove(0)
        } else {
            first(g)
        }
    });
    assert!(left.is_empty(), "asked for each token");
    who
}

fn defenders(g: &Game, t: &[ObjId]) -> Vec<usize> {
    t.iter().map(|&x| g.defending_player(x)).collect()
}

#[test]
fn each_token_of_a_doubled_attacker_chooses_what_it_attacks() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Geist of Saint Traft");
    put(&mut g, 0, "Anointed Procession");
    declare(&mut g, &[(a, At::P(1))]);
    let who = aim(&mut g, &[Action::ChoosePlayer(2), Action::ChoosePlayer(3)]);
    assert_eq!(who, vec![0, 0], "once for each of the two");
    let t = tokens(&g, 0, "Angel");
    assert_eq!(t.len(), 2);
    let c = g.combat.as_ref().expect("in combat");
    assert!(t.iter().all(|x| c.attackers.contains(x) && g.obj(*x).tapped));
    assert_eq!(defenders(&g, &t), vec![2, 3]);
    let hit = g.power(a);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40 - hit, 36, 36]);
    assert!(tokens(&g, 0, "Angel").is_empty(), "both exiled");

    // One opponent, nothing to choose: nobody is asked.
    let mut g = game2();
    let a = put(&mut g, 0, "Geist of Saint Traft");
    put(&mut g, 0, "Anointed Procession");
    declare(&mut g, &[(a, At::P(1))]);
    assert!(asked(&mut g, first).is_empty());
    assert_eq!(g.combat.as_ref().expect("in combat").attackers.len(), 3);
}

// ---- Lanes pc12 and pc13's parked cards ----

#[test]
fn genestealer_locus_tells_you_from_your_opponents() {
    let mut g = multi(4);
    let locus = put(&mut g, 1, "Genestealer Locus");
    let c: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let (mine, theirs) = (walker(&mut g, 1), walker(&mut g, 2));
    declare(
        &mut g,
        &[
            (c[0], At::P(1)),
            (c[1], At::P(2)),
            (c[2], At::W(mine)),
            (c[3], At::W(theirs)),
        ],
    );
    assert_eq!(waiting(&g, locus), 2, "a planeswalker isn't a player");
    settle(&mut g);
    let size: Vec<(i32, i32)> = c.iter().map(|&x| pt(&g, x)).collect();
    assert_eq!(size, vec![(1, 2), (2, 3), (2, 2), (2, 2)]);

    // Your own creatures, too.
    turn_of(&mut g, 1);
    assert_eq!(pt(&g, c[1]), (2, 2), "until end of turn");
    declare(&mut g, &[(locus, At::P(0))]);
    settle(&mut g);
    assert_eq!(pt(&g, locus), (3, 4));
}

#[test]
fn triarch_stalker_gives_menace_against_the_last_chosen_player() {
    let mut g = multi(4);
    put(&mut g, 0, "Triarch Stalker");
    let c: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let other = put(&mut g, 1, "Grizzly Bears");
    let w = walker(&mut g, 2);
    let mut offered = Vec::new();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = if matches!(g.pending, Pending::Decide(0)) {
            offered = g.legal_actions();
            Action::ChoosePlayer(2)
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    assert_eq!(offered, [1, 2, 3].map(Action::ChoosePlayer).to_vec());
    assert!(!g.keywords(c[0]).has(Keywords::MENACE), "only as it attacks");
    declare(&mut g, &[(c[0], At::P(2)), (c[1], At::P(1)), (c[2], At::W(w))]);
    let menace: Vec<bool> = c.iter().map(|&x| g.keywords(x).has(Keywords::MENACE)).collect();
    assert_eq!(menace, vec![true, false, false]);

    // Still the last chosen player on another turn, for any player's creatures.
    turn_of(&mut g, 1);
    declare(&mut g, &[(other, At::P(2))]);
    assert!(g.keywords(other).has(Keywords::MENACE));

    // One opponent: nothing to ask.
    let mut g = game2();
    put(&mut g, 0, "Triarch Stalker");
    let a = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(a, At::P(1))]);
    assert!(g.keywords(a).has(Keywords::MENACE));
}

#[test]
fn grazilaxx_may_return_a_blocked_creature_and_draws_for_damage() {
    for back in [true, false] {
        let mut g = multi(4);
        let grazilaxx = put(&mut g, 0, "Grazilaxx, Illithid Scholar");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let walls = [put(&mut g, 1, "Aegis Turtle"), put(&mut g, 1, "Aegis Turtle")];
        let (c, d) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
        declare(
            &mut g,
            &[(a, At::P(1)), (b, At::P(2)), (c, At::P(2)), (d, At::P(3))],
        );
        let mut asks = 0;
        block_with(&mut g, &[(walls[0], a), (walls[1], a)], |g| {
            assert!(g.items.iter().all(|i| i.source == grazilaxx));
            asks += 1;
            if back {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asks, 1, "once, however many block it");
        assert_eq!(g.obj(a).zone, if back { Zone::Hand } else { Zone::Battlefield });
        assert_eq!(g.obj(b).zone, Zone::Battlefield, "not blocked");
        let cards = hand_len(&g, 0);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(life(&g)[1..], [40, 36, 38]);
        // Two creatures damaged seat 2, one seat 3: a card for each player, not for each creature.
        assert_eq!(hand_len(&g, 0), cards + 2);
    }
}

#[test]
fn death_kiss_doubles_attackers_of_your_opponents_and_goads_up_to_x() {
    let mut g = multi(4);
    let kiss = put(&mut g, 1, "Death Kiss");
    let c: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let w = walker(&mut g, 2);
    declare(&mut g, &[(c[0], At::P(2)), (c[1], At::P(1)), (c[2], At::W(w))]);
    assert_eq!(waiting(&g, kiss), 1);
    settle(&mut g);
    let power: Vec<i32> = c.iter().map(|&x| g.power(x)).collect();
    assert_eq!(power, vec![4, 2, 2]);
    // Its controller's own creature isn't an opponent's.
    turn_of(&mut g, 1);
    declare(&mut g, &[(kiss, At::P(2))]);
    assert_eq!(waiting(&g, kiss), 0);

    let mut g = multi(4);
    let kiss = put(&mut g, 0, "Death Kiss");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let monstrosity = Action::ActivateX {
        id: kiss,
        n: 0,
        victim: None,
        x: 2,
    };
    act(&mut g, monstrosity);
    let mut chosen = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Object(mine))));
        let next = theirs
            .iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a));
        match next {
            Some(a) => {
                chosen += 1;
                a
            }
            None => *l.last().expect("an answer"),
        }
    });
    assert_eq!(chosen, 2, "up to X");
    assert_eq!(pt(&g, kiss), (7, 7));
    let goaded: Vec<bool> = theirs.iter().map(|&x| g.is_goaded(x)).collect();
    assert_eq!(goaded, vec![true, true, false]);
}

#[test]
fn loot_dispute_pays_for_attacking_who_has_the_initiative() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Loot Dispute");
    cast_with(&mut g, c, first);
    assert_eq!(g.initiative.map(|i| i.0), Some(0));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);

    // (whether the two attack seat 2's planeswalker, else the player they attack, Treasures)
    for (at_walker, q, n) in [(false, 2, 1), (true, 2, 0), (false, 1, 0)] {
        let mut g = multi(4);
        let x = put(&mut g, 0, "Loot Dispute");
        put(&mut g, 3, "Loot Dispute"); // its controller isn't attacking
        let w = walker(&mut g, 2);
        g.initiative = Some((2, w));
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let at = if at_walker { At::W(w) } else { At::P(q) };
        declare(&mut g, &[(a, at), (b, at)]);
        assert_eq!(waiting(&g, x), n);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Treasure").len(), n);
        assert!(tokens(&g, 3, "Treasure").is_empty());
    }
}

#[test]
fn loot_dispute_brings_a_dragon_for_a_completed_dungeon() {
    let mut g = multi(4);
    put(&mut g, 0, "Loot Dispute");
    put(&mut g, 1, "Loot Dispute");
    g.venture[0] = Some((bolt_core::Dungeon::Undercity, 8)); // the last room
    let c = hand(&mut g, 0, "White Plume Adventurer");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Dragon");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (5, 5));
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
    assert!(tokens(&g, 1, "Dragon").is_empty());
}

#[test]
fn unquenchable_fury_is_the_creatures_damage_by_the_defending_players_hand() {
    let mut g = multi(4);
    let hawk = put(&mut g, 0, "Healer's Hawk"); // lifelink
    attach(&mut g, 1, "Unquenchable Fury", hawk);
    for _ in 0..3 {
        hand(&mut g, 2, "Mind Stone");
    }
    let n = hand_len(&g, 2) as i32;
    declare(&mut g, &[(hawk, At::P(2))]);
    assert_eq!(
        g.items.last().map(|i| i.controller),
        Some(0),
        "the creature's ability"
    );
    settle(&mut g);
    assert_eq!(life(&g), vec![40 + n, 40, 40 - n, 40]);
}

#[test]
fn unquenchable_fury_returns_only_from_its_controllers_own_graveyard() {
    for controller in [1, 3] {
        let mut g = multi(4);
        let hawk = put(&mut g, 0, "Healer's Hawk");
        let fury = attach(&mut g, 1, "Unquenchable Fury", hawk);
        g.objects[fury.0 as usize].controller = controller;
        let c = hand(&mut g, 0, "Murder");
        cast_with(&mut g, c, pick(vec![Target::Object(hawk)]));
        assert_eq!(g.obj(hawk).zone, Zone::Graveyard);
        let own = controller == 1;
        assert_eq!(g.obj(fury).zone, if own { Zone::Hand } else { Zone::Graveyard });
        assert_eq!(g.players[1].hand.contains(&fury), own);
    }
}

#[test]
fn zurzoth_draws_and_discards_with_the_players_devils_attack() {
    let mut g = multi(4);
    let zurzoth = put(&mut g, 0, "Zurzoth, Chaos Rider");
    let devil = put(&mut g, 0, "Mayhem Devil");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = walker(&mut g, 3);
    to_attacks(&mut g);
    let piles = |g: &Game| -> Vec<(usize, usize, usize)> {
        (0..4)
            .map(|p| {
                let q = &g.players[p];
                (q.library.len(), q.hand.len(), q.graveyard.len())
            })
            .collect()
    };
    let before = piles(&g);
    declare(
        &mut g,
        &[(zurzoth, At::P(2)), (devil, At::W(w)), (bears, At::P(1))],
    );
    assert_eq!(waiting(&g, zurzoth), 1);
    settle(&mut g);
    let after = piles(&g);
    for p in 0..4 {
        let (library, cards, grave) = before[p];
        let k = usize::from(p == 0 || p == 2); // not for the Bears, nor for a planeswalker
        assert_eq!(after[p], (library - k, cards, grave + k), "seat {p}");
    }
    // Seat 2 drew their first card of the turn on your turn; you aren't an opponent.
    let t = tokens(&g, 0, "Devil");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 1));
    turn_of(&mut g, 1);
    assert_eq!(tokens(&g, 0, "Devil").len(), 1, "their own turn's draw");
}

#[test]
fn inquisitorial_rosette_brings_an_untapped_attacker_and_menace() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Inquisitorial Rosette", a);
    declare(&mut g, &[(a, At::P(1)), (b, At::P(2))]);
    assert_eq!(aim(&mut g, &[Action::ChoosePlayer(3)]), vec![0]);
    let t = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (2, 2));
    assert!(!g.obj(t[0]).tapped && g.keywords(t[0]).has(Keywords::VIGILANCE));
    assert_eq!(defenders(&g, &t), vec![3]);
    let menace = [a, b, t[0], home].map(|x| g.keywords(x).has(Keywords::MENACE));
    assert_eq!(menace, [true, true, true, false]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert_eq!(tokens(&g, 0, "Astartes Warrior"), t, "it stays");

    // Another player's Rosette: they get the token, which can't be attacking on this turn.
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 1, "Inquisitorial Rosette", a);
    declare(&mut g, &[(a, At::P(2))]);
    assert!(asked(&mut g, first).is_empty());
    assert_eq!(tokens(&g, 1, "Astartes Warrior").len(), 1);
    assert_eq!(g.combat.as_ref().expect("in combat").attackers, vec![a]);
    assert!(g.keywords(a).has(Keywords::MENACE));
}

#[test]
fn parhelion_brings_untapped_angels_that_each_choose() {
    for doubled in [false, true] {
        let mut g = multi(4);
        let ship = put(&mut g, 0, "Parhelion II");
        put(&mut g, 0, "Serra Angel");
        if doubled {
            put(&mut g, 0, "Anointed Procession");
        }
        let w = walker(&mut g, 2);
        let crew = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == ship))
            .expect("Serra Angel has power 4");
        act(&mut g, crew);
        settle(&mut g);
        assert!(g.types_of(ship).creature);
        declare(&mut g, &[(ship, At::P(1))]);
        let at = [
            Action::ChoosePlayer(2),
            Action::ChoosePlayer(3),
            Action::Pick(w),
            Action::ChoosePlayer(1),
        ];
        let n = if doubled { 4 } else { 2 };
        assert_eq!(aim(&mut g, &at[..n]), vec![0; n]);
        let t = tokens(&g, 0, "Angel");
        assert_eq!(t.len(), n);
        assert!(t.iter().all(|&x| !g.obj(x).tapped && pt(&g, x) == (4, 4)));
        assert_eq!(defenders(&g, &t), [2, 3, 2, 1][..n].to_vec());
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(life(&g), vec![40, if doubled { 31 } else { 35 }, 36, 36]);
        assert_eq!(g.obj(w).loyalty, if doubled { 1 } else { 5 });
        assert_eq!(tokens(&g, 0, "Angel").len(), n, "they stay");
    }
}

#[test]
fn indulge_brings_citizens_and_excess_counts_who_dealt_damage() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 2, "Aegis Turtle");
    let w = walker(&mut g, 2);
    let c = hand(&mut g, 0, "Indulge // Excess");
    cast_with(&mut g, c, first);
    declare(&mut g, &[(a, At::P(1)), (b, At::P(2))]);
    assert_eq!(waiting(&g, c), 2);
    assert_eq!(
        aim(&mut g, &[Action::ChoosePlayer(3), Action::Pick(w)]),
        vec![0, 0]
    );
    let t = tokens(&g, 0, "Citizen");
    assert_eq!(t.len(), 2, "the Citizens didn't attack themselves");
    assert!(t.iter().all(|&x| g.obj(x).tapped && pt(&g, x) == (1, 1)));
    assert_eq!(g.colors_of(t[0]), [true, false, false, false, true]);
    block(&mut g, &[(wall, b)]);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g), vec![40, 38, 40, 39]);
    assert_eq!(g.obj(w).loyalty, 4);

    // The Bears and the Citizen that hit a player: not the blocked ones, nor the planeswalker's.
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

// ---- For cards that wait for a token (Vrestin, Scriv), on made-up cards ----

/// The numbers of the made-up cards, after the pool's.
struct MadeUp {
    /// Scriv's token.
    contract: usize,
    /// A colorless 2/2: "Whenever this creature attacks, create a Contract attached to target creature
    /// an opponent controls."
    scribe: usize,
    /// A 1/1 Insect: "Whenever you attack with one or more Insects, put a +1/+1 counter on each of
    /// them."
    queen: usize,
}

fn made_up() -> (Game, MadeUp) {
    use bolt_core::{Ability, CardDef, Controller, Effect, Filter, Trigger, Types, When};
    use bolt_core::{W4cAtktrigEffect, W4cAtktrigWhen, W4cAtktrigWho};
    let mut defs = (*set("CMD").unwrap().defs).clone();
    let at = MadeUp {
        contract: defs.len(),
        scribe: defs.len() + 1,
        queen: defs.len() + 2,
    };
    let trigger = |when, targets, e| Trigger {
        when,
        ability: Ability::new(targets, vec![Effect::LaneW4cAtktrig(e)]),
    };
    let mut contract = CardDef {
        name: "Contract".to_string(),
        types: Types {
            enchantment: true,
            ..Types::default()
        },
        subtypes: vec!["Aura".to_string()],
        colors: [true, false, false, false, false],
        token: true,
        aura: true,
        spell: Some(Ability::new(vec![Filter::CREATURE], vec![])),
        ..CardDef::default()
    };
    contract.triggers.push(trigger(
        When::W4cAtktrig(W4cAtktrigWhen::AttachedAttacks {
            granted: false,
            alone: false,
        }),
        vec![],
        W4cAtktrigEffect::ItGetsOrItsControllerLoses {
            power: 2,
            toughness: 0,
            life: 2,
        },
    ));
    let mut scribe = CardDef::creature("Scribe", "{2}", 2, 2, Keywords::NONE);
    scribe.triggers.push(trigger(
        When::Attacks,
        vec![Filter::CREATURE.controlled_by(Controller::Opponent)],
        W4cAtktrigEffect::AuraTokenAttached {
            def: at.contract,
            slot: 0,
        },
    ));
    let mut queen = CardDef::creature("Queen", "{G}", 1, 1, Keywords::NONE);
    queen.subtypes = vec!["Insect".to_string()];
    queen.triggers.push(trigger(
        When::W4cAtktrig(W4cAtktrigWhen::OneOrMoreAttack(W4cAtktrigWho {
            subtype: Some("Insect"),
            ..W4cAtktrigWho::YOURS
        })),
        vec![],
        W4cAtktrigEffect::TheyGetCounters(1),
    ));
    defs.extend([contract, scribe, queen]);
    let mut g = game_of(std::sync::Arc::new(defs), 4, 5);
    g.multi_combat = true;
    (g, at)
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn on_creature(g: &mut Game, p: usize, aura: usize, c: ObjId) -> ObjId {
    let x = put_def(g, p, aura);
    let zcc = g.obj(c).zcc;
    g.objects[x.0 as usize].attached_to = Some((c, zcc));
    x
}

#[test]
fn a_counter_for_each_attacking_insect_still_on_the_battlefield() {
    let (mut g, at) = made_up();
    let queen = put_def(&mut g, 0, at.queen);
    let at_walker = put(&mut g, 0, "Time Beetle");
    let withdrawn = put(&mut g, 0, "Virus Beetle");
    let dies = put(&mut g, 0, "Buzz Bots");
    let home = put(&mut g, 0, "Virus Beetle");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put_def(&mut g, 1, at.queen);
    let recon = put(&mut g, 0, "Reconnaissance");
    let murder = hand(&mut g, 0, "Murder");
    let w = walker(&mut g, 2);
    declare(
        &mut g,
        &[
            (queen, At::P(1)),
            (at_walker, At::W(w)),
            (withdrawn, At::P(3)),
            (dies, At::P(3)),
            (bears, At::P(1)),
        ],
    );
    assert_eq!(waiting(&g, queen), 1, "once for all of them");
    assert_eq!(waiting(&g, theirs), 0, "you don't attack");
    // In response, one leaves combat and one dies.
    act(&mut g, Action::Activate(recon, 0));
    act(&mut g, Action::Target(Target::Object(withdrawn)));
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![Target::Object(dies)]));
    assert!(!g
        .combat
        .as_ref()
        .expect("in combat")
        .attackers
        .contains(&withdrawn));
    assert_eq!(g.obj(dies).zone, Zone::Graveyard);
    let counters = [queen, at_walker, withdrawn, dies, home, bears, theirs].map(|x| g.obj(x).counters);
    assert_eq!(counters, [1, 1, 1, 0, 0, 0, 0]);

    // No Insect attacks.
    let (mut g, at) = made_up();
    let queen = put_def(&mut g, 0, at.queen);
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, At::P(1))]);
    assert_eq!(waiting(&g, queen), 0);
}

#[test]
fn a_contract_wants_its_creature_to_attack_your_opponents() {
    // Seat 1's Contract on seat 0's creature: (what it attacks, what happens in response, its power
    // after, the life seat 0 loses).
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        Nothing,
        LeavesCombat,
        Dies,
    }
    for (q, at_walker, then, power, lost) in [
        (2, false, Then::Nothing, 4, 0),
        (1, false, Then::Nothing, 2, 2),
        (2, true, Then::Nothing, 2, 2),
        (2, false, Then::LeavesCombat, 2, 2),
        // As it last was on the battlefield (CR 608.2h).
        (2, false, Then::Dies, 2, 0),
        (1, false, Then::Dies, 2, 2),
        (2, true, Then::Dies, 2, 2),
    ] {
        let (mut g, at) = made_up();
        let a = put(&mut g, 0, "Grizzly Bears");
        let contract = on_creature(&mut g, 1, at.contract, a);
        let recon = put(&mut g, 0, "Reconnaissance");
        let murder = hand(&mut g, 0, "Murder");
        let w = walker(&mut g, 2);
        declare(&mut g, &[(a, if at_walker { At::W(w) } else { At::P(q) })]);
        assert_eq!(waiting(&g, contract), 1);
        match then {
            Then::Nothing => {}
            Then::LeavesCombat => {
                act(&mut g, Action::Activate(recon, 0));
            }
            Then::Dies => {
                act(&mut g, Action::Cast(murder));
            }
        }
        run(&mut g, pick(vec![Target::Object(a)]));
        let case = format!("seat {q}, planeswalker {at_walker}, {then:?}");
        assert_eq!(g.obj(a).zone == Zone::Battlefield, then != Then::Dies, "{case}");
        if then != Then::Dies {
            assert_eq!(pt(&g, a), (power, 2), "{case}");
        }
        assert_eq!(life(&g), vec![40 - lost, 40, 40, 40], "{case}");
    }

    // The creature's controller loses the life, whoever that is, on their turn.
    let (mut g, at) = made_up();
    let a = put(&mut g, 3, "Grizzly Bears");
    on_creature(&mut g, 0, at.contract, a);
    turn_of(&mut g, 3);
    declare(&mut g, &[(a, At::P(0))]);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 38]);
}

#[test]
fn a_contract_is_created_attached_only_where_it_can_be() {
    for doubled in [false, true] {
        let (mut g, at) = made_up();
        let scribe = put_def(&mut g, 0, at.scribe);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 2, "Grizzly Bears");
        let witch = put(&mut g, 1, "Malakir Bloodwitch"); // protection from white
        if doubled {
            put(&mut g, 0, "Anointed Procession");
        }
        to_attacks(&mut g);
        declare(&mut g, &[(scribe, At::P(3))]);
        let mut offered = Vec::new();
        // The target is chosen as the trigger goes on the stack.
        run(&mut g, |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                offered = l;
                return Action::Target(Target::Object(theirs));
            }
            first(g)
        });
        assert!(offered.contains(&theirs) && offered.contains(&witch) && !offered.contains(&mine));
        let t = tokens(&g, 0, "Contract");
        assert_eq!(t.len(), if doubled { 2 } else { 1 });
        let zcc = g.obj(theirs).zcc;
        assert!(t.iter().all(|&x| g.obj(x).attached_to == Some((theirs, zcc))));
        assert_eq!(pt(&g, theirs), (2, 2));
    }

    // The colorless Scribe may target the Bloodwitch, but the white Contract can't enchant it.
    let (mut g, at) = made_up();
    let scribe = put_def(&mut g, 0, at.scribe);
    let witch = put(&mut g, 1, "Malakir Bloodwitch");
    declare(&mut g, &[(scribe, At::P(3))]);
    run(&mut g, pick(vec![Target::Object(witch)]));
    assert!(tokens(&g, 0, "Contract").is_empty());
    assert!(g.players[0].graveyard.is_empty(), "never created");
}

#[test]
fn scriv_makes_a_contract_as_it_enters_and_as_it_attacks() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let scriv = hand(&mut g, 0, "Scriv, the Obligator");
    act(&mut g, Action::Cast(scriv));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&mine), "an opponent's creature");
        pick(vec![Target::Object(a)])(g)
    });
    let t = tokens(&g, 0, "Contract");
    assert_eq!(t.len(), 1);
    let d = g.def_of(t[0]);
    assert_eq!(d.colors, [true, false, false, false, false]);
    assert!(d.aura && d.types.enchantment && !d.types.creature);
    assert_eq!(d.subtypes, vec!["Aura".to_string()], "not a Role");
    assert_eq!(g.obj(t[0]).attached_to.map(|e| e.0), Some(a));
    turn_of(&mut g, 0);
    declare(&mut g, &[(scriv, At::P(3))]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(tokens(&g, 0, "Contract").len(), 2);

    // "Your" is the Contract's controller (seat 0), not the creatures' (seat 1): one attacks a third
    // player and grows, the other attacks seat 0, so that seat 1 loses 2.
    turn_of(&mut g, 1);
    let before = life(&g);
    declare(&mut g, &[(a, At::P(2)), (b, At::P(0))]);
    settle(&mut g);
    assert_eq!((pt(&g, a), pt(&g, b)), ((4, 2), (2, 2)));
    let after = life(&g);
    assert_eq!(after[1], before[1] - 2);
    assert_eq!((after[0], after[2], after[3]), (before[0], before[2], before[3]));
}

// ---- With two players: your opponent has no other opponent than you ----

#[test]
fn genestealer_locus_with_two_players() {
    let mut g = game2();
    let locus = put(&mut g, 1, "Genestealer Locus");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let w = walker(&mut g, 1);
    declare(&mut g, &[(a, At::P(1)), (b, At::W(w))]);
    assert_eq!(waiting(&g, locus), 1);
    settle(&mut g);
    assert_eq!((pt(&g, a), pt(&g, b)), ((1, 2), (2, 2)));
    turn_of(&mut g, 1);
    declare(&mut g, &[(locus, At::P(0))]);
    assert_eq!(waiting(&g, locus), 1);
    settle(&mut g);
    assert_eq!(pt(&g, locus), (3, 4), "your opponent is attacked");
}

#[test]
fn death_kiss_with_two_players() {
    let mut g = game2();
    let kiss = put(&mut g, 1, "Death Kiss");
    let a = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(a, At::P(1))]);
    assert_eq!(waiting(&g, kiss), 0, "you aren't your own opponent");
    settle(&mut g);
    assert_eq!(g.power(a), 2);

    let mut g = game2();
    let kiss = put(&mut g, 0, "Death Kiss");
    let theirs = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
    let monstrosity = Action::ActivateX {
        id: kiss,
        n: 0,
        victim: None,
        x: 1,
    };
    act(&mut g, monstrosity);
    run(&mut g, pick(vec![obj(theirs[0]), obj(theirs[1])]));
    assert_eq!(pt(&g, kiss), (6, 6));
    let goaded = theirs.map(|x| g.is_goaded(x));
    assert_eq!(goaded, [true, false], "up to X, here one");
}

#[test]
fn scriv_with_two_players() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let scriv = hand(&mut g, 0, "Scriv, the Obligator");
    cast_with(&mut g, scriv, pick(vec![obj(a)]));
    let t = tokens(&g, 0, "Contract");
    assert_eq!(t.len(), 1);
    assert_eq!(g.obj(t[0]).attached_to.map(|e| e.0), Some(a));
    turn_of(&mut g, 1);
    let before = life(&g);
    declare(&mut g, &[(a, At::P(0))]);
    settle(&mut g);
    assert_eq!(pt(&g, a), (2, 2), "it can't attack an opponent of yours");
    assert_eq!(life(&g), vec![before[0], before[1] - 2]);
}

#[test]
fn mirkwood_trapper_with_two_players() {
    // (the Trapper's seat, whether seat 1's planeswalker is attacked)
    for (seat, at_walker) in [(1, false), (1, true), (0, false)] {
        let mut g = game2();
        let trapper = put(&mut g, seat, "Mirkwood Trapper");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let w = walker(&mut g, 1);
        let at = || if at_walker { At::W(w) } else { At::P(1) };
        declare(&mut g, &[(a, at()), (b, at())]);
        assert_eq!(waiting(&g, trapper), 1, "one of the two");
        let who = asked(&mut g, |g| {
            let l = g.legal_actions();
            [Action::Pick(b), Action::Target(obj(b))]
                .into_iter()
                .find(|x| l.contains(x))
                .unwrap_or(l[0])
        });
        let attacks_you = seat == 1 && !at_walker;
        assert_eq!(who, if attacks_you { vec![] } else { vec![0] });
        assert_eq!(pt(&g, b), (if attacks_you { 0 } else { 4 }, 2));
        assert_eq!(pt(&g, a), (2, 2));
    }
}

#[test]
fn zurzoth_with_two_players() {
    let mut g = game2();
    let zurzoth = put(&mut g, 0, "Zurzoth, Chaos Rider");
    to_attacks(&mut g);
    let piles = |g: &Game| -> Vec<(usize, usize, usize)> {
        let of = |q: usize| &g.players[q];
        (0..2)
            .map(|q| (of(q).library.len(), of(q).hand.len(), of(q).graveyard.len()))
            .collect()
    };
    let before = piles(&g);
    declare(&mut g, &[(zurzoth, At::P(1))]);
    assert_eq!(waiting(&g, zurzoth), 1);
    settle(&mut g);
    let want: Vec<(usize, usize, usize)> = before.iter().map(|&(l, h, y)| (l - 1, h, y + 1)).collect();
    assert_eq!(piles(&g), want, "each draws, then discards");
    assert_eq!(
        tokens(&g, 0, "Devil").len(),
        1,
        "seat 1's first card, in your turn"
    );
    turn_of(&mut g, 1);
    assert_eq!(
        tokens(&g, 0, "Devil").len(),
        1,
        "not for a card drawn in their own turn"
    );
}
