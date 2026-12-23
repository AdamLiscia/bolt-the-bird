//! Cards push 4, core lane want8: Equipment and planeswalkers. Scripts in src/scripts/w4_c_want8.rs,
//! engine in bolt-core game/w4c_want8.rs. Helpers copied from tests/w4_c_grants3.rs.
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
    Action, CommanderOptions, Decision, FaceDownSlot, Game, Keywords, ObjId, Pending, Step, Target, When,
    Zone,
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

#[test]
fn every_lane_want8_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_WANT8_SCRIPTED {
        supported(name);
        let ext = set("CMD").unwrap().defs[cid(name)].mana_ext.w4c_want8;
        assert!(ext.card, "{name} turns the lane's hooks on");
    }
    // No other card does.
    assert!(
        !set("CMD").unwrap().defs[cid("Bonesplitter")]
            .mana_ext
            .w4c_want8
            .card
    );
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

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attackers(g);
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

/// Passes through combat (no blocks) to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

fn power(g: &Game, c: ObjId) -> i32 {
    g.power(c)
}

/// The activated abilities `c` can use now.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Passes until seat `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Casts `name` from hand at `at` (each chosen in turn), and resolves everything.
fn cast_at(g: &mut Game, p: usize, name: &str, at: &[ObjId]) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(obj(t)));
    }
    run(g, first);
}

/// Attacks seat `q` with `a`, blocked by `b`, and resolves what that triggers.
fn attack_blocked(g: &mut Game, a: ObjId, q: usize, b: ObjId) {
    attack(g, &[(a, q)]);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    act(
        g,
        Action::Block {
            blocker: b,
            attacker: a,
        },
    );
    act(g, Action::FinishBlocks);
    settle(g);
}

/// Casts the Aura `name` of seat `p` on `at`; the Aura.
fn enchant(g: &mut Game, p: usize, name: &str, at: ObjId) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![obj(at)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(at));
    c
}

/// The first of `want` that's legal, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Adds a card to the top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// A planeswalker of seat `p` with `loyalty` counters.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, p, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

/// Attaches `gear` to `c`, as if it had been equipped earlier.
fn gear(g: &mut Game, p: usize, name: &str, c: ObjId) -> ObjId {
    let e = put(g, p, name);
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
    e
}

fn holder(g: &Game, e: ObjId) -> Option<ObjId> {
    g.obj(e).attached_to.map(|a| a.0)
}

fn has(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

/// Seat 0 activates loyalty ability `n` of `w`; everything resolves with `f`'s answers.
fn loyal(g: &mut Game, w: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Loyalty(w, n));
    run(g, f);
}

/// Seat `p` casts `name` at `t`, and everything resolves.
fn shoot(g: &mut Game, p: usize, name: &str, t: Target) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    run(g, first);
}

/// Everything resolves; each `LpPbAsk` is answered with the first of `want` on offer (else the last
/// card), and who was asked is kept.
fn asked(g: &mut Game, want: &[ObjId]) -> Vec<usize> {
    let mut who = Vec::new();
    run(g, |g| {
        let l = g.legal_actions();
        if let Some(Decision::LpPbAsk { player, .. }) = g.decision {
            who.push(player);
            let of = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
            return of.unwrap_or(l[l.len() - 1]);
        }
        l[0]
    });
    who
}

// ---- Cards ----

#[test]
fn blacksmiths_skill_pumps_only_an_artifact_creature_and_ends_with_the_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let robot = put(&mut g, 0, "Memnite");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, 0, "Sol Ring");
        for (c, want) in [(robot, (3, 3)), (bear, (2, 2))] {
            shoot(&mut g, 0, "Blacksmith's Skill", obj(c));
            assert_eq!(pt(&g, c), want);
            assert!(has(&g, c, Keywords::HEXPROOF) && has(&g, c, Keywords::INDESTRUCTIBLE));
        }
        shoot(&mut g, 0, "Blacksmith's Skill", obj(ring));
        assert!(has(&g, ring, Keywords::INDESTRUCTIBLE));
        // An opponent can't target it now.
        let q = far(n);
        until_priority(&mut g, q);
        let bolt = hand(&mut g, q, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        assert!(!object_targets(&g).contains(&bear));
        act(&mut g, Action::Target(Target::Player(0)));
        run(&mut g, first);
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, robot), (1, 1));
        assert!(!has(&g, bear, Keywords::HEXPROOF) && !has(&g, bear, Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn caduceus_shields_the_equipped_creature_at_thirty_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let staff = put(&mut g, 0, "Caduceus, Staff of Hermes");
        act(&mut g, Action::Activate(staff, 0));
        act(&mut g, Action::Target(obj(bear)));
        settle(&mut g);
        assert_eq!(holder(&g, staff), Some(bear));
        assert_eq!(pt(&g, bear), (7, 7));
        assert!(has(&g, bear, Keywords::LIFELINK) && has(&g, bear, Keywords::INDESTRUCTIBLE));
        shoot(&mut g, 0, "Shock", obj(bear));
        assert_eq!(g.obj(bear).damage, 0);
        g.players[0].life = 29;
        assert_eq!(pt(&g, bear), (2, 2));
        assert!(has(&g, bear, Keywords::LIFELINK) && !has(&g, bear, Keywords::INDESTRUCTIBLE));
        // Someone else's 30 life is no help, and now the damage is dealt.
        shoot(&mut g, 0, "Shock", obj(bear));
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(holder(&g, staff), None);
    }
}

