//! Cards push 4, core lane dmgdies: dying, sacrifices, cards going to and leaving graveyards, and what
//! players do. Scripts in src/scripts/w4_c_dmgdies.rs. Helpers copied from tests/w3_c_h.rs.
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// `name`, owned by `owner` and controlled by `p`.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = p;
    id
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `aura` or Equipment `name` of `p`, attached to `host`.
fn wear(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let id = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[id.0 as usize].attached_to = Some((host, zcc));
    id
}

/// Seat 0 casts Thought Scour: seat `p` mills two cards, then seat 0 draws one.
fn scour(g: &mut Game, p: usize, f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, "Thought Scour");
    act(g, Action::Cast(s));
    act(g, Action::Target(Target::Player(p)));
    run(g, f);
}

/// Pays with `victim` for ability `n` of `id`, and resolves everything.
fn feed(g: &mut Game, id: ObjId, n: usize, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::ActivateWith(id, n, victim));
    run(g, f);
}

/// Whoever has priority taps `id` for mana, by hand.
fn tap(g: &mut Game, id: ObjId) {
    let p = g.obj(id).controller;
    g.manual_mana[p] = true;
    let l = g.legal_actions();
    let a = l
        .iter()
        .find(|a| matches!(a, Action::TapForMana(x, _) if *x == id));
    act(g, *a.unwrap_or_else(|| panic!("no mana from it: {l:?}")));
    g.manual_mana[p] = false;
}