#[test]
fn caduceus_shields_by_the_life_before_the_combat_damage() {
    for n in [2, 4] {
        // 28 life: lifelink makes it 30 in the same step, too late for the blocker's damage.
        let mut g = multi(n);
        let q = far(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        gear(&mut g, 0, "Caduceus, Staff of Hermes", bear);
        g.players[0].life = 28;
        let wall = put(&mut g, q, "Grizzly Bears");
        attack_blocked(&mut g, bear, q, wall);
        finish_combat(&mut g);
        assert_eq!(g.players[0].life, 30, "{n}");
        assert_eq!(
            (g.obj(bear).zone, g.obj(bear).damage),
            (Zone::Battlefield, 2),
            "{n}"
        );
        assert_eq!(pt(&g, bear), (7, 7));

        // 30 life: the damage dealt to you in the same step doesn't end the shield.
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        gear(&mut g, 0, "Caduceus, Staff of Hermes", bear);
        g.players[0].life = 30;
        let [one, two] = [(); 2].map(|()| put(&mut g, q, "Grizzly Bears"));
        turn_of(&mut g, 3 + q as u32, q);
        attack(&mut g, &[(one, 0), (two, 0)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
        let a = Action::Block {
            blocker: bear,
            attacker: two,
        };
        act(&mut g, a);
        act(&mut g, Action::FinishBlocks);
        finish_combat(&mut g);
        assert_eq!(g.players[0].life, 30 - 2 + 7, "{n}");
        assert_eq!(
            (g.obj(bear).zone, g.obj(bear).damage),
            (Zone::Battlefield, 0),
            "{n}"
        );
        assert_eq!(g.obj(two).zone, Zone::Graveyard);
    }
}

#[test]
fn chainsaw_counts_each_batch_of_deaths_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let saw = hand(&mut g, 0, "Chainsaw");
        cast_with(&mut g, saw, pick(vec![obj(theirs)]));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(g.obj(saw).kind_counters, 1);
        for p in 0..n {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Llanowar Elves");
        }
        cast_at(&mut g, 0, "Day of Judgment", &[]);
        assert_eq!(g.obj(saw).kind_counters, 2, "one trigger for all of them");
        turn_of(&mut g, 3 + n as u32, 0);
        let bear = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(saw, 0));
        act(&mut g, Action::Target(obj(bear)));
        settle(&mut g);
        assert_eq!(pt(&g, bear), (4, 2));
        // A creature that's exiled didn't die.
        shoot(&mut g, 0, "Swords to Plowshares", obj(bear));
        assert_eq!(g.obj(saw).kind_counters, 2);
    }
}

#[test]
fn chainsaw_comes_back_without_its_rev_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saw = put(&mut g, 0, "Chainsaw");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        shoot(&mut g, 0, "Shock", obj(theirs));
        assert_eq!(g.obj(saw).kind_counters, 1);
        cast_at(&mut g, 0, "Into the Roil", &[saw]);
        assert_eq!(g.obj(saw).zone, Zone::Hand);
        cast_with(&mut g, saw, no_or_first);
        assert_eq!(
            (g.obj(saw).zone, g.obj(saw).kind_counters),
            (Zone::Battlefield, 0),
            "{n}"
        );
        // The new one counts from there.
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        shoot(&mut g, 0, "Shock", obj(theirs));
        assert_eq!(g.obj(saw).kind_counters, 1, "{n}");
    }
}

#[test]
fn chainsaws_old_trigger_does_nothing_for_the_new_chainsaw() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Leyline of Anticipation");
        let saw = put(&mut g, 0, "Chainsaw");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(obj(theirs)));
        advance(&mut g, |g| {
            g.obj(theirs).zone == Zone::Graveyard && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.items.len(), 1, "{n}: the trigger is on the stack");
        // In response, it goes to hand and is cast again.
        let roil = hand(&mut g, 0, "Into the Roil");
        act(&mut g, Action::Cast(roil));
        act(&mut g, Action::Target(obj(saw)));
        advance(&mut g, |g| {
            g.obj(saw).zone == Zone::Hand && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(saw));
        advance(&mut g, |g| g.obj(saw).zone == Zone::Battlefield);
        assert!(!g.items.is_empty(), "{n}: the old trigger still waits");
        run(&mut g, no_or_first);
        assert_eq!(
            (g.obj(saw).zone, g.obj(saw).kind_counters),
            (Zone::Battlefield, 0),
            "{n}"
        );
    }
}

#[test]
fn chainsaw_may_enter_without_a_target() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let saw = hand(&mut g, 0, "Chainsaw");
    cast_with(&mut g, saw, no_or_first);
    assert_eq!((g.obj(saw).zone, g.obj(mine).damage), (Zone::Battlefield, 0));
}

#[test]
fn collective_inferno_doubles_only_the_chosen_types_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, 0, "Guttersnipe");
        put(&mut g, q, "Guttersnipe");
        let fire = hand(&mut g, 0, "Collective Inferno");
        act(&mut g, Action::Cast(fire));
        run(&mut g, |g| {
            if let Some(Decision::ChooseCreatureType { options, .. }) = &g.decision {
                let i = options
                    .iter()
                    .position(|t| t == "Goblin")
                    .expect("Goblin is offered");
                return Action::Mode(i as u8);
            }
            first(g)
        });
        assert_eq!(g.obj(fire).chosen_type.as_deref(), Some("Goblin"));
        let before = life(&g);
        shoot(&mut g, 0, "Shock", Target::Player(q)); // 2, and 2 doubled to each opponent
        for p in 1..n {
            let shock = if p == q { 2 } else { 0 };
            assert_eq!(g.players[p].life, before[p] - 4 - shock, "seat {p}");
        }
        // Another player's Goblin isn't doubled.
        until_priority(&mut g, q);
        let mine = g.players[0].life;
        shoot(&mut g, q, "Shock", Target::Player(0));
        assert_eq!(g.players[0].life, mine - 4);
    }
}

#[test]
fn garruk_exiles_opponents_creatures_that_would_die() {
    for n in [2, 4] {
        let mut g = multi(n);
        walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        let creatures: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        cast_at(&mut g, 0, "Day of Judgment", &[]);
        assert_eq!(g.obj(creatures[0]).zone, Zone::Graveyard);
        for &c in &creatures[1..] {
            assert_eq!(g.obj(c).zone, Zone::Exile);
        }
    }
}

#[test]
fn garruks_shrinking_lasts_until_his_controllers_next_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let big = put(&mut g, q, "Colossal Dreadmaw");
        let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        loyal(&mut g, w, 0, pick(vec![obj(big)]));
        assert_eq!((g.obj(w).loyalty, pt(&g, big)), (7, (2, 5)));
        for k in 1..n {
            turn_of(&mut g, 3 + k as u32, k);
            assert_eq!(pt(&g, big), (2, 5), "seat {k}'s turn");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(pt(&g, big), (6, 6));
    }
}

#[test]
fn garruk_makes_each_player_sacrifice_and_a_beast_for_yours() {
    for n in [2, 4] {
        let mut g = multi(n);
        let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        let mut kept = Vec::new();
        let mut gone = Vec::new();
        for p in 0..n {
            kept.push(put(&mut g, p, "Grizzly Bears"));
            gone.push(put(&mut g, p, "Savannah Lions"));
        }
        act(&mut g, Action::Loyalty(w, 1));
        let who = asked(&mut g, &gone);
        assert_eq!(
            who,
            (0..n).collect::<Vec<_>>(),
            "each player chooses, in turn order"
        );
        for p in 0..n {
            assert_eq!(g.obj(kept[p]).zone, Zone::Battlefield);
            let to = if p == 0 { Zone::Graveyard } else { Zone::Exile };
            assert_eq!(g.obj(gone[p]).zone, to);
        }
        let beasts = tokens(&g, 0, "Beast");
        assert_eq!(beasts.len(), 1);
        assert_eq!(pt(&g, beasts[0]), (4, 4));
        assert!(has(&g, beasts[0], Keywords::TRAMPLE));
        // With no creature of your own: no Beast.
        let mut g = multi(n);
        let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        loyal(&mut g, w, 1, first);
        assert_eq!(g.obj(theirs).zone, Zone::Exile);
        assert!(tokens(&g, 0, "Beast").is_empty());
    }
}

/// Passes, or answers with `no_or_first`, until an `LpPbAsk` is open for seat `p`.
fn until_asked(g: &mut Game, p: usize) {
    let mut guard = 0;
    while !(matches!(g.decision, Some(Decision::LpPbAsk { .. })) && g.pending == Pending::Decide(p)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => no_or_first(g),
        };
        act(g, a);
    }
}