/// A planeswalker of `p` with `loyalty` (put straight in it has none).
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Passes priority until `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `attacker` of the active player attacks seat `q`, `blocker` blocks it, and combat ends.
fn fight(g: &mut Game, attacker: ObjId, q: usize, blocker: ObjId, mut f: impl FnMut(&Game) -> Action) {
    attack(g, &[(attacker, q)], &mut f);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let block = Action::Block { blocker, attacker };
        let a = match g.pending {
            Pending::DeclareBlockers(_) if can(g, block) => block,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    run(g, f);
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

#[test]
fn every_lane_w4_c_dmgdies_card_is_supported() {
    // Waiting for another lane, or for a token:
    // Skeleton Crew: [needs:token=a 2/2 black Skeleton Pirate creature token] everything else exists.
    // Genestealer Patriarch: [needs:counters] infection counters: a named counter kind of its own (lane
    // counters2). The dying trigger that reads it then goes in W4cDdWas.
    // Archangel Avacyn: [needs:other] "non-Angel creature you control dies" is lane dietrig's NotSubtype,
    // and "transform it at the beginning of the next upkeep" is lane search's next-upkeep trigger.
    for name in bolt_cards::scripts::W4_C_DMGDIES_SCRIPTED {
        supported(name);
        let mut g = game2();
        assert!(!g.w4dd.on, "no lane card yet");
        g.add_card(1, cid(name), Zone::Library);
        assert!(g.w4dd.on, "{name} turns the hooks on");
    }
}

/// Every other card in the pool, tokens included, leaves the hooks off.
#[test]
fn no_other_card_turns_the_hooks_on() {
    let set = set("CMD").unwrap();
    let mut g = game2();
    for (i, d) in set.defs.iter().enumerate() {
        if !bolt_cards::scripts::W4_C_DMGDIES_SCRIPTED.contains(&d.name.as_str()) {
            g.add_card(i % 2, i, Zone::Library);
            assert!(!g.w4dd.on, "{}", d.name);
        }
    }
}

/// The same moves with the hooks off and forced on: with no lane card they change nothing.
#[test]
fn the_hooks_change_nothing_for_existing_cards() {
    for n in [2, 4] {
        let mut games = [multi(n), multi(n)];
        games[1].w4dd.on = true;
        let mut logs = Vec::new();
        for g in &mut games {
            let mut log = Vec::new();
            let q = n - 1;
            let bear = stolen(g, q, 0, "Grizzly Bears");
            let altar = put(g, 0, "Bartolomé del Presidio");
            wear(g, 0, "Bonesplitter", bear);
            top(g, q, "Grizzly Bears");
            scour(g, q, first);
            log.push(format!("{:?} {:?}", life(g), hands(g)));
            let fodder = hand(g, 0, "Dragon Fodder");
            cast_with(g, fodder, first);
            combat(g, &[(bear, q)], first);
            log.push(format!("{:?} {:?}", life(g), hands(g)));
            feed(g, altar, 0, bear, first);
            let goblin = tokens(g, 0, "Goblin")[0];
            feed(g, altar, 0, goblin, first);
            let turn = g.turn + 1;
            turn_of(g, turn, 1);
            log.push(format!("{:?} {:?}", life(g), hands(g)));
            log.push(format!("{:?} {:?}", g.legal_actions(), g.take_events()));
            log.push(format!(
                "{:?}",
                g.objects
                    .iter()
                    .map(|o| (o.zone, o.zcc, o.counters))
                    .collect::<Vec<_>>()
            ));
            logs.push(log);
        }
        assert_eq!(logs[0], logs[1], "{n} seats");
    }
}

// ---- a permanent dies, as it last was ----

#[test]
fn gunner_conscript_makes_junk_for_what_it_wore() {
    // (an Aura, an Equipment, Junk tokens)
    for (aura, gear, junk) in [
        (false, false, 0),
        (true, false, 1),
        (false, true, 1),
        (true, true, 2),
    ] {
        let mut g = multi(4);
        let c = stolen(&mut g, 2, 0, "Gunner Conscript");
        assert_eq!((g.power(c), g.toughness(c)), (2, 2));
        if aura {
            wear(&mut g, 1, "Pacifism", c);
        }
        if gear {
            wear(&mut g, 0, "Bonesplitter", c);
        }
        let n = i32::from(aura) + i32::from(gear);
        let split = if gear { 2 } else { 0 };
        assert_eq!((g.power(c), g.toughness(c)), (2 + n + split, 2 + n));
        zap(&mut g, "Murder", c, first);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Junk").len(), junk, "for its controller");
        assert!(tokens(&g, 2, "Junk").is_empty());
    }
}

#[test]
fn thijarian_witness_exiles_what_fought_alone() {
    // Seat 3's Bears under seat 0's control attack seat 2 alone, and die.
    let mut g = multi(4);
    put(&mut g, 0, "Thijarian Witness");
    let bear = stolen(&mut g, 3, 0, "Grizzly Bears");
    attack(&mut g, &[(bear, 2)], first);
    zap(&mut g, "Murder", bear, first);
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);

    // Two attackers: neither is alone.
    let mut g = multi(4);
    put(&mut g, 0, "Thijarian Witness");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(bear, 2), (lions, 1)], first);
    zap(&mut g, "Murder", bear, first);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    // Out of combat it isn't attacking at all.
    drive(&mut g, Step::Main2, first);
    zap(&mut g, "Murder", lions, first);
    assert_eq!(zone(&g, lions), Zone::Graveyard);
    assert!(tokens(&g, 0, "Clue").is_empty());

    // A lone blocker.
    let mut g = multi(4);
    put(&mut g, 0, "Thijarian Witness");
    let big = put(&mut g, 0, "Quakestrider Ceratops");
    let blocker = put(&mut g, 2, "Grizzly Bears");
    fight(&mut g, big, 2, blocker, first);
    assert_eq!(zone(&g, blocker), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

/// CR 506.5 as the event began: an attacker and its only blocker dying together were both alone.
#[test]
fn thijarian_witness_sees_both_of_a_trade() {
    let mut g = multi(4);
    put(&mut g, 0, "Thijarian Witness");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 2, "Grizzly Bears");
    fight(&mut g, a, 2, b, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
}

#[test]
fn massacre_girl_gives_wither_and_counts_shrunk_creatures() {
    let mut g = multi(4);
    put(&mut g, 0, "Massacre Girl, Known Killer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let crab = put(&mut g, 2, "Fortress Crab");
    fight(&mut g, bear, 2, crab, first);
    assert_eq!(
        (g.obj(crab).counters, g.obj(crab).damage),
        (-2, 0),
        "wither (CR 702.80)"
    );
    assert_eq!(g.obj(bear).counters, 0, "seat 2's creatures don't have it");

    // "Use the toughness of the creature as it last existed on the battlefield." (ruling)
    let at = |g: &Game| g.players[0].hand.len();
    let mine = stolen(&mut g, 0, 2, "Savannah Lions"); // seat 0's card, seat 2's creature
    let before = at(&g);
    zap(&mut g, "Stab", mine, first);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(at(&g), before + 1, "an opponent controlled it");
    let theirs = stolen(&mut g, 2, 0, "Savannah Lions");
    zap(&mut g, "Stab", theirs, first);
    assert_eq!(at(&g), before + 1, "you controlled it");
    let healthy = put(&mut g, 2, "Savannah Lions");
    zap(&mut g, "Murder", healthy, first);
    assert_eq!(at(&g), before + 1, "its toughness was 1");
}

#[test]
fn azlask_counts_colorless_deaths_and_pumps_the_brood() {
    let mut g = multi(4);
    let azlask = put(&mut g, 0, "Azlask, the Swelling Scourge");
    let memnite = stolen(&mut g, 3, 0, "Memnite");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Memnite");
    zap(&mut g, "Murder", memnite, first);
    assert_eq!(g.grpd.experience[0], 1);
    zap(&mut g, "Murder", bear, first);
    zap(&mut g, "Murder", theirs, first);
    assert_eq!(
        g.grpd.experience[..4],
        [1, 0, 0, 0],
        "a green creature, and an opponent's"
    );

    untap_basics(&mut g);
    let invasion = hand(&mut g, 0, "Skittering Invasion");
    cast_with(&mut g, invasion, first);
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    assert_eq!(spawn.len(), 5);
    for &x in &spawn {
        g.objects[x.0 as usize].since_turn = 0;
    }
    untap_basics(&mut g);
    activate(&mut g, azlask, 0, first);
    assert_eq!((g.power(azlask), g.toughness(azlask)), (3, 3));
    assert_eq!((g.power(spawn[0]), g.toughness(spawn[0])), (1, 2));
    assert!(g.keywords(spawn[0]).has(Keywords::INDESTRUCTIBLE));
    assert!(
        !g.keywords(azlask).has(Keywords::INDESTRUCTIBLE),
        "an Eldrazi, not a Scion or Spawn"
    );
    let count = |g: &Game| (0..4).map(|p| g.permanents(p).count()).collect::<Vec<_>>();
    let before = count(&g);
    attack(&mut g, &[(spawn[0], 2)], first);
    let after = count(&g);
    assert_eq!(
        after[2],
        before[2] - 1,
        "annihilator 1 (CR 702.86), the defending player"
    );
    assert_eq!((after[1], after[3]), (before[1], before[3]));

    let mut g = multi(4);
    let azlask = stolen(&mut g, 1, 0, "Azlask, the Swelling Scourge");
    zap(&mut g, "Murder", azlask, first);
    assert_eq!(
        g.grpd.experience[..4],
        [1, 0, 0, 0],
        "its own death, for its controller"
    );
}

#[test]
fn kothophed_draws_for_what_others_own() {
    let mut g = multi(4);
    put(&mut g, 0, "Kothophed, Soul Hoarder");
    let seen = |g: &Game| (g.players[0].hand.len(), g.players[0].life);
    let (cards, life) = seen(&g);
    // "It doesn't matter who controlled the permanent when it was put into a graveyard." (ruling)
    let theirs = stolen(&mut g, 2, 0, "Grizzly Bears");
    zap(&mut g, "Murder", theirs, first);
    assert_eq!(seen(&g), (cards + 1, life - 1));
    let mine = stolen(&mut g, 0, 2, "Grizzly Bears");
    zap(&mut g, "Murder", mine, first);
    assert_eq!(seen(&g), (cards + 1, life - 1), "you own it");
    let land = named(&g, 3, "Forest")[0];
    g.move_card(land, Zone::Graveyard);
    run(&mut g, first);
    assert_eq!(seen(&g), (cards + 2, life - 2), "any permanent");
}

#[test]
fn caldaia_guardian_makes_citizens_for_the_big_and_blitzes() {
    let mut g = multi(4);
    let guardian = stolen(&mut g, 1, 0, "Caldaia Guardian");
    let small = put(&mut g, 0, "Alpine Grizzly"); // mana value 3
    let big = stolen(&mut g, 2, 0, "Fortress Crab"); // mana value 4
    let theirs = put(&mut g, 2, "Fortress Crab");
    zap(&mut g, "Murder", small, first);
    zap(&mut g, "Murder", theirs, first);
    assert!(tokens(&g, 0, "Citizen").is_empty());
    zap(&mut g, "Murder", big, first);
    assert_eq!(tokens(&g, 0, "Citizen").len(), 2);
    zap(&mut g, "Murder", guardian, first);
    assert_eq!(tokens(&g, 0, "Citizen").len(), 4, "itself, for its controller");

    let mut g = game2();
    let guardian = hand(&mut g, 0, "Caldaia Guardian");
    act(&mut g, Action::CastAlternative(guardian));
    run(&mut g, first);
    assert!(g.keywords(guardian).has(Keywords::HASTE));
    let cards = g.players[0].hand.len();
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, guardian), Zone::Graveyard, "sacrificed at the end step");
    assert_eq!(g.players[0].hand.len(), cards + 1, "and drew a card");
    assert_eq!(tokens(&g, 0, "Citizen").len(), 2);
}

#[test]
fn cryptic_pursuit_manifests_and_lets_you_cast_the_spell_underneath() {
    let mut g = multi(4);
    put(&mut g, 0, "Cryptic Pursuit");
    let lions = put(&mut g, 2, "Savannah Lions");
    let secret = top(&mut g, 0, "Divination");
    zap(&mut g, "Stab", lions, first);
    assert_eq!(
        (zone(&g, secret), g.obj(secret).face_down),
        (Zone::Battlefield, true)
    );
    assert_eq!(
        (g.power(secret), g.toughness(secret)),
        (2, 2),
        "a 2/2 (CR 701.40a)"
    );
    zap(&mut g, "Murder", secret, first); // manifests a Plains too
    assert_eq!(zone(&g, secret), Zone::Exile);
    let plains = g
        .permanents(0)
        .find(|&x| g.obj(x).face_down)
        .expect("Murder's manifest");
    untap_basics(&mut g);
    assert!(can(&g, Action::Cast(secret)));

    zap(&mut g, "Murder", plains, first);
    assert_eq!(
        zone(&g, plains),
        Zone::Graveyard,
        "neither an instant nor a sorcery"
    );
    // Face up it isn't a face-down creature.
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Murder", bear, first);
    assert_eq!(zone(&g, bear), Zone::Graveyard);

    // Until the end of your next turn.
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(secret)));
    turn_of(&mut g, 11, 0);
    assert!(!can(&g, Action::Cast(secret)));
}

#[test]
fn wave_of_rats_returns_after_a_hit() {
    let mut g = multi(4);
    let rats = stolen(&mut g, 1, 0, "Wave of Rats");
    combat(&mut g, &[(rats, 2)], first);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    zap(&mut g, "Murder", rats, first);
    assert_eq!(
        (zone(&g, rats), g.obj(rats).controller),
        (Zone::Battlefield, 1),
        "its owner's"
    );
    // It's a new object, which hasn't hit anyone.
    zap(&mut g, "Murder", rats, first);
    assert_eq!(zone(&g, rats), Zone::Graveyard);

    // Last turn's hit doesn't count.
    let mut g = game2();
    let rats = put(&mut g, 0, "Wave of Rats");
    combat(&mut g, &[(rats, 1)], first);
    turn_of(&mut g, 5, 0);
    zap(&mut g, "Murder", rats, first);
    assert_eq!(zone(&g, rats), Zone::Graveyard);
}

#[test]
fn death_tyrant_counts_your_attackers_and_their_blockers() {
    let mut g = multi(4);
    let tyrant = put(&mut g, 0, "Death Tyrant");
    let bear = stolen(&mut g, 3, 0, "Grizzly Bears");
    let blocker = put(&mut g, 2, "Grizzly Bears");
    fight(&mut g, bear, 2, blocker, first);
    assert_eq!(
        (zone(&g, bear), zone(&g, blocker)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
    let idle = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Murder", idle, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);

    zap(&mut g, "Murder", tyrant, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2, "not in combat");
    untap_basics(&mut g);
    activate(&mut g, tyrant, 0, first);
    assert_eq!(
        (zone(&g, tyrant), g.obj(tyrant).tapped),
        (Zone::Battlefield, true)
    );

    // An opponent's attacker and your own blocker don't count.
    let mut g = multi(4);
    put(&mut g, 0, "Death Tyrant");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    fight(&mut g, theirs, 0, mine, first);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert!(tokens(&g, 0, "Zombie").is_empty());
}

// ---- cards put into a graveyard ----

#[test]
fn welcome_the_dead_counts_hand_and_library() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    scour(&mut g, 0, first); // two from the library; the Scour itself came from the stack
    scour(&mut g, 2, first); // into another player's graveyard
    zap(&mut g, "Murder", bear, first); // from the battlefield
    untap_basics(&mut g);
    let before = life(&g);
    let w = hand(&mut g, 0, "Welcome the Dead");
    cast_with(&mut g, w, first);
    let druids = tokens(&g, 0, "Zombie Druid");
    assert_eq!(druids.len(), 3, "two milled and the one just discarded");
    assert!(druids.iter().all(|&d| g.obj(d).tapped));
    assert_eq!(life(&g), [before[0] - 2, before[1], before[2], before[3]]);
    untap_basics(&mut g);
    assert!(can(&g, Action::CastFlashback(w)));
    act(&mut g, Action::CastFlashback(w));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Zombie Druid").len(), 3 + 4, "and another discard");
    assert_eq!(zone(&g, w), Zone::Exile);
}

#[test]
fn fraying_sanity_doubles_the_turns_graveyard() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Murder", bear, first); // counted "even if Fraying Sanity wasn't on the battlefield"
    scour(&mut g, 2, first);
    untap_basics(&mut g);
    let curse = hand(&mut g, 0, "Fraying Sanity");
    cast_with(&mut g, curse, pick(vec![Target::Player(2)]));
    let sizes = |g: &Game| (0..4).map(|p| g.players[p].library.len()).collect::<Vec<_>>();
    let before = sizes(&g);
    drive(&mut g, Step::End, first);
    let after = sizes(&g);
    assert_eq!(after[2], before[2] - 3, "one creature and two milled cards");
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
    // Each end step, seat 1's too, and nothing went there this turn.
    turn_of(&mut g, 4, 1);
    let before = sizes(&g)[2];
    drive(&mut g, Step::End, first);
    assert_eq!(sizes(&g)[2], before);
}

#[test]
fn infesting_radroach_gives_rad_and_comes_back_for_a_mill() {
    let mut g = multi(4);
    let roach = stolen(&mut g, 1, 0, "Infesting Radroach");
    combat(&mut g, &[(roach, 2)], first);
    assert_eq!((0..4).map(|p| g.t8.rad[p].0).collect::<Vec<_>>(), [0, 0, 2, 0]);

    // In seat 0's graveyard: seat 2 mills a nonland card.
    let mut g = multi(4);
    let roach = graveyard(&mut g, 0, "Infesting Radroach");
    scour(&mut g, 2, yes_or_first); // two Plains
    assert_eq!(zone(&g, roach), Zone::Graveyard, "land cards");
    top(&mut g, 0, "Grizzly Bears");
    scour(&mut g, 0, yes_or_first);
    assert_eq!(zone(&g, roach), Zone::Graveyard, "you're not an opponent");
    top(&mut g, 2, "Grizzly Bears");
    scour(&mut g, 2, no_or_first);
    assert_eq!(zone(&g, roach), Zone::Graveyard, "you may");
    top(&mut g, 2, "Grizzly Bears");
    scour(&mut g, 2, yes_or_first);
    assert_eq!(zone(&g, roach), Zone::Hand);
}

#[test]
fn centaur_vinecrasher_counts_lands_and_comes_back() {
    let mut g = multi(4);
    let crasher = hand(&mut g, 0, "Centaur Vinecrasher");
    for p in [0, 2, 3] {
        graveyard(&mut g, p, "Forest");
    }
    graveyard(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, crasher, first);
    assert_eq!(g.obj(crasher).counters, 3);
    zap(&mut g, "Murder", crasher, first);
    assert_eq!(zone(&g, crasher), Zone::Graveyard);
    top(&mut g, 2, "Grizzly Bears");
    top(&mut g, 2, "Grizzly Bears");
    scour(&mut g, 2, yes_or_first);
    assert_eq!(zone(&g, crasher), Zone::Graveyard, "no land card");
    scour(&mut g, 2, no_or_first);
    assert_eq!(zone(&g, crasher), Zone::Graveyard, "you may pay");
    // "If Centaur Vinecrasher and a land card are put into your graveyard at the same time, ... [it]
    // will trigger." (ruling)
    let mut g = multi(4);
    top(&mut g, 0, "Forest");
    let crasher = top(&mut g, 0, "Centaur Vinecrasher");
    scour(&mut g, 0, yes_or_first);
    assert_eq!(zone(&g, crasher), Zone::Hand);
}

#[test]
fn polluted_cistern_counts_card_types_once_and_dim_oubliette_returns_a_creature() {
    let mut g = multi(4);
    let room = hand(&mut g, 0, "Polluted Cistern // Dim Oubliette");
    cast_with(&mut g, room, first);
    top(&mut g, 0, "Memnite");
    top(&mut g, 0, "Grizzly Bears");
    scour(&mut g, 0, first);
    assert_eq!(life(&g), [40, 38, 38, 38], "artifact and creature");
    scour(&mut g, 2, first);
    assert_eq!(life(&g), [40, 38, 38, 38], "another player's graveyard");
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Murder", bear, first);
    assert_eq!(life(&g), [40, 38, 38, 38], "not from the library");

    // The right door alone.
    let mut g = multi(4);
    let room = hand(&mut g, 0, "Polluted Cistern // Dim Oubliette");
    let bear = top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastOmen(room));
    run(&mut g, first);
    assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 0));
    assert_eq!(life(&g), [40; 4], "Polluted Cistern is still locked");
}

#[test]
fn undead_alchemist_mills_instead_and_raises_the_milled() {
    let mut g = multi(4);
    put(&mut g, 0, "Undead Alchemist");
    let ghoul = stolen(&mut g, 3, 0, "Diregraf Ghoul");
    let lions = put(&mut g, 0, "Savannah Lions");
    let bear = top(&mut g, 2, "Grizzly Bears");
    let size = g.players[2].library.len();
    combat(&mut g, &[(ghoul, 2), (lions, 1)], first);
    assert_eq!(life(&g), [40, 38, 40, 40], "only Zombies mill");
    assert_eq!(g.players[2].library.len(), size - 2);
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "one creature card, one Plains");
    // Your own creature cards, and creature cards from elsewhere, are left alone.
    let mine = top(&mut g, 0, "Grizzly Bears");
    scour(&mut g, 0, first);
    zap(&mut g, "Murder", lions, first);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Murder", theirs, first);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

/// "Each Undead Alchemist's ability will trigger. ... each will create another Zombie token." (rulings:
/// two Alchemists replace the damage only once.)
#[test]
fn two_undead_alchemists() {
    let mut g = multi(4);
    put(&mut g, 0, "Undead Alchemist");
    put(&mut g, 0, "Undead Alchemist");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let bear = top(&mut g, 2, "Grizzly Bears");
    let size = g.players[2].library.len();
    combat(&mut g, &[(ghoul, 2)], first);
    assert_eq!(g.players[2].library.len(), size - 2);
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
}

#[test]
fn lorcan_buys_creature_cards_and_exiles_warlocks() {
    let mut g = multi(4);
    put(&mut g, 0, "Lorcan, Warlock Collector");
    let crab = top(&mut g, 2, "Fortress Crab");
    scour(&mut g, 2, no_or_first);
    assert_eq!((zone(&g, crab), life(&g)[0]), (Zone::Graveyard, 40), "you may");
    let bear = top(&mut g, 2, "Grizzly Bears");
    scour(&mut g, 2, yes_or_first);
    assert_eq!(
        life(&g),
        [38, 40, 40, 40],
        "its mana value, once: the Plains isn't a creature card"
    );
    assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 0));
    assert!(g.has_subtype(bear, "Warlock") && g.has_subtype(bear, "Bear"));
    zap(&mut g, "Murder", bear, yes_or_first);
    assert_eq!(zone(&g, bear), Zone::Exile);
    // An opponent's Warlock dies, and is bought.
    let auntie = put(&mut g, 3, "Elder Auntie");
    zap(&mut g, "Murder", auntie, yes_or_first);
    assert_eq!(life(&g)[0], 35);
    assert_eq!(
        (zone(&g, auntie), g.obj(auntie).controller),
        (Zone::Battlefield, 0)
    );
    // Your own creature card isn't.
    let mine = stolen(&mut g, 0, 2, "Grizzly Bears");
    zap(&mut g, "Murder", mine, yes_or_first);
    assert_eq!((zone(&g, mine), life(&g)[0]), (Zone::Graveyard, 35));
    // Not without the life.
    g.players[0].life = 1;
    let bear = top(&mut g, 2, "Grizzly Bears");
    scour(&mut g, 2, yes_or_first);
    assert_eq!((zone(&g, bear), life(&g)[0]), (Zone::Graveyard, 1));
}

// ---- what players do ----

#[test]
fn astrologians_planisphere_grows_the_creature_that_wears_it() {
    let mut g = multi(4);
    let gear = cast(&mut g, "Astrologian's Planisphere", first);
    let hero = tokens(&g, 0, "Hero")[0];
    assert_eq!(g.obj(gear).attached_to.map(|a| a.0), Some(hero));
    assert!(g.has_subtype(hero, "Wizard"));
    assert_eq!(g.obj(hero).counters, 0);
    let lions = put(&mut g, 2, "Savannah Lions");
    zap(&mut g, "Stab", lions, first);
    assert_eq!(g.obj(hero).counters, 1, "a noncreature spell");
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.obj(hero).counters, 1);
    let drawn = g.draws_this_turn[0];
    assert!(drawn < 3, "{drawn} drawn before");
    cast(&mut g, "Harmonize", first);
    assert_eq!(g.obj(hero).counters, 3, "the spell, and the third card (once)");

    // The creature has the ability: worn by seat 2's creature it's about what seat 2 does.
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    wear(&mut g, 0, "Astrologian's Planisphere", theirs);
    let lions = put(&mut g, 1, "Savannah Lions");
    zap(&mut g, "Stab", lions, first);
    assert_eq!(g.obj(theirs).counters, 0);
    let lions = put(&mut g, 1, "Savannah Lions");
    let stab = hand(&mut g, 2, "Stab");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(stab));
    run(&mut g, pick(vec![obj(lions)]));
    assert_eq!(g.obj(theirs).counters, 1);
}

#[test]
fn akim_answers_the_first_tokens_each_turn() {
    let mut g = multi(4);
    let akim = stolen(&mut g, 2, 0, "Akim, the Soaring Wind");
    cast(&mut g, "Dragon Fodder", first);
    assert_eq!(
        tokens(&g, 0, "Bird").len(),
        1,
        "once for the two Goblins, and not for its own Bird"
    );
    cast(&mut g, "Dragon Fodder", first);
    assert_eq!(tokens(&g, 0, "Bird").len(), 1);
    untap_basics(&mut g);
    activate(&mut g, akim, 0, first);
    let goblin = tokens(&g, 0, "Goblin")[0];
    assert!(g.keywords(goblin).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(akim).has(Keywords::DOUBLE_STRIKE));
    // Another turn, another player: nothing. Your next turn: again.
    turn_of(&mut g, 7, 0);
    assert!(!g.keywords(goblin).has(Keywords::DOUBLE_STRIKE));
    cast(&mut g, "Dragon Fodder", first);
    assert_eq!(tokens(&g, 0, "Bird").len(), 2);
}

#[test]
fn avalanche_counts_and_punishes_opponents_artifacts() {
    let mut g = multi(4);
    let avalanche = put(&mut g, 0, "Avalanche of Sector 7");
    let mine = put(&mut g, 0, "Sol Ring");
    assert_eq!((g.power(avalanche), g.toughness(avalanche)), (0, 3));
    let ring = stolen(&mut g, 0, 2, "Sol Ring"); // seat 0's card
    let axe = put(&mut g, 2, "Bonesplitter");
    let bear = put(&mut g, 2, "Grizzly Bears");
    assert_eq!(g.power(avalanche), 2);
    tap(&mut g, mine);
    run(&mut g, first);
    assert_eq!(life(&g), [40; 4], "not an opponent");
    turn_of(&mut g, 5, 2);
    tap(&mut g, ring);
    run(&mut g, first);
    assert_eq!(
        life(&g),
        [40, 40, 39, 40],
        "a mana ability is an activated ability too (CR 605.1a)"
    );
    act(&mut g, Action::Activate(axe, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(life(&g), [40, 40, 38, 40]);
    // Lands and creatures aren't artifacts.
    let forest = named(&g, 2, "Forest")[0];
    tap(&mut g, forest);
    run(&mut g, first);
    assert_eq!(life(&g), [40, 40, 38, 40]);
}

#[test]
fn mila_feeds_your_planeswalkers_and_draws_when_targeted() {
    let mut g = multi(4);
    stolen(&mut g, 3, 0, "Mila, Crafty Companion");
    let jace = walker(&mut g, 0, "Jace Beleren", 3);
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    let other = walker(&mut g, 2, "Jace Beleren", 3);
    let loyal = |g: &Game| [jace, garruk, other].map(|w| g.obj(w).loyalty);
    let before = loyal(&g);
    let a = put(&mut g, 1, "Savannah Lions");
    let b = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlaneswalker(a, jace));
    act(&mut g, Action::AttackPlaneswalker(b, garruk));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(
        loyal(&g),
        [before[0] + 1, before[1] + 1, before[2]],
        "once, on each of yours, before damage"
    );

    // Attacking a player, or another player's planeswalker, isn't it.
    let mut g = multi(4);
    put(&mut g, 0, "Mila, Crafty Companion");
    let jace = walker(&mut g, 0, "Jace Beleren", 3);
    let loyalty = g.obj(jace).loyalty;
    let a = put(&mut g, 1, "Savannah Lions");
    turn_of(&mut g, 4, 1);
    attack(&mut g, &[(a, 0)], first);
    assert_eq!(g.obj(jace).loyalty, loyalty);

    // Targeted by an opponent: the draw comes first.
    let bear = stolen(&mut g, 2, 0, "Grizzly Bears");
    let cards = g.players[0].hand.len();
    let stab = hand(&mut g, 1, "Stab");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(stab));
    run(&mut g, |g| {
        let at = Action::Target(obj(bear));
        if can(g, at) {
            at
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    // By you: no.
    let mut g = multi(4);
    put(&mut g, 0, "Mila, Crafty Companion");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let cards = g.players[0].hand.len();
    zap(&mut g, "Stab", bear, yes_or_first);
    assert_eq!(g.players[0].hand.len(), cards);
}

/// Seat 0's Lukka, Mila's back face, with this much loyalty.
fn lukka(g: &mut Game, loyalty: i32) -> ObjId {
    let l = put(g, 0, "Mila, Crafty Companion");
    let o = &mut g.objects[l.0 as usize];
    (o.transformed, o.loyalty) = (true, loyalty);
    l
}

#[test]
fn lukka_rummages_reanimates_and_leaves_an_emblem() {
    for (card, cards) in [("Grizzly Bears", 2), ("Forest", 1)] {
        let mut g = multi(4);
        let l = lukka(&mut g, 5);
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Loyalty(l, 0));
        run(&mut g, |g| {
            if can(g, Action::Pick(c)) {
                assert!(can(g, Action::No), "you may");
                Action::Pick(c)
            } else {
                first(g)
            }
        });
        assert_eq!((zone(&g, c), g.obj(l).loyalty), (Zone::Graveyard, 6));
        assert_eq!(g.players[0].hand.len(), cards, "{card}");
    }

    let mut g = multi(4);
    let l = lukka(&mut g, 5);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(l, 1));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    turn_of(&mut g, 6, 3);
    assert_eq!(
        zone(&g, bear),
        Zone::Battlefield,
        "other players' upkeeps don't matter"
    );
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, bear), Zone::Exile);

    let mut g = multi(4);
    let l = lukka(&mut g, 7);
    act(&mut g, Action::Loyalty(l, 2));
    run(&mut g, first);
    assert_eq!(zone(&g, l), Zone::Graveyard, "no loyalty left; the emblem stays");
    cast(&mut g, "Grizzly Bears", pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [40, 40, 38, 40]);
}

// ---- whenever you sacrifice another ----

#[test]
fn prowling_geistcatcher_keeps_what_you_sacrifice() {
    let mut g = multi(4);
    let catcher = put(&mut g, 0, "Prowling Geistcatcher");
    let altar = put(&mut g, 0, "Bartolomé del Presidio");
    let bear = stolen(&mut g, 2, 0, "Grizzly Bears");
    feed(&mut g, altar, 0, bear, first);
    assert_eq!((zone(&g, bear), g.obj(catcher).counters), (Zone::Exile, 0));
    cast(&mut g, "Dragon Fodder", first);
    let goblin = tokens(&g, 0, "Goblin")[0];
    feed(&mut g, altar, 0, goblin, first);
    assert_eq!(g.obj(catcher).counters, 1, "a token");
    let ring = put(&mut g, 0, "Sol Ring");
    feed(&mut g, altar, 0, ring, first);
    assert_eq!(zone(&g, ring), Zone::Graveyard, "not a creature");
    let dead = put(&mut g, 0, "Savannah Lions");
    zap(&mut g, "Murder", dead, first);
    assert_eq!(zone(&g, dead), Zone::Graveyard, "not sacrificed");
    zap(&mut g, "Murder", catcher, first);
    assert_eq!(
        (zone(&g, bear), g.obj(bear).controller),
        (Zone::Battlefield, 0),
        "under your control"
    );
}

#[test]
fn szarel_feeds_another_creature_with_her_power() {
    let mut g = multi(4);
    let szarel = stolen(&mut g, 3, 0, "Szarel, Genesis Shepherd");
    let forest = graveyard(&mut g, 0, "Forest");
    assert!(can(&g, Action::PlayLand(forest)));
    let altar = put(&mut g, 0, "Bartolomé del Presidio");
    let ring = stolen(&mut g, 2, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, szarel, 1);
    feed(&mut g, altar, 0, ring, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 3, "her power is 3");
    cast(&mut g, "Dragon Fodder", first);
    let goblin = tokens(&g, 0, "Goblin")[0];
    feed(&mut g, altar, 0, goblin, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 3, "a token");
    // Not during another player's turn.
    let ring = put(&mut g, 0, "Sol Ring");
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    feed(&mut g, altar, 0, ring, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).counters, 3);
}

/// "If Szarel leaves the battlefield at the same time as you sacrifice one or more other nontoken
/// permanents during your turn, its last ability triggers for each of them." (ruling), and with her
/// last known power.
#[test]
fn szarel_leaving_with_the_others() {
    let mut g = multi(4);
    let szarel = put(&mut g, 0, "Szarel, Genesis Shepherd");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    // Each player sacrifices two creatures, at once.
    let barter = hand(&mut g, 0, "Barter in Blood");
    cast_with(&mut g, barter, |g| {
        let l = g.legal_actions();
        let wanted = [
            Action::Pick(szarel),
            Action::Target(obj(szarel)),
            Action::Pick(bear),
            Action::Target(obj(bear)),
            Action::Target(obj(lions)),
        ];
        wanted.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(
        (zone(&g, szarel), zone(&g, bear)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        g.obj(lions).counters,
        2,
        "for the Bears and not for herself, with power 2"
    );
}

#[test]
fn desert_warfare_brings_deserts_back() {
    let mut g = multi(4);
    let warfare = put(&mut g, 0, "Desert Warfare");
    let orb = put(&mut g, 0, "Zuran Orb");
    let theirs = stolen(&mut g, 2, 0, "Painted Bluffs");
    feed(&mut g, orb, 0, theirs, first);
    let milled = top(&mut g, 0, "Painted Bluffs");
    scour(&mut g, 0, first);
    let other = top(&mut g, 2, "Painted Bluffs");
    scour(&mut g, 2, first);
    let forest = named(&g, 0, "Forest")[0];
    feed(&mut g, orb, 0, forest, first);
    assert_eq!(
        (zone(&g, theirs), zone(&g, milled)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    // The delayed trigger doesn't need the enchantment (CR 603.7).
    g.move_card(warfare, Zone::Exile);
    turn_of(&mut g, 4, 1);
    for id in [theirs, milled] {
        assert_eq!((zone(&g, id), g.obj(id).controller), (Zone::Battlefield, 0));
    }
    assert_eq!(
        (zone(&g, other), zone(&g, forest)),
        (Zone::Graveyard, Zone::Graveyard)
    );

    // Your next end step, not another player's; and not a Desert that left the graveyard first.
    let mut g = multi(4);
    put(&mut g, 0, "Desert Warfare");
    let orb = put(&mut g, 0, "Zuran Orb");
    let (a, b) = (put(&mut g, 0, "Painted Bluffs"), put(&mut g, 0, "Painted Bluffs"));
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    feed(&mut g, orb, 0, a, first);
    priority_to(&mut g, 0);
    feed(&mut g, orb, 0, b, first);
    g.move_card(b, Zone::Exile);
    g.move_card(b, Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    turn_of(&mut g, 8, 1);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn desert_warfare_raises_warriors() {
    for (deserts, warriors) in [(4, 0), (5, 5), (6, 6)] {
        let mut g = multi(4);
        put(&mut g, 0, "Desert Warfare");
        for i in 0..deserts {
            stolen(&mut g, i % 2, 0, "Painted Bluffs");
        }
        drive(&mut g, Step::BeginCombat, first);
        let made = tokens(&g, 0, "Sand Warrior");
        assert_eq!(made.len(), warriors, "{deserts} Deserts");
        assert!(made.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
        turn_of(&mut g, 4, 1);
        assert!(
            made.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)),
            "for good"
        );
    }
}

#[test]
fn bag_of_devouring_eats_and_returns() {
    let mut g = multi(4);
    let bag = stolen(&mut g, 3, 0, "Bag of Devouring");
    let altar = put(&mut g, 0, "Bartolomé del Presidio");
    let bear = stolen(&mut g, 2, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let cards = g.players[0].hand.len();
    feed(&mut g, bag, 0, ring, first);
    assert_eq!(zone(&g, ring), Zone::Exile);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    feed(&mut g, altar, 0, bear, first);
    assert_eq!(zone(&g, bear), Zone::Exile);
    // Not a card of this Bag's.
    let elsewhere = g.add_card(0, cid("Forest"), Zone::Exile);
    g.objects[bag.0 as usize].tapped = false;
    untap_basics(&mut g);
    act(&mut g, Action::Activate(bag, 1));
    assert_eq!(zone(&g, bag), Zone::Graveyard);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered.extend(l.iter().copied().filter(|a| matches!(a, Action::Pick(_))));
        assert!(!offered.is_empty() && l.contains(&Action::No), "up to X");
        l[0]
    });
    assert!(offered.contains(&Action::Pick(ring)) && offered.contains(&Action::Pick(bear)));
    assert!(!offered.contains(&Action::Pick(elsewhere)));
    // X is at least 1; with a 1 only the first comes back.
    assert!([ring, bear].iter().any(|&c| zone(&g, c) == Zone::Hand));
    assert!(
        g.players[2].hand.contains(&bear) || zone(&g, bear) == Zone::Exile,
        "its owner's hand"
    );
}

// ---- one or more cards leave your graveyard ----

#[test]
fn cyan_grows_once_for_an_exiled_graveyard() {
    let mut g = multi(4);
    let cyan = stolen(&mut g, 1, 0, "Cyan, Vengeful Samurai");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 2, "Grizzly Bears");
    }
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(cyan).counters, 0, "another player's graveyard");
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert!(g.players[0]
        .graveyard
        .iter()
        .all(|&c| !g.def_of(c).types.creature));
    assert_eq!(g.obj(cyan).counters, 1, "once for the three");
    let forest = graveyard(&mut g, 0, "Forest");
    let regrowth = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, regrowth, pick(vec![obj(forest)]));
    assert_eq!(
        (zone(&g, forest), g.obj(cyan).counters),
        (Zone::Hand, 1),
        "not a creature card"
    );
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let raise = hand(&mut g, 0, "Raise Dead");
    cast_with(&mut g, raise, pick(vec![obj(bear)]));
    assert_eq!(g.obj(cyan).counters, 2);
}

/// Cyan herself returned from the graveyard wasn't on the battlefield to see it (CR 603.10a), and she
/// costs {1} less for each creature card there.
#[test]
fn cyan_does_not_see_herself_return_and_costs_less() {
    let mut g = multi(4);
    let cyan = graveyard(&mut g, 0, "Cyan, Vengeful Samurai");
    let reanimate = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, reanimate, pick(vec![obj(cyan)]));
    assert_eq!((zone(&g, cyan), g.obj(cyan).counters), (Zone::Battlefield, 0));

    let mut g = game_with(2, 1); // five lands
    let cyan = hand(&mut g, 0, "Cyan, Vengeful Samurai");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Cast(cyan)), "six mana");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert!(can(&g, Action::Cast(cyan)));
}

#[test]
fn imotekh_raises_warriors_for_artifact_cards() {
    let mut g = multi(4);
    let imotekh = stolen(&mut g, 2, 0, "Imotekh the Stormlord");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Memnite");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let raise = hand(&mut g, 0, "Raise Dead");
    cast_with(&mut g, raise, pick(vec![obj(bear)]));
    assert!(tokens(&g, 0, "Necron Warrior").is_empty());
    let crypt = put(&mut g, 3, "Tormod's Crypt"); // an opponent exiles it
    priority_to(&mut g, 3);
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    let made = tokens(&g, 0, "Necron Warrior");
    assert_eq!(made.len(), 2, "once for two artifact cards");
    let mut offered = Vec::new();
    drive(&mut g, Step::BeginCombat, |g| {
        offered = object_targets(g);
        Action::Target(obj(made[0]))
    });
    assert!(!offered.contains(&imotekh), "another");
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (4, 4));
    assert!(g.keywords(made[0]).has(Keywords::MENACE));
}

#[test]
fn syrix_burns_at_each_end_step_after_a_creature_card_left() {
    let mut g = multi(4);
    let syrix = stolen(&mut g, 1, 0, "Syrix, Carrier of the Flame");
    let to_two = |g: &Game| {
        let p = Action::Target(Target::Player(2));
        if can(g, p) {
            p
        } else {
            first(g)
        }
    };
    turn_with(&mut g, 4, 1, to_two);
    assert_eq!(life(&g), [40; 4], "no creature card left");
    // Seat 1's turn, but seat 0's graveyard.
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    g.move_card(bear, Zone::Exile);
    drive(&mut g, Step::End, to_two);
    assert_eq!(life(&g), [40, 40, 37, 40]);
    turn_with(&mut g, 6, 3, to_two);
    assert_eq!(life(&g), [40, 40, 37, 40], "only that turn");
    assert_eq!(zone(&g, syrix), Zone::Battlefield);
}

#[test]
fn syrix_can_be_cast_when_another_phoenix_dies() {
    let mut g = multi(4);
    let syrix = graveyard(&mut g, 0, "Syrix, Carrier of the Flame");
    let phoenix = stolen(&mut g, 3, 0, "Otharri, Suns' Glory");
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Murder", bear, yes_or_first);
    assert_eq!(zone(&g, syrix), Zone::Graveyard, "not a Phoenix");
    untap_basics(&mut g);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(phoenix)));
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no chance to cast it: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(zone(&g, phoenix), Zone::Graveyard);
    assert!(can(&g, Action::PassPriority), "you may");
    let l = g.legal_actions();
    let way = l.iter().find(|a| {
        matches!(**a, Action::Cast(x) | Action::CastFromGraveyard(x) | Action::CastFromGraveyardAs(x, _) if x == syrix)
    });
    act(&mut g, *way.unwrap_or_else(|| panic!("{l:?}")));
    run(&mut g, first);
    assert_eq!((zone(&g, syrix), g.obj(syrix).controller), (Zone::Battlefield, 0));

    // It must be in the graveyard already.
    let other = put(&mut g, 0, "Otharri, Suns' Glory");
    let day = hand(&mut g, 0, "Day of Judgment");
    untap_basics(&mut g);
    cast_with(&mut g, day, yes_or_first);
    assert_eq!(
        (zone(&g, syrix), zone(&g, other)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

// ---- melded permanents, and copies ----

/// Seat 0's Gisela and Bruna meld at the end of turn 3; then on to seat 0's next first main phase.
/// Brisela, and both cards.
fn brisela(g: &mut Game) -> (ObjId, [ObjId; 2]) {
    let cards = [
        put(g, 0, "Gisela, the Broken Blade"),
        put(g, 0, "Bruna, the Fading Light"),
    ];
    let next = 3 + g.n_players() as u32;
    turn_of(g, next, 0);
    let b = named(g, 0, "Brisela, Voice of Nightmares");
    assert_eq!(b.len(), 1, "melded");
    (b[0], cards)
}

/// Both cards of a melded permanent are themselves again, in graveyards.
fn split_and_dead(g: &Game, cards: [ObjId; 2]) {
    for (c, name) in cards
        .into_iter()
        .zip(["Gisela, the Broken Blade", "Bruna, the Fading Light"])
    {
        assert_eq!((zone(g, c), g.def_of(c).name.as_str()), (Zone::Graveyard, name));
    }
}

/// Mirrorform: each nonland permanent of seat 0 becomes a copy of `of`.
fn mirrorform(g: &mut Game, of: ObjId) {
    cast(g, "Mirrorform", pick(vec![obj(of)]));
}

/// Brisela's mana value is her two cards' together, 11 (CR 202.3c).
#[test]
fn a_melded_permanent_has_both_mana_values() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Caldaia Guardian");
        let (b, cards) = brisela(&mut g);
        zap(&mut g, "Murder", b, first);
        split_and_dead(&g, cards);
        assert_eq!(tokens(&g, 0, "Citizen").len(), 2, "{n} seats");
    }
}

/// A melded permanent that is a copy too: its own dying triggers once, and once more with Teysa.
#[test]
fn a_melded_copy_sees_its_own_death() {
    for n in [2, 4] {
        for teysa in [false, true] {
            let mut g = multi(n);
            let guardian = put(&mut g, n - 1, "Caldaia Guardian");
            let (b, cards) = brisela(&mut g);
            mirrorform(&mut g, guardian);
            assert_eq!(g.def_of(b).name, "Caldaia Guardian");
            if teysa {
                put(&mut g, 0, "Teysa Karlov");
            }
            zap(&mut g, "Murder", b, first);
            split_and_dead(&g, cards);
            let citizens = if teysa { 4 } else { 2 };
            assert_eq!(
                tokens(&g, 0, "Citizen").len(),
                citizens,
                "{n} seats, Teysa: {teysa}"
            );
            assert!(tokens(&g, n - 1, "Citizen").is_empty());
        }
    }
}

/// Everything dies at once: triggers a melded copy has waiting, for what the engine moved before it,
/// survive its own leaving, each once. Its own death is no "owned by another player".
#[test]
fn a_melded_copy_and_others_die_together() {
    for (n, copy_first) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(n);
        let q = n - 1;
        if !copy_first {
            put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Grizzly Bears");
        }
        let hoarder = put(&mut g, q, "Kothophed, Soul Hoarder");
        let (b, cards) = brisela(&mut g);
        if copy_first {
            put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Grizzly Bears");
        }
        mirrorform(&mut g, hoarder);
        assert_eq!(g.def_of(b).name, "Kothophed, Soul Hoarder");
        untap_basics(&mut g);
        let day = hand(&mut g, 0, "Day of Judgment");
        let (cards_before, life_before) = (g.players[0].hand.len(), g.players[0].life);
        cast_with(&mut g, day, first);
        split_and_dead(&g, cards);
        assert_eq!(
            g.players[0].hand.len(),
            cards_before - 1 + 3,
            "one for each, {n} seats, before the Bears: {copy_first}"
        );
        assert_eq!(g.players[0].life, life_before - 3);
    }
}

/// The same with the trigger printed on the melded card: its number is then its place there. No
/// melded card of the pool has one of this lane's, so Brisela gets Kothophed's here.
#[test]
fn a_trigger_printed_on_the_melded_card() {
    for (n, first_to_go) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(n);
        let q = n - 1;
        let printed = g.defs[cid("Kothophed, Soul Hoarder")].triggers.clone();
        std::sync::Arc::make_mut(&mut g.defs)[cid("Brisela, Voice of Nightmares")].triggers = printed;
        if !first_to_go {
            put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Grizzly Bears");
        }
        let (_, cards) = brisela(&mut g);
        if first_to_go {
            put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Grizzly Bears");
        }
        assert!(g.w4dd.on, "her definition turns the lane on as she melds");
        untap_basics(&mut g);
        let day = hand(&mut g, 0, "Day of Judgment");
        let before = g.players[0].hand.len();
        cast_with(&mut g, day, first);
        split_and_dead(&g, cards);
        assert_eq!(
            g.players[0].hand.len(),
            before - 1 + 2,
            "{n} seats, she goes first: {first_to_go}"
        );
    }
}

/// A plain copy's waiting triggers aren't repeated as it leaves: Teysa doubles each death's trigger
/// once.
#[test]
fn a_copys_waiting_triggers_are_not_doubled_again() {
    for (n, copy_first) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(n);
        let q = n - 1;
        let early = copy_first.then(|| put(&mut g, 0, "Savannah Lions"));
        put(&mut g, q, "Grizzly Bears");
        let hoarder = put(&mut g, q, "Kothophed, Soul Hoarder");
        let copy = early.unwrap_or_else(|| put(&mut g, 0, "Savannah Lions"));
        mirrorform(&mut g, hoarder);
        assert_eq!(g.def_of(copy).name, "Kothophed, Soul Hoarder");
        put(&mut g, 0, "Teysa Karlov");
        untap_basics(&mut g);
        let day = hand(&mut g, 0, "Day of Judgment");
        let before = g.players[0].hand.len();
        cast_with(&mut g, day, first);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(
            g.players[0].hand.len(),
            before - 1 + 2 * 2,
            "{n} seats, the copy goes first: {copy_first}"
        );
    }
}

// ---- leaving at the same time (CR 603.10a, 704.3) ----

/// How everything on the table dies at once.
#[derive(Clone, Copy, Debug)]
enum Wipe {
    /// Day of Judgment: one instruction, in the engine's battlefield order.
    Destroy,
    /// Languish: state-based actions, in the order the cards were added.
    StateBased,
}

const WIPES: [Wipe; 2] = [Wipe::Destroy, Wipe::StateBased];

/// Every creature dies at once; what triggers is answered with `f`.
fn wipe(g: &mut Game, how: Wipe, f: impl FnMut(&Game) -> Action) {
    let name = match how {
        Wipe::Destroy => "Day of Judgment",
        Wipe::StateBased => {
            for p in 0..g.n_players() {
                for c in g.permanents(p).collect::<Vec<_>>() {
                    if g.types_of(c).creature {
                        g.objects[c.0 as usize].damage = g.toughness(c) - 1; // -4/-4 is enough for any
                    }
                }
            }
            "Languish"
        }
    };
    untap_basics(g);
    let s = hand(g, 0, name);
    cast_with(g, s, f);
}

/// The names in each order in which another one goes first.
fn rotations<const N: usize>(names: [&'static str; N]) -> Vec<[&'static str; N]> {
    (0..N)
        .map(|k| {
            let mut r = names;
            r.rotate_left(k);
            r
        })
        .collect()
}

/// Counts how often a yes-or-no question comes up, and says no.
fn count_asks(asked: &mut usize) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if can(g, Action::Yes) {
            *asked += 1;
        }
        no_or_first(g)
    }
}

/// Azlask counts his own death and all the others, wherever he is in the order: first, last, or
/// between.
#[test]
fn azlask_counts_everything_that_dies_with_him() {
    for n in [2, 4] {
        for how in WIPES {
            for at in 0..4 {
                let mut g = multi(n);
                for k in 0..4 {
                    if k == at {
                        stolen(&mut g, n - 1, 0, "Azlask, the Swelling Scourge");
                    } else {
                        put(&mut g, 0, "Memnite");
                    }
                }
                wipe(&mut g, how, first);
                assert!(named(&g, 0, "Memnite").is_empty());
                assert_eq!(g.grpd.experience[0], 4, "{n} seats, {how:?}, he is number {at}");
                assert_eq!(g.grpd.experience[n - 1], 0, "for his controller, not his owner");
            }
        }
    }
}

#[test]
fn caldaia_guardian_and_kothophed_see_what_dies_with_them() {
    for n in [2, 4] {
        let q = n - 1;
        for how in WIPES {
            for at in 0..3 {
                let mut g = multi(n);
                for k in 0..3 {
                    let name = if k == at {
                        "Caldaia Guardian"
                    } else {
                        "Fortress Crab"
                    };
                    put(&mut g, 0, name);
                }
                wipe(&mut g, how, first);
                assert_eq!(
                    tokens(&g, 0, "Citizen").len(),
                    6,
                    "{n} seats, {how:?}, number {at}"
                );

                let mut g = multi(n);
                for k in 0..3 {
                    if k == at {
                        put(&mut g, 0, "Kothophed, Soul Hoarder");
                    } else {
                        put(&mut g, q, "Grizzly Bears");
                    }
                }
                let (cards, life) = (g.players[0].hand.len(), g.players[0].life);
                wipe(&mut g, how, first);
                assert_eq!(
                    (g.players[0].hand.len(), g.players[0].life),
                    (cards + 2, life - 2),
                    "{n} seats, {how:?}, number {at}"
                );
            }
        }
    }
}

/// Only -4/-4 makes a toughness less than 1.
#[test]
fn massacre_girl_sees_what_shrinks_with_her() {
    for n in [2, 4] {
        for at in 0..3 {
            let mut g = multi(n);
            for k in 0..3 {
                if k == at {
                    put(&mut g, 0, "Massacre Girl, Known Killer");
                } else {
                    put(&mut g, n - 1, "Grizzly Bears");
                }
            }
            let cards = g.players[0].hand.len();
            wipe(&mut g, Wipe::StateBased, first);
            assert!(named(&g, 0, "Massacre Girl, Known Killer").is_empty());
            assert_eq!(g.players[0].hand.len(), cards + 2, "{n} seats, number {at}");
        }
    }
}

/// `attacker` attacks seat `q`, all of `blockers` block it, and combat ends.
fn gang_up(g: &mut Game, attacker: ObjId, q: usize, blockers: &[ObjId]) {
    attack(g, &[(attacker, q)], first);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let blocks = blockers
            .iter()
            .map(|&blocker| Action::Block { blocker, attacker });
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                let mut blocks = blocks;
                blocks.find(|&b| can(g, b)).unwrap_or(Action::FinishBlocks)
            }
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    run(g, first);
}

/// The two that watch combat die in it, with what they fight.
#[test]
fn death_tyrant_and_thijarian_witness_die_fighting() {
    for n in [2, 4] {
        let q = n - 1;
        for at in 0..3 {
            let mut g = multi(n);
            let mut tyrant = None;
            let mut bears = Vec::new();
            for k in 0..3 {
                if k == at {
                    tyrant = Some(put(&mut g, 0, "Death Tyrant"));
                } else {
                    bears.push(put(&mut g, q, "Grizzly Bears"));
                }
            }
            let tyrant = tyrant.unwrap();
            g.objects[tyrant.0 as usize].damage = 4; // of 6; menace takes two blockers
            gang_up(&mut g, tyrant, q, &bears);
            assert_eq!(zone(&g, tyrant), Zone::Graveyard);
            let dead = bears.iter().filter(|&&b| zone(&g, b) == Zone::Graveyard).count();
            assert!(dead > 0);
            assert_eq!(
                tokens(&g, 0, "Zombie").len(),
                1 + dead,
                "itself and each dead blocker, {n} seats, number {at}"
            );
        }
        for witness_first in [true, false] {
            let mut g = multi(n);
            let early = witness_first.then(|| put(&mut g, 0, "Thijarian Witness"));
            let bear = put(&mut g, q, "Grizzly Bears");
            let witness = early.unwrap_or_else(|| put(&mut g, 0, "Thijarian Witness"));
            plus(&mut g, witness, 2); // 2/6
            g.objects[witness.0 as usize].damage = 4;
            gang_up(&mut g, witness, q, &[bear]);
            assert_eq!(
                (zone(&g, witness), zone(&g, bear)),
                (Zone::Graveyard, Zone::Exile),
                "{n} seats, the Witness first: {witness_first}"
            );
            assert_eq!(tokens(&g, 0, "Clue").len(), 1);
        }
    }
}

/// "If a creature dying at the same time as Teysa (including Teysa itself dying) causes a triggered
/// ability of a permanent you control to trigger, that ability triggers an additional time." (ruling;
/// Gandalf the White has the same one, for legendary permanents and artifacts.) Once each, in any order.
#[test]
fn what_repeats_triggers_dies_with_azlask() {
    for n in [2, 4] {
        for how in WIPES {
            for names in rotations([
                "Azlask, the Swelling Scourge",
                "Memnite",
                "Teysa Karlov",
                "Memnite",
            ]) {
                let mut g = multi(n);
                for name in names {
                    put(&mut g, 0, name);
                }
                wipe(&mut g, how, first);
                assert_eq!(g.grpd.experience[0], 6, "{n} seats, {how:?}, {names:?}");
            }
            for names in rotations(["Azlask, the Swelling Scourge", "Gandalf the White", "Memnite"]) {
                let mut g = multi(n);
                for name in names {
                    put(&mut g, 0, name);
                }
                wipe(&mut g, how, first);
                assert_eq!(g.grpd.experience[0], 4, "{n} seats, {how:?}, {names:?}");
            }
            // An opponent's Teysa does nothing for him.
            let mut g = multi(n);
            put(&mut g, n - 1, "Teysa Karlov");
            put(&mut g, 0, "Azlask, the Swelling Scourge");
            put(&mut g, 0, "Memnite");
            wipe(&mut g, how, first);
            assert_eq!(g.grpd.experience[0], 2);
            // The Masamune, on Azlask, stays behind.
            for azlask_first in [true, false] {
                let mut g = multi(n);
                if !azlask_first {
                    put(&mut g, 0, "Memnite");
                }
                let azlask = put(&mut g, 0, "Azlask, the Swelling Scourge");
                if azlask_first {
                    put(&mut g, 0, "Memnite");
                }
                wear(&mut g, 0, "The Masamune", azlask);
                wipe(&mut g, how, first);
                assert_eq!(
                    g.grpd.experience[0], 4,
                    "{n} seats, {how:?}, he goes first: {azlask_first}"
                );
            }
        }
    }
}

/// "A creature [...] dying at the same time as Hushbringer (including Hushbringer itself [...]) won't
/// cause abilities to trigger." (ruling)
#[test]
fn hushbringer_silences_the_dying() {
    for n in [2, 4] {
        for how in WIPES {
            for names in rotations(["Azlask, the Swelling Scourge", "Memnite", "Hushbringer"]) {
                let mut g = multi(n);
                for name in names {
                    let p = if name == "Hushbringer" { n - 1 } else { 0 };
                    put(&mut g, p, name);
                }
                wipe(&mut g, how, first);
                assert_eq!(g.grpd.experience[0], 0, "{n} seats, {how:?}, {names:?}");
            }
        }
        let mut g = multi(n);
        put(&mut g, 0, "Azlask, the Swelling Scourge");
        let hush = put(&mut g, n - 1, "Hushbringer");
        let memnites = [put(&mut g, 0, "Memnite"), put(&mut g, 0, "Memnite")];
        zap(&mut g, "Murder", memnites[0], first);
        assert_eq!(g.grpd.experience[0], 0);
        zap(&mut g, "Murder", hush, first);
        zap(&mut g, "Murder", memnites[1], first);
        assert_eq!(g.grpd.experience[0], 1, "she is gone");
    }
}

/// Lorcan exiles the Warlocks that die with him, whichever the engine moves first.
#[test]
fn lorcan_exiles_the_warlocks_that_die_with_him() {
    for n in [2, 4] {
        let q = n - 1;
        for how in WIPES {
            for at in 0..3 {
                let mut g = multi(n);
                let mut warlocks = Vec::new();
                let mut lorcan = None;
                for k in 0..3 {
                    if k == at {
                        lorcan = Some(put(&mut g, 0, "Lorcan, Warlock Collector"));
                    } else {
                        warlocks.push(stolen(&mut g, q, 0, "Elder Auntie"));
                    }
                }
                let theirs = put(&mut g, q, "Elder Auntie");
                wipe(&mut g, how, no_or_first);
                for w in warlocks {
                    assert_eq!(zone(&g, w), Zone::Exile, "{n} seats, {how:?}, he is number {at}");
                }
                assert_eq!(zone(&g, theirs), Zone::Graveyard, "you didn't control it");
                assert_eq!(zone(&g, lorcan.unwrap()), Zone::Graveyard, "a Devil");
            }
        }
    }
}

/// Lorcan's trigger is one of "from anywhere", and a creature dying can cause it: Teysa Karlov's and
/// Hushbringer's rulings.
#[test]
fn lorcan_with_teysa_and_hushbringer() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let lorcan = put(&mut g, 0, "Lorcan, Warlock Collector");
        let teysa = put(&mut g, 0, "Teysa Karlov");
        let bear = put(&mut g, q, "Grizzly Bears");
        let mut asked = 0;
        zap(&mut g, "Murder", bear, count_asks(&mut asked));
        assert_eq!(asked, 2, "{n} seats, with Teysa");
        top(&mut g, q, "Grizzly Bears");
        let mut asked = 0;
        scour(&mut g, q, count_asks(&mut asked));
        assert_eq!(asked, 1, "nothing died");
        // She dies together with the creature.
        g.objects[lorcan.0 as usize].granted = Keywords::INDESTRUCTIBLE;
        put(&mut g, q, "Grizzly Bears");
        let mut asked = 0;
        wipe(&mut g, Wipe::Destroy, count_asks(&mut asked));
        assert_eq!(
            (zone(&g, teysa), zone(&g, lorcan)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(asked, 2, "{n} seats, Teysa left at the same time");

        for hush_first in [true, false] {
            let mut g = multi(n);
            let lorcan = put(&mut g, 0, "Lorcan, Warlock Collector");
            g.objects[lorcan.0 as usize].granted = Keywords::INDESTRUCTIBLE;
            if hush_first {
                put(&mut g, 0, "Hushbringer");
            }
            let bear = put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Savannah Lions");
            if !hush_first {
                put(&mut g, 0, "Hushbringer");
            }
            let mut asked = 0;
            zap(&mut g, "Murder", bear, count_asks(&mut asked));
            assert_eq!(
                (zone(&g, bear), asked),
                (Zone::Graveyard, 0),
                "{n} seats, she is there"
            );
            top(&mut g, q, "Grizzly Bears");
            let mut asked = 0;
            scour(&mut g, q, count_asks(&mut asked));
            assert_eq!(asked, 1, "milled, not dying");
            let mut asked = 0;
            wipe(&mut g, Wipe::Destroy, count_asks(&mut asked));
            assert_eq!(asked, 1, "{n} seats, she left at the same time");
        }
    }
}

/// A land creature that dies is a land card put into a graveyard, unless Hushbringer is there.
#[test]
fn centaur_vinecrasher_with_hushbringer() {
    for n in [2, 4] {
        for hush in [false, true] {
            let mut g = multi(n);
            let crasher = graveyard(&mut g, 0, "Centaur Vinecrasher");
            let arbor = put(&mut g, n - 1, "Dryad Arbor");
            if hush {
                put(&mut g, n - 1, "Hushbringer");
            }
            zap(&mut g, "Murder", arbor, yes_or_first);
            assert_eq!(zone(&g, arbor), Zone::Graveyard);
            let there = if hush { Zone::Graveyard } else { Zone::Hand };
            assert_eq!(zone(&g, crasher), there, "{n} seats, Hushbringer: {hush}");
        }
    }
}

/// A commander died whether its owner leaves it in the graveyard for now, or the engine puts it into
/// the command zone at once (CR 903.9a), and what repeats triggers repeats these.
#[test]
fn a_commander_dies() {
    for n in [2, 4] {
        for choice in [false, true] {
            for (helper, citizens) in [
                ("", 2),
                ("Teysa Karlov", 4),
                ("The Masamune", 4),
                ("Hushbringer", 0),
            ] {
                let mut g = multi(n);
                g.commander_choice = choice;
                let guardian = put(&mut g, 0, "Caldaia Guardian");
                g.commanders[0] = Some(guardian);
                match helper {
                    "" => {}
                    "The Masamune" => {
                        wear(&mut g, 0, helper, guardian);
                    }
                    _ => {
                        put(&mut g, 0, helper);
                    }
                }
                zap(&mut g, "Murder", guardian, first);
                assert_ne!(zone(&g, guardian), Zone::Battlefield);
                if !choice {
                    assert_eq!(zone(&g, guardian), Zone::Command);
                }
                assert_eq!(
                    tokens(&g, 0, "Citizen").len(),
                    citizens,
                    "{n} seats, the owner chooses: {choice}, {helper:?}"
                );
            }
        }
    }
}

// ---- what the review of the lane found ----

/// Mana abilities of artifacts that an automatic payment uses are activated too: a Signet, and one that
/// works once each turn without being tapped.
#[test]
fn avalanche_sees_artifacts_that_pay_automatically() {
    for n in [2, 4] {
        let q = n - 1;
        for name in ["Azorius Signet", "Barrels of Blasting Jelly"] {
            let mut g = game_with(n, 1);
            put(&mut g, 0, "Avalanche of Sector 7");
            put(&mut g, q, name);
            turn_of(&mut g, 3 + q as u32, q);
            let plains = named(&g, q, "Plains")[0];
            g.objects[plains.0 as usize].tapped = true;
            let lions = hand(&mut g, q, "Savannah Lions");
            let before = life(&g);
            act(&mut g, Action::Cast(lions));
            run(&mut g, first);
            assert_eq!(zone(&g, lions), Zone::Battlefield, "{name} made the white mana");
            let after = life(&g);
            assert_eq!(after[q], before[q] - 1, "{n} seats, {name}");
            assert_eq!(after[0], before[0]);
        }
    }
}

/// "Equipped creature has '{T}: ...'" is the creature's ability, whatever the Equipment is.
#[test]
fn avalanche_looks_at_the_creature_that_has_the_ability() {
    for n in [2, 4] {
        let q = n - 1;
        for (wearer, damage) in [("Grizzly Bears", 0), ("Memnite", 1)] {
            let mut g = multi(n);
            put(&mut g, 0, "Avalanche of Sector 7");
            let host = put(&mut g, q, wearer);
            let bow = wear(&mut g, q, "Viridian Longbow", host);
            turn_of(&mut g, 3 + q as u32, q);
            let before = life(&g);
            act(&mut g, Action::Activate(bow, 0));
            run(&mut g, pick(vec![Target::Player(0)]));
            let after = life(&g);
            assert_eq!(after[0], before[0] - 1, "the Longbow's own damage");
            assert_eq!(after[q], before[q] - damage, "{n} seats, on {wearer}");
        }
    }
}

/// Kindred is a card type (CR 205.2a).
#[test]
fn polluted_cistern_counts_kindred() {
    for n in [2, 4] {
        let mut g = multi(n);
        let room = hand(&mut g, 0, "Polluted Cistern // Dim Oubliette");
        cast_with(&mut g, room, first);
        top(&mut g, 0, "All Is Dust");
        top(&mut g, 0, "All Is Dust");
        scour(&mut g, 0, first);
        for p in 1..n {
            assert_eq!(g.players[p].life, 38, "kindred and sorcery, {n} seats");
        }
    }
}

/// Escape: the card goes to the stack (CR 601.2a), and only then do the others leave to pay for it (CR
/// 601.2h).
#[test]
fn cyan_grows_twice_for_an_escape() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cyan = put(&mut g, 0, "Cyan, Vengeful Samurai");
        let uro = graveyard(&mut g, 0, "Uro, Titan of Nature's Wrath");
        let bears = [0; 5].map(|_| graveyard(&mut g, 0, "Grizzly Bears"));
        act(&mut g, Action::CastAlternative(uro));
        run(&mut g, first);
        assert_eq!(zone(&g, uro), Zone::Battlefield);
        assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Exile));
        assert_eq!(g.obj(cyan).counters, 2, "{n} seats");
    }
}

/// CR 713.8c: both cards are exiled, and both return.
#[test]
fn prowling_geistcatcher_keeps_both_melded_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (b, cards) = brisela(&mut g);
        let catcher = put(&mut g, 0, "Prowling Geistcatcher");
        let altar = put(&mut g, 0, "Bartolomé del Presidio");
        feed(&mut g, altar, 0, b, first);
        assert_eq!(cards.map(|c| zone(&g, c)), [Zone::Exile; 2], "{n} seats");
        zap(&mut g, "Murder", catcher, first);
        assert_eq!(cards.map(|c| zone(&g, c)), [Zone::Battlefield; 2], "{n} seats");
        assert_eq!(cards.map(|c| g.obj(c).controller), [0; 2]);
    }
}

/// CR 719.3b: a prototyped permanent has only the smaller mana cost.
#[test]
fn caldaia_guardian_reads_the_prototype_cost() {
    for n in [2, 4] {
        for prototype in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Caldaia Guardian");
            let golem = if prototype {
                let c = hand(&mut g, 0, "Cradle Clearcutter");
                act(&mut g, Action::CastAlternative(c));
                run(&mut g, first);
                assert_eq!((g.power(c), g.toughness(c)), (1, 3));
                c
            } else {
                put(&mut g, 0, "Cradle Clearcutter")
            };
            zap(&mut g, "Murder", golem, first);
            assert_eq!(zone(&g, golem), Zone::Graveyard);
            let citizens = if prototype { 0 } else { 2 };
            assert_eq!(tokens(&g, 0, "Citizen").len(), citizens, "{n} seats");
        }
    }
}

/// The Spawns keep annihilator until end of turn when the copy of Azlask that gave it is gone, and its
/// own card again.
#[test]
fn annihilator_outlives_a_copy_of_azlask() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let azlask = put(&mut g, q, "Azlask, the Swelling Scourge");
        let copy = put(&mut g, 0, "Savannah Lions");
        mirrorform(&mut g, azlask);
        assert_eq!(g.def_of(copy).name, "Azlask, the Swelling Scourge");
        cast(&mut g, "Skittering Invasion", first);
        let spawn = tokens(&g, 0, "Eldrazi Spawn")[0];
        g.objects[spawn.0 as usize].since_turn = 0;
        untap_basics(&mut g);
        activate(&mut g, copy, 0, first);
        zap(&mut g, "Murder", copy, first);
        assert_eq!(
            (zone(&g, copy), g.def_of(copy).name.as_str()),
            (Zone::Graveyard, "Savannah Lions")
        );
        let count = |g: &Game| (0..n).map(|p| g.permanents(p).count()).collect::<Vec<_>>();
        let mut expected = count(&g);
        expected[q] -= 1;
        attack(&mut g, &[(spawn, q)], first);
        assert_eq!(
            count(&g),
            expected,
            "annihilator 1, only the defending player, {n} seats"
        );
    }
}