// Conceding ends a game of two, so these run at three and four seats.
#[test]
fn garruks_sacrifice_goes_on_when_the_player_asked_concedes() {
    for n in [3, 4] {
        for quitter in 1..n {
            let mut g = multi(n);
            let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
            let mut kept = Vec::new();
            let mut gone = Vec::new();
            for p in 0..n {
                kept.push(put(&mut g, p, "Grizzly Bears"));
                gone.push(put(&mut g, p, "Savannah Lions"));
            }
            act(&mut g, Action::Loyalty(w, 1));
            for p in 0..quitter {
                until_asked(&mut g, p);
                act(&mut g, Action::Pick(gone[p]));
            }
            until_asked(&mut g, quitter);
            g.concede(quitter);
            let who = asked(&mut g, &gone);
            assert_eq!(who, (quitter + 1..n).collect::<Vec<_>>(), "{n}: {quitter} left");
            for p in (0..n).filter(|&p| p != quitter) {
                assert_eq!(g.obj(kept[p]).zone, Zone::Battlefield, "{n}: seat {p}");
                let to = if p == 0 { Zone::Graveyard } else { Zone::Exile };
                assert_eq!(g.obj(gone[p]).zone, to, "{n}: seat {p}, {quitter} left");
            }
            assert_eq!(g.obj(gone[quitter]).zone, Zone::Left);
            assert_eq!(tokens(&g, 0, "Beast").len(), 1, "{n}: {quitter} left");
        }
    }
}

#[test]
fn garruk_leaves_alone_what_left_with_a_player_who_had_chosen() {
    for n in [3, 4] {
        let mut g = multi(n);
        let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        let mut gone = Vec::new();
        for p in 0..n {
            put(&mut g, p, "Grizzly Bears");
            gone.push(put(&mut g, p, "Savannah Lions"));
        }
        act(&mut g, Action::Loyalty(w, 1));
        for p in 0..2 {
            until_asked(&mut g, p);
            act(&mut g, Action::Pick(gone[p]));
        }
        until_asked(&mut g, 2);
        g.concede(1);
        assert_eq!(g.pending, Pending::Decide(2), "{n}: seat 2 is still asked");
        let who = asked(&mut g, &gone);
        assert_eq!(who, (2..n).collect::<Vec<_>>());
        assert_eq!(g.obj(gone[1]).zone, Zone::Left, "{n}: not back in a graveyard");
        assert_eq!(g.obj(gone[2]).zone, Zone::Exile);
        assert_eq!(tokens(&g, 0, "Beast").len(), 1);
    }
}

#[test]
fn garruks_discard_goes_on_when_the_player_asked_concedes() {
    for n in [3, 4] {
        for halfway in [false, true] {
            let mut g = multi(n);
            for p in 0..n {
                g.players[p].hand.clear();
            }
            let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
            let mut want = Vec::new();
            for p in 1..n {
                want.push(hand(&mut g, p, "Mountain"));
                want.push(hand(&mut g, p, "Shock"));
                hand(&mut g, p, "Shock");
            }
            act(&mut g, Action::Loyalty(w, 2));
            until_asked(&mut g, 1);
            if halfway {
                act(&mut g, Action::Pick(want[0]));
                assert_eq!(g.pending, Pending::Decide(1));
            }
            g.concede(1);
            let who = asked(&mut g, &want);
            assert_eq!(who, (2..n).flat_map(|p| [p, p]).collect::<Vec<_>>(), "{n}");
            assert_eq!(g.obj(want[0]).zone, Zone::Left, "{n}: {halfway}");
            for p in 2..n {
                assert_eq!(g.players[p].hand.len(), 1, "{n}: seat {p}");
            }
            // Each of the others discarded a land.
            assert_eq!(g.players[0].hand.len(), n - 2, "{n}: {halfway}");
        }
    }
}

#[test]
fn garruk_draws_for_each_opponent_who_kept_their_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        for p in 0..n {
            g.players[p].hand.clear();
        }
        let w = walker(&mut g, 0, "Garruk, Veiled Butcher", 5);
        // Seat 1 discards two nonland cards. The others: one card only, or a land among the two.
        let shocks = [hand(&mut g, 1, "Shock"), hand(&mut g, 1, "Shock")];
        hand(&mut g, 1, "Mountain");
        let mut want = shocks.to_vec();
        if n == 4 {
            hand(&mut g, 2, "Shock");
            want.push(hand(&mut g, 3, "Mountain"));
            want.push(hand(&mut g, 3, "Shock"));
            hand(&mut g, 3, "Shock");
        }
        act(&mut g, Action::Loyalty(w, 2));
        let who = asked(&mut g, &want);
        assert_eq!(who, if n == 2 { vec![1, 1] } else { vec![1, 1, 3, 3] });
        assert_eq!(g.players[1].hand.len(), 1);
        assert_eq!(g.players[0].hand.len(), if n == 2 { 0 } else { 2 });
        if n == 4 {
            assert_eq!((g.players[2].hand.len(), g.players[3].hand.len()), (0, 1));
        }
    }
}

#[test]
fn hawkeye_adds_his_power_to_noncombat_damage_to_opponents() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let hawk = put(&mut g, 0, "Hawkeye, Young Avenger");
        let theirs = put(&mut g, q, "Colossal Dreadmaw");
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let before = life(&g);
        shoot(&mut g, 0, "Shock", Target::Player(q));
        assert_eq!(g.players[q].life, before[q] - 4);
        shoot(&mut g, 0, "Shock", obj(theirs));
        assert_eq!(g.obj(theirs).damage, 4);
        shoot(&mut g, 0, "Shock", obj(mine));
        assert_eq!(g.obj(mine).damage, 2);
        until_priority(&mut g, q);
        shoot(&mut g, q, "Shock", Target::Player(0)); // not his controller's source
        assert_eq!(g.players[0].life, before[0] - 2);
        until_priority(&mut g, 0);
        let there = g.players[q].life;
        attack(&mut g, &[(hawk, q)]);
        finish_combat(&mut g);
        assert_eq!(g.players[q].life, there - 2, "combat damage is unchanged");
    }
}

#[test]
fn hawkeyes_power_is_added_after_giselas_doubling() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, 0, "Hawkeye, Young Avenger");
        put(&mut g, 0, "Gisela, Blade of Goldnight");
        let theirs = put(&mut g, q, "Colossal Dreadmaw");
        let before = g.players[q].life;
        shoot(&mut g, 0, "Shock", Target::Player(q));
        assert_eq!(g.players[q].life, before - (2 * 2 + 2), "{n}");
        // A 10/10, so that it survives.
        g.objects[theirs.0 as usize].counters = 4;
        shoot(&mut g, 0, "Shock", obj(theirs));
        assert_eq!(g.obj(theirs).damage, 6, "{n}");
    }
}

#[test]
fn two_hawkeyes_both_add_their_power() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, 0, "Mirror Box"); // no legend rule for seat 0
        let hawks = [(); 2].map(|()| put(&mut g, 0, "Hawkeye, Young Avenger"));
        let before = g.players[q].life;
        shoot(&mut g, 0, "Shock", Target::Player(q));
        assert!(hawks.iter().all(|&h| g.obj(h).zone == Zone::Battlefield));
        let more: i32 = hawks.iter().map(|&h| power(&g, h)).sum();
        assert!(more >= 4);
        assert_eq!(g.players[q].life, before - 2 - more, "{n}");
    }
}

#[test]
fn infiltration_lens_triggers_for_each_blocker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let big = put(&mut g, 0, "Colossal Dreadmaw");
        gear(&mut g, 0, "Infiltration Lens", big);
        let blockers = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions")];
        let cards = g.players[0].hand.len();
        attack(&mut g, &[(big, q)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        for b in blockers {
            let a = Action::Block {
                blocker: b,
                attacker: big,
            };
            act(&mut g, a);
        }
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::Priority(_) | Pending::Decide(_))
        });
        // Take the first, decline the second.
        let mut n_asked = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                n_asked += 1;
                return if n_asked == 1 { Action::Yes } else { Action::No };
            }
            l[0]
        });
        assert_eq!(n_asked, 2);
        assert_eq!(g.players[0].hand.len(), cards + 2);
    }
}

/// Kaya with a Spirit she made last turn, on seat 0's turn, with 3 loyalty.
fn kaya(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let w = walker(&mut g, 0, "Kaya, Spirits' Justice", 3);
    loyal(&mut g, w, 1, first);
    let spirit = tokens(&g, 0, "Spirit")[0];
    assert_eq!(pt(&g, spirit), (1, 1));
    assert_eq!(g.colors_of(spirit), [true, false, true, false, false]);
    assert!(has(&g, spirit, Keywords::FLYING));
    turn_of(&mut g, 3 + n as u32, 0);
    g.objects[w.0 as usize].loyalty = 3;
    (g, w, spirit)
}

#[test]
fn kaya_exiles_one_creature_each_and_a_token_becomes_yours() {
    for n in [2, 4] {
        let (mut g, w, spirit) = kaya(n);
        let q = far(n);
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let spared = put(&mut g, q, "Savannah Lions");
        act(&mut g, Action::Loyalty(w, 2));
        act(&mut g, Action::Target(obj(mine)));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                offered = l.clone();
                return Action::Pick(mine);
            }
            if l.contains(&Action::Target(obj(theirs))) {
                return Action::Target(obj(theirs));
            }
            if l.contains(&Action::Target(obj(spirit))) {
                return Action::Target(obj(spirit));
            }
            no_or_first(g)
        });
        assert_eq!((g.obj(mine).zone, g.obj(theirs).zone), (Zone::Exile, Zone::Exile));
        assert_eq!(g.obj(spared).zone, Zone::Battlefield);
        assert_eq!(
            offered,
            vec![Action::Pick(mine), Action::No],
            "only your own card, once"
        );
        assert_eq!(g.def_of(spirit).name, "Colossal Dreadmaw");
        assert_eq!(pt(&g, spirit), (6, 6));
        assert!(has(&g, spirit, Keywords::FLYING) && has(&g, spirit, Keywords::TRAMPLE));
        turn_of(&mut g, 4 + n as u32, 1);
        assert_eq!(
            (g.def_of(spirit).name.as_str(), pt(&g, spirit)),
            ("Spirit", (1, 1))
        );
    }
}

#[test]
fn kaya_sees_graveyard_cards_and_you_may_decline() {
    for n in [2, 4] {
        for yes in [true, false] {
            let (mut g, _, spirit) = kaya(n);
            let q = far(n);
            let one = graveyard(&mut g, 0, "Colossal Dreadmaw");
            let two = graveyard(&mut g, 0, "Grizzly Bears");
            let shock = graveyard(&mut g, 0, "Shock");
            graveyard(&mut g, q, "Savannah Lions");
            let peace = hand(&mut g, 0, "Rest in Peace");
            cast_with(&mut g, peace, |g| {
                let l = g.legal_actions();
                if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                    assert_eq!(l, vec![Action::Pick(one), Action::Pick(two), Action::No]);
                    return if yes { Action::Pick(two) } else { Action::No };
                }
                l[0]
            });
            assert_eq!(g.obj(shock).zone, Zone::Exile);
            let name = if yes { "Grizzly Bears" } else { "Spirit" };
            assert_eq!(g.def_of(spirit).name, name);
        }
    }
}

#[test]
fn kaya_sees_what_is_exiled_along_with_her() {
    for n in [2, 4] {
        for hers_first in [true, false] {
            let mut g = multi(n);
            let rich = hand(&mut g, 0, "Strike It Rich");
            cast_with(&mut g, rich, first);
            let treasure = tokens(&g, 0, "Treasure")[0];
            let mut bears = Vec::new();
            if !hers_first {
                bears.push(put(&mut g, 0, "Grizzly Bears"));
            }
            let kaya = walker(&mut g, 0, "Kaya, Spirits' Justice", 3);
            bears.push(put(&mut g, 0, "Grizzly Bears"));
            let ugin = walker(&mut g, 0, "Ugin, the Spirit Dragon", 8);
            act(&mut g, Action::Loyalty(ugin, 1));
            // X is 4: Kaya and the Bears, not the colorless Treasure.
            let mut asks = 0;
            run(&mut g, |g| {
                if let Some(Decision::LpPbAsk { .. }) = g.decision {
                    asks += 1;
                    let mut want: Vec<Action> = bears.iter().map(|&b| Action::Pick(b)).collect();
                    want.push(Action::No);
                    assert_eq!(g.legal_actions(), want);
                }
                let pick = Action::Pick(bears[0]);
                choose(vec![Action::Amount(4), Action::Target(obj(treasure)), pick])(g)
            });
            assert_eq!(g.obj(kaya).zone, Zone::Exile, "{n}");
            assert_eq!(asks, 1, "{n}: one event, one trigger");
            assert_eq!(g.def_of(treasure).name, "Grizzly Bears", "{n}");
            assert!(has(&g, treasure, Keywords::FLYING));
        }
    }
}

#[test]
fn kaya_surveils_then_exiles_a_card_from_any_graveyard() {
    for n in [2, 4] {
        let (mut g, w, spirit) = kaya(n);
        let q = far(n);
        let theirs = graveyard(&mut g, q, "Colossal Dreadmaw");
        let mine = graveyard(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(w, 0));
        let who = asked(&mut g, &[theirs]);
        assert_eq!(who, vec![0]);
        assert_eq!(
            (g.obj(theirs).zone, g.obj(mine).zone),
            (Zone::Exile, Zone::Graveyard)
        );
        assert_eq!(g.def_of(spirit).name, "Spirit", "not a card from your graveyard");
        assert_eq!(g.obj(w).loyalty, 5);
    }
}

#[test]
fn kaya_no_longer_offers_the_cards_of_a_player_who_conceded() {
    for n in [3, 4] {
        for own in [true, false] {
            let (mut g, w, _) = kaya(n);
            for p in 0..n {
                g.players[p].graveyard.clear();
            }
            let q = far(n);
            let theirs = [
                graveyard(&mut g, q, "Colossal Dreadmaw"),
                graveyard(&mut g, q, "Savannah Lions"),
            ];
            let mine = own.then(|| graveyard(&mut g, 0, "Grizzly Bears"));
            act(&mut g, Action::Loyalty(w, 0));
            until_asked(&mut g, 0);
            assert!(can(&g, Action::Pick(theirs[0])));
            g.concede(q);
            assert_eq!(g.pending, Pending::Decide(0));
            let left = mine.map_or(Action::No, Action::Pick);
            assert_eq!(g.legal_actions(), vec![left], "{n}: {own}");
            act(&mut g, left);
            settle(&mut g);
            if let Some(c) = mine {
                assert_eq!(g.obj(c).zone, Zone::Exile);
            }
            assert!(theirs.iter().all(|&c| g.obj(c).zone == Zone::Left));
        }
    }
}

#[test]
fn koth_finds_a_mountain_and_burns_for_your_mountains() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let w = walker(&mut g, 0, "Koth, Fire of Resistance", 4);
        let mountain = on_top(&mut g, 0, "Mountain");
        loyal(&mut g, w, 0, choose(vec![Action::Pick(mountain)]));
        assert_eq!((g.obj(mountain).zone, g.obj(w).loyalty), (Zone::Hand, 6));
        turn_of(&mut g, 3 + n as u32, 0);
        let theirs = put(&mut g, q, "Colossal Dreadmaw");
        loyal(&mut g, w, 1, pick(vec![obj(theirs)]));
        assert_eq!(g.obj(theirs).damage, 5, "the Mountains of seat 0 only");
    }
}

#[test]
fn koths_emblem_shoots_for_each_of_your_mountains() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let w = walker(&mut g, 0, "Koth, Fire of Resistance", 7);
        loyal(&mut g, w, 2, first);
        assert_eq!(g.obj(w).zone, Zone::Graveyard);
        let before = life(&g);
        let land = hand(&mut g, 0, "Mountain");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].life, before[q] - 4);
        // Another land, or someone else's Mountain, does nothing.
        turn_of(&mut g, 4, 1);
        let before = life(&g);
        let land = hand(&mut g, 1, "Mountain");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(life(&g), before);
    }
}

#[test]
fn mjolnir_goes_only_to_the_worthy_and_doubles_their_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let kari = put(&mut g, 0, "Kari Zev, Skyship Raider"); // legendary and red
        let loran = put(&mut g, 0, "Loran of the Third Path"); // legendary and white
        put(&mut g, 0, "Guttersnipe"); // not legendary
        put(&mut g, 0, "Fynn, the Fangbearer"); // legendary, but green
        put(&mut g, 0, "Killmonger, Ruthless Usurper"); // legendary and red, but a Villain
        let theirs = put(&mut g, q, "Colossal Dreadmaw");
        let other = put(&mut g, q, "Colossal Dreadmaw");
        let hammer = hand(&mut g, 0, "Mjölnir, Hammer of Thor");
        cast_with(&mut g, hammer, pick(vec![obj(theirs)]));
        assert_eq!(g.obj(theirs).damage, 4);
        act(&mut g, Action::Activate(hammer, 0));
        assert_eq!(object_targets(&g), vec![kari, loran]);
        act(&mut g, Action::Target(obj(loran)));
        settle(&mut g);
        assert_eq!(holder(&g, hammer), Some(loran));
        // Noncombat damage too: Loran's 2, doubled. Guttersnipe's own 2 isn't.
        let before = g.players[q].life;
        cast_at(&mut g, 0, "Ram Through", &[loran, other]);
        assert_eq!(g.obj(other).damage, 4);
        assert_eq!(g.players[q].life, before - 2);
        let before = g.players[q].life;
        attack(&mut g, &[(loran, q)]);
        finish_combat(&mut g);
        // Loran's 2, doubled.
        assert_eq!(g.players[q].life, before - 4);
    }
}

#[test]
fn mjolnir_can_be_discarded_to_sweep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let creatures: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let big = put(&mut g, far(n), "Colossal Dreadmaw");
        let hammer = hand(&mut g, 0, "Mjölnir, Hammer of Thor");
        act(&mut g, Action::Activate(hammer, 1));
        assert_eq!(g.obj(hammer).zone, Zone::Graveyard, "discarded as a cost");
        settle(&mut g);
        for c in creatures {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
        assert_eq!(g.obj(big).damage, 2);
    }
}

#[test]
fn reyav_gives_double_strike_to_enchanted_or_equipped_attackers() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, 0, "Reyav, Master Smith");
        let armed = put(&mut g, 0, "Grizzly Bears");
        gear(&mut g, 0, "Bonesplitter", armed);
        let plain = put(&mut g, 0, "Grizzly Bears");
        let before = g.players[q].life;
        attack(&mut g, &[(armed, q), (plain, q)]);
        settle(&mut g);
        assert!(has(&g, armed, Keywords::DOUBLE_STRIKE) && !has(&g, plain, Keywords::DOUBLE_STRIKE));
        finish_combat(&mut g);
        assert_eq!(g.players[q].life, before - 4 - 4 - 2);
        turn_of(&mut g, 4, 1);
        assert!(!has(&g, armed, Keywords::DOUBLE_STRIKE));
    }
}

#[test]
fn super_soldier_serum_makes_a_legendary_soldier_who_picks_up_equipment() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Llanowar Elves");
        enchant(&mut g, 0, "Super-Soldier Serum", bear);
        assert_eq!(pt(&g, bear), (4, 4));
        assert!(has(&g, bear, Keywords::FIRST_STRIKE) && has(&g, bear, Keywords::VIGILANCE));
        assert!(g.types_of(bear).legendary && g.has_subtype(bear, "Soldier") && g.has_subtype(bear, "Bear"));
        assert!(!g.types_of(other).legendary);
        let axe = gear(&mut g, 0, "Bonesplitter", other);
        let lens = put(&mut g, 0, "Infiltration Lens");
        let left = put(&mut g, 0, "Bonesplitter");
        let theirs = put(&mut g, q, "Bonesplitter");
        attack(&mut g, &[(bear, q)]);
        assert!(!object_targets(&g).contains(&theirs));
        act(&mut g, Action::Target(obj(axe)));
        act(&mut g, Action::Target(obj(lens)));
        act(&mut g, Action::No);
        settle(&mut g);
        assert_eq!((holder(&g, axe), holder(&g, lens)), (Some(bear), Some(bear)));
        assert_eq!((holder(&g, left), holder(&g, theirs)), (None, None));
        assert!(!g.obj(bear).tapped);
    }
}

#[test]
fn super_soldier_serum_also_triggers_on_a_block() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        enchant(&mut g, 0, "Super-Soldier Serum", bear);
        let axe = put(&mut g, 0, "Bonesplitter");
        let q = far(n);
        let seats_later = if n == 2 { 1 } else { 2 };
        let lion = put(&mut g, q, "Savannah Lions");
        turn_of(&mut g, 3 + seats_later, q);
        attack(&mut g, &[(lion, 0)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
        let a = Action::Block {
            blocker: bear,
            attacker: lion,
        };
        act(&mut g, a);
        act(&mut g, Action::FinishBlocks);
        run(&mut g, pick(vec![obj(axe)]));
        assert_eq!(holder(&g, axe), Some(bear));
    }
}

#[test]
fn two_serums_on_the_same_creature_card_meet_the_legend_rule() {
    let mut g = game2();
    let one = put(&mut g, 0, "Grizzly Bears");
    let two = put(&mut g, 0, "Grizzly Bears");
    enchant(&mut g, 0, "Super-Soldier Serum", one);
    assert_eq!(g.obj(two).zone, Zone::Battlefield);
    enchant(&mut g, 0, "Super-Soldier Serum", two);
    let left = [one, two]
        .iter()
        .filter(|&&c| g.obj(c).zone == Zone::Battlefield)
        .count();
    assert_eq!(left, 1);
}

#[test]
fn tezzeret_untaps_searches_and_animates() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let w = walker(&mut g, 0, "Tezzeret the Seeker", 4);
        let rings = [put(&mut g, 0, "Sol Ring"), put(&mut g, q, "Sol Ring")];
        for r in rings {
            g.objects[r.0 as usize].tapped = true;
        }
        loyal(&mut g, w, 0, pick(vec![obj(rings[0]), obj(rings[1])]));
        assert!(rings.iter().all(|&r| !g.obj(r).tapped));
        assert_eq!(g.obj(w).loyalty, 5);
        turn_of(&mut g, 3 + n as u32, 0);
        // X is 1: a one-mana artifact, not a two-mana one.
        let vial = on_top(&mut g, 0, "Bonesplitter");
        let stone = on_top(&mut g, 0, "Mind Stone");
        act(&mut g, Action::Loyalty(w, 1));
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(stone)));
            choose(vec![Action::Amount(1), Action::Pick(vial)])(g)
        });
        assert_eq!((g.obj(vial).zone, g.obj(w).loyalty), (Zone::Battlefield, 4));
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        let robot = put(&mut g, 0, "Memnite");
        g.objects[w.0 as usize].loyalty = 6;
        loyal(&mut g, w, 2, first);
        for a in [rings[0], vial, robot] {
            assert_eq!(pt(&g, a), (5, 5));
            assert!(g.types_of(a).creature && g.types_of(a).artifact);
        }
        assert!(!g.types_of(rings[1]).creature);
        turn_of(&mut g, 4 + 2 * n as u32, 1);
        assert!(!g.types_of(rings[0]).creature);
        assert_eq!(pt(&g, robot), (1, 1));
    }
}

#[test]
fn vorpal_sword_beheads_the_player_hit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let sword = gear(&mut g, 0, "Vorpal Sword", bear);
        assert_eq!(pt(&g, bear), (4, 2));
        assert!(has(&g, bear, Keywords::DEATHTOUCH));
        act(&mut g, Action::Activate(sword, 0));
        settle(&mut g);
        attack(&mut g, &[(bear, q)]);
        let mut guard = 0;
        while g.step != Step::Main2 && !g.is_over() {
            guard += 1;
            assert!(guard < 200);
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert!(g.players[q].lost);
        assert_eq!(g.is_over(), n == 2);
        assert!((0..n).filter(|&p| p != q).all(|p| !g.players[p].lost));
    }
}

#[test]
fn vorpal_swords_gained_ability_ends_with_the_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let sword = gear(&mut g, 0, "Vorpal Sword", bear);
        act(&mut g, Action::Activate(sword, 0));
        settle(&mut g);
        turn_of(&mut g, 3 + n as u32, 0);
        let before = g.players[q].life;
        attack(&mut g, &[(bear, q)]);
        finish_combat(&mut g);
        assert_eq!(g.players[q].life, before - 4);
        assert!(!g.players[q].lost);
    }
}
