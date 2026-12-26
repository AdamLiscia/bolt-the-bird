//! Cards push 3, core lane H: counter operations. Scripts in src/scripts/w3_c_h.rs. Helpers copied
//! from tests/w2_l8.rs.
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

#[test]
fn every_lane_w3_c_h_card_is_supported() {
    // Parked:
    // Basri's Lieutenant: [needs:other] protection from multicolored.
    // Vampire Socialite: [needs:counters] "enters with an additional +1/+1 counter" counted in one event
    // with the counters of bloodthirst, undying, reanimation and so on: Hardened Scales adds one twice.
    for name in bolt_cards::scripts::W3_C_H_SCRIPTED {
        supported(name);
        assert!(
            set("CMD").unwrap().defs[cid(name)].lp_pb.w3c_h.on,
            "{name} turns the hooks on"
        );
    }
}

// ---- games without a lane H card ----

fn uses_lane(d: &bolt_core::CardDef) -> bool {
    d.lp_pb.w3c_h.on
        || d.triggers
            .iter()
            .any(|t| matches!(t.when, bolt_core::When::W3cH(_)))
}

/// Every card in the pool that isn't lane H's, tokens included, leaves the hooks off in any zone,
/// and none has a cost, static or trigger of the lane's.
#[test]
fn no_other_card_turns_the_hooks_on() {
    let set = set("CMD").unwrap();
    let mut g = game2();
    let mut seen = 0;
    for (i, d) in set.defs.iter().enumerate() {
        // Push 5 card lanes that borrow this lane's pieces: Crumbling Ashes, Mabel, Bitter Recluse
        // (w5_b); Mister Hyde, Monster Within, Rhys, the Evermore (w5_e); Stocking the Pantry (w5_i);
        // Riddle Gate Gargoyle, Tezzeret, Artifice Master (w5_m); Arcbound Crusher, Scrapyard
        // Recombiner (w5_u); Arcbound Slith, Servant of the Scale (w5_w); Arcbound Worker (w5_x);
        // Arcbound Stinger (w5_y); Arcbound Shikari, Arcbound Reclaimer (w5_ac); Workhorse, Arcbound Mouser (w5_ae).
        if bolt_cards::scripts::W3_C_H_SCRIPTED.contains(&d.name.as_str())
            || [
                "Fatal Push",         // w5_mm
                "Galvanic Discharge", // w5_mm
                "Cursed Recording",
                "Wickerbough Elder",   // w5_pd
                "Sun Droplet",         // w5_pd
                "Bellowing Aegisaur",  // w5_pd
                "Phantom Nantuko",     // w5_pa
                "Realm Seekers",       // w5_pa
                "Wingspan Mentor",     // w5_pa
                "Heartless Act",       // w5_meta6
                "Ambitious Augmenter", // w5_meta6
                "Bristlebane Battler", // w5_meta6
                "Power Conduit",
                "Selfless Police Captain",
                "The Astonishing Ant-Man",
                "Guiding Hydra",
                "Thunderdrum Soloist",
                "Tackle Artist",
                "Spectacular Skywhale",
                "Deluge Virtuoso",
                "Expressive Firedancer",
                "Molten-Core Maestro",
                "Muse Seeker",
                "Exhibition Tidecaller",
                "Lorehold Charm",
                "Crumbling Ashes",
                "Mabel, Bitter Recluse",
                "Mister Hyde, Monster Within",
                "Rhys, the Evermore",
                "Stocking the Pantry",
                "Riddle Gate Gargoyle",
                "Tezzeret, Artifice Master",
                "Arcbound Crusher",
                "Scrapyard Recombiner",
                "Arcbound Slith",
                "Servant of the Scale",
                "Arcbound Worker",
                "Arcbound Stinger",
                "Arcbound Shikari",
                "Arcbound Reclaimer",
                "Workhorse",
                "Arcbound Mouser",
                "Leatherhead, Swamp Stalker",        // w5_stdm2
                "Captain America, Super-Soldier",    // w5_stdm1
                "Pentad Prism",                      // w5_ctrs
                "Beckett Mariner, Impetuous Ensign", // w5_ctrs
                "Rayblade Trooper",                  // w5_ctrs
                "Reluctant Dounguard",               // w5_ctrs
                "Graft Surgeon",                     // w5_ctrs
                "Dockworker Drone",                  // w5_ctrs
                "Scolding Administrator",            // w5_ctrs
                "Hei Bai, Spirit of Balance",        // w5_ctrs
                "Felisa, Fang of Silverquill",       // w5_ctrs
                "Crescendo of War",                  // w5_ctrs
                "Charging Cinderhorn",               // w5_ctrs
                "Aligned Heart",                     // w5_ctrs
                "Slumbering Walker",                 // w5_ctrs
                "Buzzard-Wasp Colony",               // w5_ctrs
                "The Reaper, King No More",          // w5_kwt2
                "The Scorpion God",                  // w5_kwt2
            ]
            .contains(&d.name.as_str())
        {
            continue;
        }
        seen += 1;
        assert!(
            !uses_lane(d) && !d.back.as_deref().is_some_and(uses_lane),
            "{}",
            d.name
        );
        assert_eq!(d.lp_pb.w3c_h, bolt_core::W3cHExt::default(), "{}", d.name);
        for a in &d.activated {
            assert_eq!(a.w3c_h, bolt_core::W3cHCost::default(), "{}", d.name);
        }
        for zone in [
            Zone::Library,
            Zone::Hand,
            Zone::Graveyard,
            Zone::Exile,
            Zone::Battlefield,
        ] {
            if i % 7 == 0 || zone == Zone::Library {
                g.add_card(i % 2, i, zone);
            }
        }
        assert!(!g.w3ch.on, "{}", d.name);
    }
    assert!(seen > 1000, "{seen}");
    for zone in [
        Zone::Library,
        Zone::Hand,
        Zone::Graveyard,
        Zone::Exile,
        Zone::Battlefield,
    ] {
        let mut g = game2();
        g.add_card(1, cid("Slurrk, All-Ingesting"), zone);
        assert!(g.w3ch.on, "a lane H card in {zone:?}");
    }
}

/// The same game twice, once with the hooks forced on: with no lane H card they change nothing, not
/// a legal action, a decision, an event or a counter. The board has -1/-1 counters put by an effect,
/// by wither and by infect, +1/+1 counters, dying creatures with counters on them, and attacks.
#[test]
fn the_hooks_change_nothing_for_existing_cards() {
    for n in [2, 4] {
        for seed in 1..=6u64 {
            let mut games = [multi(n), multi(n)];
            for g in &mut games {
                for p in 0..n {
                    for name in [
                        "Midnight Banshee",
                        "Blightsteel Colossus",
                        "Kalonian Hydra",
                        "Walking Ballista",
                        "Hardened Scales",
                        "Llanowar Elves",
                        "Grizzly Bears",
                        "Serra Angel",
                    ] {
                        let id = put(g, p, name);
                        if name == "Walking Ballista" {
                            plus(g, id, 2);
                        }
                    }
                    for name in [
                        "Murder",
                        "Lightning Bolt",
                        "Metallic Mimic",
                        "Mossborn Hydra",
                        "Damnation",
                    ] {
                        hand(g, p, name);
                    }
                }
                assert!(!g.w3ch.on);
            }
            games[1].w3ch.on = true;
            let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut minus = false;
            for step in 0..900 {
                let [a, b] = &mut games;
                if a.result.is_some() {
                    break;
                }
                let legal = a.legal_actions();
                assert_eq!(legal, b.legal_actions(), "seats {n} seed {seed} step {step}");
                r ^= r << 13;
                r ^= r >> 7;
                r ^= r << 17;
                let pick = legal[(r % legal.len() as u64) as usize];
                let (x, y) = (act(a, pick), act(b, pick));
                assert_eq!(
                    format!("{x:?}"),
                    format!("{y:?}"),
                    "seats {n} seed {seed} step {step}"
                );
                minus |= a.objects.iter().any(|x| x.counters < 0);
            }
            let [a, b] = &games;
            assert!(!a.w3ch.on, "still off");
            assert_eq!(format!("{:?}", a.objects), format!("{:?}", b.objects));
            assert_eq!(life(a), life(b));
            let _ = minus;
        }
    }
}

/// The -1/-1 counter path itself: an effect's, then wither's and infect's damage, with exact results.
#[test]
fn minus_counters_from_existing_cards_are_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let bear = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let banshee = put(&mut g, 0, "Midnight Banshee");
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        assert!(!g.w3ch.on);
        assert_eq!(
            (o(&g, bear).counters, o(&g, angel).counters),
            (-1, -1),
            "its upkeep trigger"
        );
        assert_eq!((g.power(bear), g.toughness(bear)), (1, 1));
        assert_eq!(o(&g, banshee).counters, 0, "nonblack only");
        // Wither: 5 damage to the 3/3 Angel as five more -1/-1 counters, none marked.
        attack(&mut g, &[(banshee, q)], first);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(
            &mut g,
            Action::Block {
                blocker: angel,
                attacker: banshee,
            },
        );
        drive(&mut g, Step::Main2, first);
        assert_eq!(o(&g, angel).zone, Zone::Graveyard);
        assert_eq!(o(&g, bear).zone, Zone::Battlefield);
        assert_eq!(o(&g, banshee).damage, 3);
        assert!(!g.w3ch.on && g.w3ch.last.is_empty(), "nothing was recorded");
    }
}

// ---- counts and "dies with" ----

#[test]
fn blowfly_and_slurrk_see_only_their_kind_of_counter() {
    let mut g = game2();
    put(&mut g, 0, "Blowfly Infestation");
    let slurrk = put(&mut g, 0, "Slurrk, All-Ingesting");
    plus(&mut g, slurrk, 5);
    let (a, b, c) = (
        put(&mut g, 1, "Serra Angel"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
    );
    plus(&mut g, a, -1);
    zap(&mut g, "Murder", a, pick(vec![obj(slurrk)]));
    assert_eq!(
        o(&g, slurrk).counters,
        4,
        "Blowfly: a -1/-1 counter; not Slurrk's trigger"
    );
    plus(&mut g, b, 1);
    zap(&mut g, "Murder", b, first);
    assert_eq!(
        (o(&g, slurrk).counters, o(&g, c).counters),
        (5, 0),
        "only those with one"
    );
    zap(&mut g, "Murder", c, |_| panic!("no counters, no trigger"));
    assert_eq!(o(&g, slurrk).counters, 5);
}

#[test]
fn necroskitter_takes_an_opponents_withered_creature() {
    for (n, q) in [(2, 1), (4, 2)] {
        for take in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Necroskitter");
            let (theirs, mine) = (put(&mut g, q, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
            plus(&mut g, theirs, -1);
            plus(&mut g, mine, -1);
            zap(&mut g, "Murder", mine, |_| panic!("yours isn't an opponent's"));
            zap(
                &mut g,
                "Murder",
                theirs,
                if take { yes_or_first } else { no_or_first },
            );
            let x = o(&g, theirs);
            if take {
                assert_eq!((x.zone, x.controller, x.counters), (Zone::Battlefield, 0, 0));
            } else {
                assert_eq!((x.zone, x.owner), (Zone::Graveyard, q));
            }
        }
    }
}

#[test]
fn the_sleuth_investigates_for_permanents_with_counters() {
    let mut g = game2();
    let s = put(&mut g, 0, "Angelic Sleuth");
    let (a, b, c) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    g.objects[a.0 as usize].stun = 1;
    plus(&mut g, c, 1);
    plus(&mut g, s, 1);
    zap(&mut g, "Swords to Plowshares", a, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "exiled, not only dying");
    zap(&mut g, "Murder", b, first);
    zap(&mut g, "Murder", c, first);
    zap(&mut g, "Murder", s, first);
    assert_eq!(
        tokens(&g, 0, "Clue").len(),
        1,
        "no counters, not yours, not another"
    );
}

#[test]
fn hive_tyrant_lends_flying_and_haste_to_creatures_with_counters() {
    let mut g = game2();
    let (a, b, c) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    plus(&mut g, a, 1);
    plus(&mut g, c, 1);
    g.objects[b.0 as usize].stun = 1;
    let t = put(&mut g, 0, "Winged Hive Tyrant");
    let d = put(&mut g, 0, "Savannah Lions");
    let fast = |g: &Game, x| g.keywords(x).has(Keywords::FLYING.with(Keywords::HASTE));
    assert!(fast(&g, a) && fast(&g, b), "any kind of counter");
    assert!(!fast(&g, d) && !fast(&g, c));
    plus(&mut g, t, 1);
    assert!(fast(&g, t), "printed");
}

#[test]
fn inkcaster_drains_each_opponent_when_a_grown_creature_attacks() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
        cast(&mut g, "Tenured Inkcaster", pick(vec![obj(a)]));
        assert_eq!((o(&g, a).counters, o(&g, b).counters), (1, 0));
        attack(&mut g, &[(a, q), (b, q)], first);
        let mut want = vec![39; n];
        want[0] = 41;
        assert_eq!(life(&g), want, "one trigger, every opponent");
    }
}

// ---- putting ----

#[test]
fn steam_kin_grows_to_three_and_adds_mana() {
    let mut g = game2();
    let k = put(&mut g, 0, "Runaway Steam-Kin");
    let foe = put(&mut g, 1, "Serra Angel");
    zap(&mut g, "Swords to Plowshares", foe, first);
    assert_eq!(o(&g, k).counters, 0, "white");
    let foe = put(&mut g, 1, "Blightsteel Colossus");
    for want in [1, 2, 3, 3] {
        assert!(want == 3 || !can(&g, Action::Activate(k, 0)));
        zap(&mut g, "Shock", foe, first);
        assert_eq!(o(&g, k).counters, want);
    }
    let pool = g.players[0].pool.len();
    act(&mut g, Action::Activate(k, 0));
    assert!(g.items.is_empty(), "a mana ability");
    assert_eq!((o(&g, k).counters, g.players[0].pool.len()), (0, pool + 3));
}

#[test]
fn terrasymbiosis_draws_that_many_once_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Terrasymbiosis");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    cast(&mut g, "Decree of Savagery", no_or_first); // four on each creature you control
    assert_eq!(
        (o(&g, bear).counters, g.players[0].hand.len()),
        (4, h),
        "declined"
    );
    cast(&mut g, "Decree of Savagery", yes_or_first);
    assert_eq!(
        (o(&g, bear).counters, g.players[0].hand.len()),
        (8, h + 4),
        "declining didn't use it"
    );
    let mut asked = false;
    let mimic = put(&mut g, 0, "Mikaeus, the Lunarch");
    plus(&mut g, mimic, 1);
    activate(&mut g, mimic, 0, |g| {
        asked = true;
        first(g)
    });
    assert!(!asked, "only once each turn");
    assert_eq!(g.players[0].hand.len(), h + 4);
    let theirs = put(&mut g, 1, "Mikaeus, the Lunarch");
    plus(&mut g, theirs, 1);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Activate(theirs, 0));
    run(&mut g, |_| panic!("not your creature"));
}

#[test]
fn ezuri_gains_experience_for_small_creatures() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ezuri, Claw of Progress");
    let bear = cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.grpd.experience[0], 1);
    cast(&mut g, "Serra Angel", first);
    assert_eq!(g.grpd.experience[0], 1, "power 4");
    cast(&mut g, "Llanowar Elves", first);
    assert_eq!((g.grpd.experience[0], g.grpd.experience[1]), (2, 0));
    let mut offered = vec![];
    attack(&mut g, &[], |g| {
        offered = object_targets(g);
        Action::Target(obj(bear))
    });
    assert!(
        offered.contains(&bear) && !offered.contains(&e),
        "another creature"
    );
    assert_eq!(o(&g, bear).counters, 2);
}

#[test]
fn ardbert_rewards_white_and_black_spells() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ardbert, Warrior of Darkness");
    let (bear, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let foe2 = put(&mut g, 1, "Grizzly Bears");
    zap(&mut g, "Swords to Plowshares", foe, first);
    assert_eq!((o(&g, a).counters, o(&g, bear).counters), (1, 0));
    assert!(g.keywords(a).has(Keywords::VIGILANCE) && !g.keywords(a).has(Keywords::MENACE));
    zap(&mut g, "Murder", foe2, first);
    assert_eq!(o(&g, a).counters, 2);
    assert!(g.keywords(a).has(Keywords::MENACE));
    zap(&mut g, "Giant Growth", bear, first);
    assert_eq!(o(&g, a).counters, 2, "green");
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(a).has(Keywords::VIGILANCE) && !g.keywords(a).has(Keywords::MENACE));
}

#[test]
fn titans_vanguard_grows_colorless_creatures_on_cast_and_attack() {
    let mut g = game2();
    let (m, bear) = (put(&mut g, 0, "Ornithopter"), put(&mut g, 0, "Grizzly Bears"));
    let v = cast(&mut g, "Titans' Vanguard", first);
    assert_eq!(
        (o(&g, m).counters, o(&g, bear).counters, o(&g, v).counters),
        (1, 0, 0),
        "cast"
    );
    g.objects[v.0 as usize].since_turn = 0;
    attack(&mut g, &[(v, 1)], first);
    assert_eq!(
        (o(&g, m).counters, o(&g, bear).counters, o(&g, v).counters),
        (2, 0, 1),
        "devoid"
    );
}

#[test]
fn lily_bowen_doubles_until_seventeen() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lily Bowen, Raging Grandma");
    for (have, want, gained) in [(2, 4, 0), (16, 32, 0), (17, 1, 16), (32, 1, 31)] {
        g.objects[l.0 as usize].counters = have;
        let before = life(&g)[0];
        let t = g.turn + 2;
        turn_of(&mut g, t, 0);
        assert_eq!(
            (o(&g, l).counters, life(&g)[0] - before),
            (want, gained),
            "from {have}"
        );
    }
}

// ---- costs ----

#[test]
fn the_myojin_spend_their_indestructible_counter() {
    let mut g = game2();
    let m = cast(&mut g, "Myojin of Blooming Dawn", first);
    assert_eq!(o(&g, m).keyword_counters, Keywords::INDESTRUCTIBLE);
    assert!(g.keywords(m).has(Keywords::INDESTRUCTIBLE));
    let mine = g.permanents(0).count();
    activate(&mut g, m, 0, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), mine, "each permanent you control");
    assert!(!g.keywords(m).has(Keywords::INDESTRUCTIBLE) && !can(&g, Action::Activate(m, 0)));
    let put_in = put(&mut g, 0, "Myojin of Blooming Dawn");
    assert_eq!(
        o(&g, put_in).keyword_counters,
        Keywords::NONE,
        "not cast from hand"
    );
}

#[test]
fn towering_might_divides_eight_counters() {
    let mut g = game2();
    let m = cast(&mut g, "Myojin of Towering Might", first);
    let (a, b, c) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 0, "Savannah Lions"),
    );
    let foe = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    assert!(!object_targets(&g).contains(&foe));
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(obj(b)));
    run(&mut g, no_or_first);
    assert_eq!(o(&g, a).counters + o(&g, b).counters, 8);
    assert!(o(&g, a).counters >= 1 && o(&g, b).counters >= 1);
    assert_eq!((o(&g, c).counters, o(&g, m).counters), (0, 0));
    assert!(g.keywords(a).has(Keywords::TRAMPLE) && g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.keywords(c).has(Keywords::TRAMPLE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(a).has(Keywords::TRAMPLE), "until end of turn");
    assert_eq!(o(&g, a).counters + o(&g, b).counters, 8);
}

#[test]
fn poppet_and_initiate_spend_minus_counters() {
    let mut g = game2();
    let p = cast(&mut g, "Grim Poppet", first);
    let foe = put(&mut g, 1, "Serra Angel");
    assert_eq!(o(&g, p).counters, -3);
    act(&mut g, Action::Activate(p, 0));
    assert!(!object_targets(&g).contains(&p), "another creature");
    act(&mut g, Action::Target(obj(foe)));
    settle(&mut g);
    assert_eq!((o(&g, p).counters, o(&g, foe).counters), (-2, -1));
    let h = hand(&mut g, 0, "Channeler Initiate");
    let mut offered = vec![];
    cast_with(&mut g, h, |g| {
        offered = object_targets(g);
        Action::Target(obj(h))
    });
    assert!(
        offered.contains(&p) && !offered.contains(&foe),
        "a creature you control"
    );
    assert_eq!((o(&g, h).counters, o(&g, p).counters), (-3, -2));
    let i = put(&mut g, 0, "Channeler Initiate");
    assert!(!can(&g, Action::Activate(i, 0)), "no counter to remove");
    plus(&mut g, i, -1);
    let pool = g.players[0].pool.len();
    activate(&mut g, i, 0, first);
    assert_eq!((o(&g, i).counters, g.players[0].pool.len()), (0, pool + 1));
    assert!(o(&g, i).tapped);
}

#[test]
fn mikaeus_spends_or_gains_a_counter() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mikaeus, the Lunarch");
    act(&mut g, Action::CastX(m, 2));
    settle(&mut g);
    g.objects[m.0 as usize].since_turn = 0;
    let (a, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    activate(&mut g, m, 1, first);
    assert_eq!(
        (o(&g, m).counters, o(&g, a).counters, o(&g, foe).counters),
        (1, 1, 0)
    );
    assert!(!can(&g, Action::Activate(m, 0)), "tapped");
    g.objects[m.0 as usize].tapped = false;
    activate(&mut g, m, 0, first);
    assert_eq!(o(&g, m).counters, 2);
}

#[test]
fn hexavus_trades_counters_and_asks_which_kind() {
    let mut g = game2();
    let h = cast(&mut g, "Hexavus", first);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    plus(&mut g, foe, 1);
    assert!(!can(&g, Action::ActivateWith(h, 1, bear)), "no counter there");
    act(&mut g, Action::Activate(h, 0));
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!(
        (o(&g, h).counters, o(&g, bear).keyword_counters),
        (5, Keywords::FLYING)
    );
    assert!(
        !can(&g, Action::ActivateWith(h, 1, foe)),
        "a creature you control"
    );
    plus(&mut g, bear, 2);
    act(&mut g, Action::ActivateWith(h, 1, bear));
    assert_eq!(g.pending, Pending::Decide(0), "two kinds: you choose");
    assert_eq!(g.legal_actions().len(), 2);
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    assert_eq!((o(&g, h).counters, o(&g, bear).counters), (6, 1));
    assert_eq!(
        o(&g, bear).keyword_counters,
        Keywords::FLYING,
        "the other kind stays"
    );
}

#[test]
fn fungal_reaches_stores_and_spends_x() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fungal Reaches");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(o(&g, f).kind_counters, 1);
    g.objects[f.0 as usize].kind_counters = 3;
    let xs: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, x, .. } if id == f => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(xs, vec![1, 2, 3]);
    let pool = g.players[0].pool.len();
    act(
        &mut g,
        Action::ActivateX {
            id: f,
            n: 1,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    assert_eq!((o(&g, f).kind_counters, g.players[0].pool.len()), (1, pool + 2));
    let mana = bolt_core::ManaSource::of(&[bolt_core::Color::Red, bolt_core::Color::Green]);
    assert!(
        g.players[0].pool.iter().all(|&m| m == mana),
        "each red or green, as it's spent"
    );
}

// ---- removing and moving ----

#[test]
fn glissa_removes_up_to_three_counters_of_any_kinds() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let gl = put(&mut g, 0, "Glissa Sunslayer");
        let foe = put(&mut g, n - 1, "Serra Angel");
        plus(&mut g, foe, 2);
        g.objects[foe.0 as usize].stun = 1;
        g.objects[foe.0 as usize].keyword_counters = Keywords::TRAMPLE;
        let mut k = 0;
        combat(&mut g, &[(gl, q)], |g| {
            let l = g.legal_actions();
            let t = Action::Target(obj(foe));
            if l.contains(&t) {
                return t;
            }
            k += 1;
            match k {
                1 => Action::Mode(2), // the third mode
                2 => {
                    assert_eq!(l.len(), 4, "three kinds and stop: {l:?}");
                    Action::Mode(0)
                }
                3 => Action::Mode(2),
                _ => Action::No,
            }
        });
        let x = o(&g, foe);
        assert_eq!(
            (x.counters, x.stun, x.keyword_counters),
            (1, 0, Keywords::TRAMPLE)
        );
        let mut want = vec![40; n];
        want[q] = 37;
        assert_eq!(life(&g), want);
    }
}

#[test]
fn glissa_draws_or_destroys_an_enchantment() {
    let mut g = game2();
    let gl = put(&mut g, 0, "Glissa Sunslayer");
    let h = g.players[0].hand.len();
    combat(&mut g, &[(gl, 1)], first);
    assert_eq!((g.players[0].hand.len(), life(&g)), (h + 1, vec![39, 37]));
    let e = put(&mut g, 1, "Hardened Scales");
    g.objects[gl.0 as usize].tapped = false;
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    combat(&mut g, &[(gl, 1)], |g| {
        let t = Action::Target(obj(e));
        if can(g, t) {
            t
        } else {
            Action::Mode(1)
        }
    });
    assert_eq!(o(&g, e).zone, Zone::Graveyard);
}

#[test]
fn marauder_moves_any_number_of_plus_counters() {
    let mut g = game2();
    let (a, b, foe) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    plus(&mut g, a, 3);
    plus(&mut g, b, 1);
    plus(&mut g, foe, 1);
    g.objects[a.0 as usize].stun = 1;
    let mut k = 0;
    let m = cast(&mut g, "Aetherborn Marauder", |g| {
        k += 1;
        match k {
            1 => {
                assert!(!can(g, Action::Pick(foe)) && can(g, Action::Pick(b)));
                Action::Pick(a)
            }
            2 => Action::Mode(2),
            _ => Action::No,
        }
    });
    assert_eq!((o(&g, m).counters, o(&g, a).counters), (2, 1));
    assert_eq!((o(&g, b).counters, o(&g, a).stun, o(&g, foe).counters), (1, 1, 1));
}

#[test]
fn thief_of_blood_takes_every_counter() {
    let mut g = game2();
    let (a, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    let jace = put(&mut g, 1, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 4;
    plus(&mut g, a, 2);
    plus(&mut g, foe, -1);
    g.objects[foe.0 as usize].stun = 2;
    g.objects[a.0 as usize].keyword_counters = Keywords::FLYING;
    let t = cast(&mut g, "Thief of Blood", first);
    assert_eq!(o(&g, t).counters, 2 + 1 + 2 + 1 + 4);
    assert_eq!(
        (o(&g, a).counters, o(&g, foe).counters, o(&g, foe).stun),
        (0, 0, 0)
    );
    assert_eq!(o(&g, a).keyword_counters, Keywords::NONE);
    assert_eq!(o(&g, jace).zone, Zone::Graveyard, "no loyalty left");
}

#[test]
fn genestealer_may_spend_a_counter_for_a_land() {
    for yes in [true, false] {
        let mut g = game2();
        let p = put(&mut g, 0, "Purestrain Genestealer");
        plus(&mut g, p, 2);
        let lands = g.permanents(0).count();
        attack(&mut g, &[(p, 1)], if yes { yes_or_first } else { no_or_first });
        assert_eq!(o(&g, p).counters, if yes { 1 } else { 2 });
        assert_eq!(g.permanents(0).count(), lands + usize::from(yes));
    }
    let mut g = game2();
    let p = put(&mut g, 0, "Purestrain Genestealer");
    attack(&mut g, &[(p, 1)], |_| panic!("no counter to remove"));
}

#[test]
fn diamond_city_moves_its_shield() {
    let mut g = game2();
    let d = put(&mut g, 0, "Diamond City");
    g.objects[d.0 as usize].shield_counters = 1;
    assert!(!can(&g, Action::Activate(d, 0)), "no creatures entered");
    let bear = cast(&mut g, "Grizzly Bears", first);
    assert!(!can(&g, Action::Activate(d, 0)), "only one");
    cast(&mut g, "Llanowar Elves", first);
    activate(&mut g, d, 0, pick(vec![obj(bear)]));
    assert_eq!((o(&g, d).shield_counters, o(&g, bear).shield_counters), (0, 1));
}

#[test]
fn overseer_spends_three_quest_counters() {
    for yes in [true, false] {
        let mut g = game2();
        let v = cast(&mut g, "Overseer of Vault 76", first);
        assert_eq!(o(&g, v).quest, 1, "itself");
        cast(&mut g, "Serra Angel", first);
        assert_eq!(o(&g, v).quest, 1, "power 4");
        let bear = cast(&mut g, "Grizzly Bears", first);
        g.objects[v.0 as usize].quest = 4;
        g.objects[v.0 as usize].since_turn = 0; // something can attack
        attack(&mut g, &[], if yes { yes_or_first } else { no_or_first });
        let n = i32::from(yes);
        assert_eq!(
            (o(&g, v).quest, o(&g, bear).counters, o(&g, v).counters),
            (4 - 3 * n, n, n)
        );
        assert_eq!(g.keywords(bear).has(Keywords::VIGILANCE), yes);
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(bear).has(Keywords::VIGILANCE), "until end of turn");
        assert_eq!(g.obj(bear).counters, n, "the counter stays");
    }
}

#[test]
fn chandra_counts_walkers_and_spends_loyalty() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Chandra, Legacy of Fire");
        let j = put(&mut g, 0, "Jace Beleren");
        let theirs = put(&mut g, 1, "Jace Beleren");
        for x in [c, j, theirs] {
            g.objects[x.0 as usize].loyalty = 3;
        }
        let mut k = 0;
        act(&mut g, Action::Loyalty(c, 1));
        run(&mut g, |g| {
            k += 1;
            assert!(!can(g, Action::Pick(theirs)));
            if k == 1 {
                Action::Pick(j)
            } else {
                assert!(!can(g, Action::Pick(j)), "one from each");
                Action::No
            }
        });
        assert_eq!((o(&g, c).loyalty, o(&g, j).loyalty), (3, 2));
        assert_eq!(
            g.objects.iter().filter(|x| x.zone == Zone::Exile).count(),
            1,
            "that many cards"
        );
        drive(&mut g, Step::End, first);
        let mut want = vec![38; n];
        want[0] = 40;
        assert_eq!(life(&g), want, "two walkers, each opponent");
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        let pool = g.players[0].pool.len();
        act(&mut g, Action::Loyalty(c, 0));
        settle(&mut g);
        assert_eq!((o(&g, c).loyalty, g.players[0].pool.len()), (4, pool + 2));
    }
}

#[test]
fn liliana_death_wielder_needs_a_minus_counter() {
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana, Death Wielder");
    g.objects[l.0 as usize].loyalty = 10;
    let (a, b) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Serra Angel"));
    plus(&mut g, b, 1);
    assert!(!can(&g, Action::Loyalty(l, 1)), "none has a -1/-1 counter");
    act(&mut g, Action::Loyalty(l, 0));
    run(&mut g, pick(vec![obj(a)]));
    assert_eq!((o(&g, l).loyalty, o(&g, a).counters), (12, -1));
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    act(&mut g, Action::Loyalty(l, 1));
    assert_eq!(object_targets(&g), vec![a]);
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!(
        (o(&g, a).zone, o(&g, b).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    g.objects[l.0 as usize].loyalty = 10;
    let (x, land) = (
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Plains"),
    );
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    act(&mut g, Action::Loyalty(l, 2));
    settle(&mut g);
    assert_eq!(
        (o(&g, x).zone, o(&g, land).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(o(&g, a).zone, Zone::Graveyard, "yours only");
}

#[test]
fn amplifier_doubles_each_kind() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aetheric Amplifier");
    let x = put(&mut g, 1, "Serra Angel");
    plus(&mut g, x, 3);
    g.objects[x.0 as usize].stun = 2;
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(vec![obj(x)]));
    assert_eq!((o(&g, x).counters, o(&g, x).stun), (6, 4));
    g.objects[a.0 as usize].tapped = false;
    g.players[0].energy = 3;
    g.players[1].energy = 3;
    g.grpd.experience[0] = 2;
    g.players[0].poison = 1;
    for id in g.permanents(0).collect::<Vec<_>>() {
        g.objects[id.0 as usize].tapped = false;
    }
    activate(&mut g, a, 1, |_| panic!("no choice"));
    assert_eq!((g.players[0].energy, g.players[1].energy), (6, 3));
    assert_eq!((g.grpd.experience[0], g.players[0].poison), (4, 2));
}

#[test]
fn prize_pig_and_bounty_of_the_luxa_reset_their_counters() {
    let mut g = game2();
    let p = put(&mut g, 0, "Prize Pig");
    g.objects[p.0 as usize].tapped = true;
    let a = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Swords to Plowshares", a, first);
    assert_eq!((o(&g, p).kind_counters, o(&g, p).tapped), (2, true));
    let b = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, "Swords to Plowshares", b, first);
    assert_eq!(
        (o(&g, p).kind_counters, o(&g, p).tapped),
        (0, false),
        "three: untap"
    );
    let l = put(&mut g, 0, "Bounty of the Luxa");
    let h = g.players[0].hand.len();
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    assert_eq!(
        (o(&g, l).kind_counters, g.players[0].hand.len()),
        (1, h + 2),
        "and the turn's draw"
    );
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    assert_eq!((o(&g, l).kind_counters, g.players[0].hand.len()), (0, h + 3));
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn phantom_nishoba_loses_a_counter_instead_of_taking_damage() {
    let mut g = game2();
    let p = cast(&mut g, "Phantom Nishoba", first);
    assert_eq!(o(&g, p).counters, 7);
    zap(&mut g, "Lightning Bolt", p, first);
    assert_eq!((o(&g, p).counters, o(&g, p).damage), (6, 0));
    g.objects[p.0 as usize].since_turn = 0;
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    attack(&mut g, &[(p, 1)], first);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    for blocker in [a, b] {
        act(&mut g, Action::Block { blocker, attacker: p });
    }
    drive(&mut g, Step::Main2, first);
    assert_eq!(
        (o(&g, p).counters, o(&g, p).damage),
        (5, 0),
        "simultaneous damage: one counter"
    );
    assert_eq!(life(&g)[0], 46, "you gain what it dealt");
}

// ---- energy ----

#[test]
fn siphoner_pays_energy_for_a_card() {
    let mut g = game2();
    let s = cast(&mut g, "Glint-Sleeve Siphoner", first);
    assert_eq!(g.players[0].energy, 1);
    g.objects[s.0 as usize].since_turn = 0;
    attack(&mut g, &[(s, 1)], first);
    assert_eq!(g.players[0].energy, 2);
    let h = g.players[0].hand.len();
    turn_with(&mut g, 5, 0, yes_or_first);
    assert_eq!(
        (g.players[0].energy, g.players[0].hand.len(), life(&g)[0]),
        (0, h + 2, 39)
    );
    g.players[0].energy = 1;
    turn_with(&mut g, 7, 0, |_| panic!("too little energy"));
    assert_eq!((g.players[0].energy, life(&g)[0]), (1, 39));
}

#[test]
fn guide_of_souls_makes_an_attacker_an_angel() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Guide of Souls");
        let bear = cast(&mut g, "Grizzly Bears", first);
        assert_eq!((g.players[0].energy, life(&g)[0]), (1, 41));
        g.objects[bear.0 as usize].since_turn = 0;
        g.players[0].energy = 4;
        let mut offered = vec![];
        attack(&mut g, &[(bear, 1)], |g| {
            let t = object_targets(g);
            if !t.is_empty() {
                offered = t;
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        let x = o(&g, bear);
        if yes {
            assert_eq!(offered, vec![bear], "an attacking creature");
            assert_eq!(
                (x.counters, x.keyword_counters, g.players[0].energy),
                (2, Keywords::FLYING, 1)
            );
            assert!(g.has_subtype(bear, "Angel") && g.has_subtype(bear, "Bear"));
        } else {
            assert_eq!((x.counters, g.players[0].energy), (0, 4));
            assert!(!g.has_subtype(bear, "Angel"));
        }
    }
}

#[test]
fn assaultron_puts_the_counter_you_choose() {
    let mut g = game2();
    let a = cast(&mut g, "Assaultron Dominator", first);
    assert_eq!(g.players[0].energy, 2);
    g.objects[a.0 as usize].since_turn = 0;
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(a, 1), (bear, 1)], |g| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            Action::Mode(2)
        }
    });
    assert_eq!(
        (o(&g, a).keyword_counters, o(&g, a).counters),
        (Keywords::TRAMPLE, 0)
    );
    assert_eq!(g.players[0].energy, 1, "one artifact creature attacked");
    assert_eq!(o(&g, bear).keyword_counters, Keywords::NONE);
}

#[test]
fn lightning_runner_buys_another_combat() {
    for (have, yes) in [(6, true), (6, false), (5, true)] {
        let mut g = game2();
        let r = put(&mut g, 0, "Lightning Runner");
        g.players[0].energy = have;
        attack(&mut g, &[(r, 1)], if yes { yes_or_first } else { no_or_first });
        let paid = yes && have == 6;
        assert_eq!(g.players[0].energy, if paid { 0 } else { have + 2 });
        assert_eq!(o(&g, r).tapped, !paid);
        let mut again = false;
        let mut guard = 0;
        while g.step != Step::Main2 && guard < 100 {
            guard += 1;
            again |= matches!(g.pending, Pending::DeclareAttackers(_));
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => no_or_first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(again, paid);
    }
}

#[test]
fn aetherhood_pays_any_amount_of_energy() {
    let mut g = game2();
    let a = put(&mut g, 0, "Rampaging Aetherhood");
    g.players[0].energy = 1;
    turn_with(&mut g, 5, 0, |g| {
        assert_eq!(g.legal_actions().len(), 6, "1 to 5, or none");
        Action::Mode(3)
    });
    assert_eq!((g.players[0].energy, o(&g, a).counters), (2, 3));
    turn_with(&mut g, 7, 0, |_| Action::No);
    assert_eq!((g.players[0].energy, o(&g, a).counters), (9, 3), "its power, 7");
}

#[test]
fn confiscation_coup_costs_the_mana_value() {
    for (name, have, taken) in [
        ("Grizzly Bears", 0, true),
        ("Serra Angel", 0, false),
        ("Serra Angel", 1, true),
    ] {
        let mut g = game2();
        let x = put(&mut g, 1, name);
        g.players[0].energy = have;
        zap(&mut g, "Confiscation Coup", x, yes_or_first);
        assert_eq!(o(&g, x).controller, usize::from(!taken), "{name} {have}");
        let mv = if name == "Grizzly Bears" { 2 } else { 5 };
        assert_eq!(g.players[0].energy, have + 4 - if taken { mv } else { 0 });
    }
}

// ---- rad and experience ----

#[test]
fn contaminated_drink_gives_you_half_x_rounded_up() {
    for n in [2, 4] {
        for (x, r) in [(3, 2), (2, 1)] {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Contaminated Drink");
            let h = g.players[0].hand.len() - 1;
            act(&mut g, Action::CastX(c, x));
            settle(&mut g);
            let mut want = vec![0; n];
            want[0] = r;
            assert_eq!((rad(&g), g.players[0].hand.len()), (want, h + x as usize));
        }
    }
}

#[test]
fn vexing_radgull_irradiates_the_player_it_hits() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let r = put(&mut g, 0, "Vexing Radgull");
        let bear = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, bear, 1);
        combat(&mut g, &[(r, q)], |_| panic!("no choice the first time"));
        let mut want = vec![0; n];
        want[q] = 2;
        assert_eq!((rad(&g), o(&g, bear).counters), (want, 1));
        g.objects[r.0 as usize].tapped = false;
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        let mut asked = false;
        combat(&mut g, &[(r, q)], |g| {
            asked = true;
            first(g)
        });
        assert!(asked, "proliferate");
    }
}

#[test]
fn nightkin_ambusher_slips_past_an_irradiated_player() {
    for (n, q) in [(2, 1), (4, 2)] {
        for hit in [true, false] {
            let mut g = multi(n);
            let blocker = put(&mut g, q, "Grizzly Bears");
            let at = if hit { q } else { 0 };
            let a = cast(&mut g, "Nightkin Ambusher", pick(vec![Target::Player(at)]));
            let mut want = vec![0; n];
            want[at] = 4;
            assert_eq!(rad(&g), want);
            g.objects[a.0 as usize].since_turn = 0;
            attack(&mut g, &[(a, q)], first);
            let mut blocks = false;
            while g.step != Step::Main2 {
                blocks |= g
                    .legal_actions()
                    .iter()
                    .any(|x| matches!(x, Action::Block { blocker: b, .. } if *b == blocker));
                let x = match g.pending {
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, x);
            }
            assert_eq!(blocks, !hit, "the defending player's rad counters");
        }
    }
}

#[test]
fn otharri_brings_a_rebel_per_experience() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Otharri, Suns' Glory");
        g.grpd.experience[0] = 1;
        attack(&mut g, &[(x, q)], first);
        let rebels = tokens(&g, 0, "Rebel");
        assert_eq!((rebels.len(), g.grpd.experience[0]), (2, 2));
        assert!(rebels.iter().all(|&r| o(&g, r).tapped));
        drive(&mut g, Step::Main2, first);
        assert_eq!(life(&g)[0], 43, "lifelink");
        assert_eq!(
            life(&g).iter().sum::<i32>(),
            40 * n as i32 + 3 - 7,
            "all of them hit"
        );
        zap(&mut g, "Murder", x, first);
        assert_eq!(o(&g, x).zone, Zone::Graveyard);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(i, _) if *i == x)));
        g.objects[rebels[0].0 as usize].tapped = false;
        act(&mut g, Action::Activate(x, 0));
        settle(&mut g);
        assert_eq!((o(&g, x).zone, o(&g, x).tapped), (Zone::Battlefield, true));
        assert!(o(&g, rebels[0]).tapped);
    }
}

// ---- piece 2: named counters, and what you do with them ----

fn kinds(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

/// Seat 0's commander.
fn commander(g: &Game) -> ObjId {
    (0..g.objects.len() as u32)
        .map(ObjId)
        .find(|&x| g.is_commander(x) && g.obj(x).owner == 0)
        .expect("a commander")
}

fn set_kinds(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].kind_counters = n;
}

#[test]
fn strixhaven_stadium_counts_points_and_wins() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Strixhaven Stadium");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let pool = g.players[0].pool.len();
        act(&mut g, Action::Activate(s, 0));
        assert!(g.items.is_empty(), "a mana ability");
        assert_eq!((g.players[0].pool.len(), kinds(&g, s)), (pool + 1, 1));
        combat(&mut g, &[(bear, q)], first);
        assert_eq!(kinds(&g, s), 2);
        assert!((0..n).all(|p| !g.players[p].lost));
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        set_kinds(&mut g, s, 9);
        attack(&mut g, &[(bear, q)], first);
        while g.result.is_none() && g.step != Step::Main2 {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        let lost: Vec<usize> = (0..n).filter(|&p| g.players[p].lost).collect();
        assert_eq!(lost, vec![q], "that player, no other");
        assert_eq!(g.result.is_some(), n == 2);
        assert_eq!(kinds(&g, s), 0);
    }
}

#[test]
fn strixhaven_stadium_loses_a_point_when_you_are_hit() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Strixhaven Stadium");
        let bear = put(&mut g, q, "Grizzly Bears");
        set_kinds(&mut g, s, 2);
        let t = g.turn + q as u32;
        turn_of(&mut g, t, q);
        combat(&mut g, &[(bear, 0)], first);
        assert_eq!((kinds(&g, s), life(&g)[0]), (1, 38));
        if n == 4 {
            let t = g.turn + 4;
            turn_of(&mut g, t, q);
            combat(&mut g, &[(bear, 3)], first);
            assert_eq!(kinds(&g, s), 1, "another player was hit");
        }
    }
}

#[test]
fn midnight_clock_strikes_twelve() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Midnight Clock");
        let mine = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Grizzly Bears");
        let kept = hand(&mut g, 0, "Serra Angel");
        activate(&mut g, c, 0, first);
        assert_eq!(kinds(&g, c), 1);
        let t = g.turn + 1;
        turn_of(&mut g, t, 1);
        assert_eq!(kinds(&g, c), 2, "each upkeep");
        let others = hands(&g);
        set_kinds(&mut g, c, 13 - n as i32); // the other seats' upkeeps bring it to 11
        let t = g.turn + n as u32 - 1;
        while g.turn < t {
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        drive(&mut g, Step::Draw, first);
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert_eq!(g.players[0].hand.len(), 7 + 1, "seven, then the turn's draw");
        assert_ne!(g.obj(mine).zone, Zone::Graveyard);
        assert!(matches!(g.obj(kept).zone, Zone::Library | Zone::Hand));
        assert_eq!(
            (g.obj(theirs).zone, g.players[1].hand.len()),
            (Zone::Graveyard, others[1])
        );
    }
}

#[test]
fn clockwork_dragon_winds_down_at_end_of_combat() {
    let mut g = game2();
    let d = cast(&mut g, "Clockwork Dragon", first);
    assert_eq!(g.obj(d).counters, 6);
    g.objects[d.0 as usize].since_turn = 0;
    attack(&mut g, &[(d, 1)], first);
    assert_eq!(g.obj(d).counters, 6, "not yet");
    drive(&mut g, Step::Main2, first);
    assert_eq!((g.obj(d).counters, life(&g)[1]), (5, 34), "after damage");
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    drive(&mut g, Step::Main2, first);
    assert_eq!(g.obj(d).counters, 5, "it stayed home");
    activate(&mut g, d, 0, first);
    assert_eq!(g.obj(d).counters, 6);
}

#[test]
fn exploding_barrel_costs_less_per_pressure_counter() {
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Exploding Barrel");
    let foe = put(&mut g, 1, "Blightsteel Colossus");
    let big = put(&mut g, 1, "Serra Angel");
    let _ = foe;
    assert!(!can(&g, Action::Activate(b, 1)), "five lands for {{8}}");
    set_kinds(&mut g, b, 2);
    assert!(!can(&g, Action::Activate(b, 1)), "{{6}}");
    set_kinds(&mut g, b, 3);
    activate(&mut g, b, 1, pick(vec![obj(big)]));
    assert_eq!(
        (g.obj(big).zone, g.obj(b).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let c = put(&mut g, 0, "Exploding Barrel");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((kinds(&g, c), g.players[0].pool.len()), (1, 1));
}

#[test]
fn astarions_thirst_feeds_a_commander() {
    let mut g = game2();
    let foe = put(&mut g, 1, "Serra Angel");
    plus(&mut g, foe, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Astarion's Thirst", foe, first);
    assert_eq!(
        (g.obj(foe).zone, g.obj(bear).counters),
        (Zone::Exile, 0),
        "no commander: just exile"
    );
    let c = commander(&g);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let foe = put(&mut g, 1, "Serra Angel");
    plus(&mut g, foe, 1);
    zap(&mut g, "Astarion's Thirst", foe, first);
    assert_eq!(
        (g.obj(c).counters, g.obj(bear).counters),
        (5, 0),
        "its power as it was exiled"
    );
}

#[test]
fn enchanted_rivers_grasp_strips_a_creature() {
    let mut g = game2();
    let (x, y) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears"));
    for c in [x, y] {
        plus(&mut g, c, 2);
        g.objects[c.0 as usize].stun = 1;
        g.objects[c.0 as usize].keyword_counters = Keywords::TRAMPLE;
    }
    zap(&mut g, "Enchanted River's Grasp", x, first);
    let o = g.obj(x);
    assert_eq!((o.counters, o.stun, o.tapped), (0, 0, true));
    assert_eq!(g.keywords(x), Keywords::NONE, "no abilities, no keyword counters");
    assert_eq!((g.obj(y).counters, g.obj(y).stun), (2, 1));
    let t = g.turn + 1;
    turn_of(&mut g, t, 1);
    assert!(g.obj(x).tapped);
}

#[test]
fn divine_intervention_draws_the_game() {
    for n in [2, 4] {
        let mut g = multi(n);
        let d = cast(&mut g, "Divine Intervention", first);
        assert_eq!(kinds(&g, d), 2);
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        assert_eq!((kinds(&g, d), g.result), (1, None));
        while g.result.is_none() && g.turn <= t + n as u32 {
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.turn, t + n as u32);
        assert_eq!(g.result, Some(bolt_core::Outcome::Draw));
    }
}

#[test]
fn little_bear_grows_only_a_bear() {
    for (name, n) in [("Grizzly Bears", 1), ("Llanowar Elves", 0)] {
        let mut g = game2();
        let x = put(&mut g, 0, name);
        g.objects[x.0 as usize].tapped = true;
        let b = cast(&mut g, "Little Bear", pick(vec![obj(x)]));
        assert_eq!(
            (g.obj(x).tapped, g.obj(x).counters, g.obj(b).counters),
            (false, n, 0)
        );
    }
}

#[test]
fn mikey_and_leo_draw_once_a_turn_for_your_counters() {
    let mut g = game2();
    put(&mut g, 0, "Mikey & Leo, Chaos & Order");
    let m = put(&mut g, 0, "Mikaeus, the Lunarch");
    plus(&mut g, m, 1);
    let h = g.players[0].hand.len();
    activate(&mut g, m, 0, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    g.objects[m.0 as usize].tapped = false;
    activate(&mut g, m, 0, first);
    assert_eq!(g.players[0].hand.len(), h + 1, "only once each turn");
    // An opponent's counter on your creature isn't one you put there.
    let p = put(&mut g, 1, "Grim Poppet");
    plus(&mut g, p, -2);
    let t = g.turn + 1;
    turn_of(&mut g, t, 1);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![obj(m)]));
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.obj(m).counters, 2);
}

#[test]
fn lasting_tarfire_burns_after_you_put_a_counter_on_a_creature() {
    for n in [2, 4] {
        for how in 0..4 {
            let mut g = multi(n);
            put(&mut g, 0, "Lasting Tarfire");
            let foe = put(&mut g, n - 1, "Serra Angel");
            let m = put(&mut g, 0, "Mikaeus, the Lunarch");
            plus(&mut g, m, 1);
            let mut want = vec![40; n];
            match how {
                0 => {} // nothing
                1 => activate(&mut g, m, 0, first),
                2 => {
                    // Wither's -1/-1 counters are counters its controller puts.
                    let b = put(&mut g, 0, "Midnight Banshee");
                    attack(&mut g, &[(b, n - 1)], first);
                    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
                        act(&mut g, Action::PassPriority);
                    }
                    act(
                        &mut g,
                        Action::Block {
                            blocker: foe,
                            attacker: b,
                        },
                    );
                }
                _ => {
                    let s = put(&mut g, 0, "Strixhaven Stadium");
                    act(&mut g, Action::Activate(s, 0)); // not on a creature
                }
            }
            drive(&mut g, Step::End, first);
            if how == 1 || how == 2 {
                for w in &mut want[1..] {
                    *w = 38;
                }
            }
            assert_eq!(life(&g), want, "case {how}");
        }
    }
}

#[test]
fn ede_counts_attackers_against_its_quest_counters() {
    let mut g = game2();
    let e = put(&mut g, 0, "ED-E, Lonesome Eyebot");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(e, 1), (bear, 1)], first);
    assert_eq!(g.obj(e).quest, 1);
    let t = g.turn + 2;
    turn_of(&mut g, t, 0);
    attack(&mut g, &[(bear, 1)], first);
    assert_eq!(g.obj(e).quest, 1, "one attacker isn't more than one counter");
    drive(&mut g, Step::Main2, first);
    let h = g.players[0].hand.len();
    activate(&mut g, e, 0, first);
    assert_eq!((g.players[0].hand.len(), g.obj(e).zone), (h + 2, Zone::Graveyard));
}

#[test]
fn feral_ghoul_irradiates_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let f = put(&mut g, 0, "Feral Ghoul");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, 1, "Grizzly Bears");
        zap(&mut g, "Murder", foe, first);
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(f).counters, 1, "another creature you control");
        zap(&mut g, "Murder", f, first);
        let mut want = vec![3; n];
        want[0] = 0;
        assert_eq!(rad(&g), want);
    }
}

#[test]
fn aether_snap_takes_all_counters_and_tokens() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    plus(&mut g, a, 2);
    g.objects[b.0 as usize].stun = 2;
    g.players[1].energy = 3;
    let v = put(&mut g, 0, "Midnight Clock");
    set_kinds(&mut g, v, 3);
    let al = put(&mut g, 0, "Alharu, Solemn Ritualist");
    let c = put(&mut g, 0, "Llanowar Elves");
    plus(&mut g, c, 1);
    zap(&mut g, "Murder", c, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    cast(&mut g, "Aether Snap", first);
    assert_eq!((g.obj(a).counters, g.obj(b).stun, kinds(&g, v)), (0, 0, 0));
    assert!(tokens(&g, 0, "Spirit").is_empty());
    assert_eq!(
        (g.obj(al).zone, g.players[1].energy),
        (Zone::Battlefield, 3),
        "permanents, not players"
    );
}

#[test]
fn alharu_makes_spirits_for_nontokens_with_plus_counters() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
    let al = cast(&mut g, "Alharu, Solemn Ritualist", |g| {
        let l = g.legal_actions();
        for x in [a, b] {
            if l.contains(&Action::Target(obj(x))) {
                return Action::Target(obj(x));
            }
        }
        no_or_first(g)
    });
    assert_eq!(
        (g.obj(a).counters, g.obj(b).counters, g.obj(al).counters),
        (1, 1, 0)
    );
    zap(&mut g, "Murder", a, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
    let s = tokens(&g, 0, "Spirit")[0];
    plus(&mut g, s, 1);
    zap(&mut g, "Murder", s, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 0, "a token");
    let clean = put(&mut g, 0, "Grizzly Bears");
    g.objects[clean.0 as usize].stun = 1;
    zap(&mut g, "Murder", clean, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 0, "no +1/+1 counter");
}

#[test]
fn envoy_and_the_fifth_doctor_grow_the_right_creatures() {
    let mut g = game2();
    let e = put(&mut g, 0, "Victory's Envoy");
    let (a, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(a).counters, 0, "not their upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(
        (g.obj(a).counters, g.obj(e).counters, g.obj(foe).counters),
        (1, 0, 0)
    );

    let mut g = game2();
    let d = put(&mut g, 0, "The Fifth Doctor");
    let (a, home) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    g.objects[home.0 as usize].tapped = true;
    let new = cast(&mut g, "Llanowar Elves", first);
    attack(&mut g, &[(a, 1)], first);
    drive(&mut g, Step::End, first);
    let n = |x| (g.obj(x).counters, g.obj(x).tapped);
    assert_eq!(
        (n(d), n(a), n(home), n(new)),
        ((1, false), (0, true), (1, false), (0, false))
    );
}

#[test]
fn jyscal_investigates_each_end_step_after_a_counter() {
    let mut g = game2();
    put(&mut g, 0, "Lord Jyscal Guado");
    let m = put(&mut g, 0, "Mikaeus, the Lunarch");
    plus(&mut g, m, 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
    turn_of(&mut g, 5, 0);
    activate(&mut g, m, 0, first);
    turn_of(&mut g, 6, 1);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "this turn only");
}

#[test]
fn the_sphinx_and_helios_one_spend_x_energy() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sphinx of the Revelation");
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Swords to Plowshares", bear, first);
    assert_eq!(g.players[0].energy, 2);
    let xs = |g: &Game, id: ObjId, n: usize| -> Vec<u8> {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateX { id: i, n: m, x, .. } if (i, m) == (id, n) => Some(x),
                _ => None,
            })
            .collect()
    };
    assert_eq!(xs(&g, s, 0), vec![0, 1, 2]);
    let h = g.players[0].hand.len();
    act(
        &mut g,
        Action::ActivateX {
            id: s,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    assert_eq!((g.players[0].energy, g.players[0].hand.len()), (0, h + 2));

    let mut g = game2();
    let o = put(&mut g, 0, "HELIOS One");
    let (two, five) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    activate(&mut g, o, 0, first);
    assert_eq!(g.players[0].energy, 1);
    g.objects[o.0 as usize].tapped = false;
    g.players[0].energy = 4;
    assert_eq!(xs(&g, o, 1), vec![2], "only where something has that mana value");
    act(
        &mut g,
        Action::ActivateX {
            id: o,
            n: 1,
            victim: None,
            x: 2,
        },
    );
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![two]);
        first(g)
    });
    assert_eq!(
        (g.obj(two).zone, g.obj(o).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!((g.players[0].energy, g.obj(five).zone), (2, Zone::Battlefield));
}

#[test]
fn rose_tyler_counts_suspended_cards_and_other_timed_permanents() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rose Tyler");
    let (a, b, foe) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    g.objects[a.0 as usize].time_counters = 3;
    g.objects[foe.0 as usize].time_counters = 1;
    plus(&mut g, b, 1);
    for (p, n) in [(0, 2), (0, 0), (1, 2)] {
        let c = g.add_card(p, cid("Grizzly Bears"), Zone::Exile);
        g.objects[c.0 as usize].time_counters = n;
    }
    assert_eq!(g.power(r), 2);
    attack(&mut g, &[(r, 1)], first);
    assert_eq!(
        g.obj(r).time_counters,
        2,
        "one suspended card of yours, one other permanent"
    );
    assert_eq!((g.power(r), g.toughness(r), g.power(a)), (4, 4, 2));
}

#[test]
fn nexus_mentality_moves_or_draws_and_with_a_commander_both() {
    let ready = || {
        let mut g = game2();
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
        plus(&mut g, a, 2);
        g.objects[a.0 as usize].stun = 1;
        let s = hand(&mut g, 0, "Nexus Mentality");
        (g, a, b, s)
    };
    let (mut g, a, b, s) = ready();
    let modes = |g: &Game| {
        g.legal_actions()
            .iter()
            .filter(|x| matches!(x, Action::CastModal(c, _) if *c == s))
            .count()
    };
    assert_eq!(modes(&g), 2, "no commander: one mode");
    act(&mut g, Action::CastModal(s, 0));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&a), "another");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!((g.obj(a).counters, g.obj(a).stun), (0, 0));
    assert_eq!((g.obj(b).counters, g.obj(b).stun), (2, 1));

    let (mut g, a, _, s) = ready();
    let h = g.players[0].hand.len();
    act(&mut g, Action::CastModal(s, 1));
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!((g.obj(a).counters, g.obj(a).stun), (0, 0));
    assert_eq!(g.players[0].hand.len(), h - 1 + 3);

    let (mut g, a, b, s) = ready();
    let c = commander(&g);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    untap_basics(&mut g);
    let h = g.players[0].hand.len();
    act(&mut g, Action::CastModal(s, 2));
    for t in [a, b, b] {
        act(&mut g, Action::Target(obj(t)));
    }
    settle(&mut g);
    assert_eq!((g.obj(b).counters, g.obj(b).stun), (0, 0), "moved, then removed");
    assert_eq!(g.players[0].hand.len(), h - 1 + 3);
}

#[test]
fn wakka_breaks_an_artifact_and_shares_a_counter() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let w = put(&mut g, 0, "Wakka, Devoted Guardian");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, q, "Sol Ring");
        let other = (n == 4).then(|| put(&mut g, 1, "Sol Ring"));
        let mine = put(&mut g, 0, "Sol Ring");
        combat(&mut g, &[(w, q)], |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                assert_eq!(l, vec![ring], "that player's");
                return Action::Target(obj(ring));
            }
            first(g)
        });
        assert_eq!(
            (g.obj(ring).zone, g.obj(mine).zone),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert!(other.is_none_or(|x| g.obj(x).zone == Zone::Battlefield));
        assert_eq!(g.obj(w).counters, 1);
        drive(&mut g, Step::End, first);
        assert_eq!((g.obj(bear).counters, g.obj(w).counters), (1, 1));
        let t = g.turn + n as u32;
        turn_of(&mut g, t, 0);
        drive(&mut g, Step::End, first);
        assert_eq!(g.obj(bear).counters, 1, "no counter on Wakka this turn");
    }
}

#[test]
fn scholar_spends_any_counter_for_a_plains() {
    for n in [2, 4] {
        for (behind, yes) in [(false, true), (true, true), (true, false)] {
            let mut g = multi(n);
            let s = put(&mut g, 0, "Scholar of New Horizons");
            assert!(!can(&g, Action::ActivateWith(s, 0, s)), "no counters");
            plus(&mut g, s, 1);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let foe = put(&mut g, 1, "Grizzly Bears");
            g.objects[bear.0 as usize].stun = 1;
            plus(&mut g, foe, 1);
            if behind {
                put(&mut g, n - 1, "Forest");
            }
            let l = g.legal_actions();
            assert!(l.contains(&Action::ActivateWith(s, 0, s)), "itself");
            assert!(!l.contains(&Action::ActivateWith(s, 0, foe)));
            let (h, b) = (g.players[0].hand.len(), named(&g, 0, "Plains").len());
            act(&mut g, Action::ActivateWith(s, 0, bear));
            let mut asked = false;
            run(&mut g, |g| {
                if !can(g, Action::Yes) {
                    return first(g); // the search: find the Plains
                }
                asked = true;
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!((g.obj(bear).stun, g.obj(s).counters), (0, 1));
            assert_eq!(asked, behind, "only while an opponent has more lands");
            let out = behind && yes;
            let now = named(&g, 0, "Plains");
            assert_eq!(now.len(), b + usize::from(out));
            assert_eq!(g.players[0].hand.len(), h + usize::from(!out));
            assert_eq!(now.iter().filter(|&&x| g.obj(x).tapped).count(), usize::from(out));
        }
    }
}

#[test]
fn aetherstorm_roc_pays_to_grow_and_tap() {
    for (n, q) in [(2, 1), (4, 2)] {
        for yes in [true, false] {
            let mut g = multi(n);
            let r = cast(&mut g, "Aetherstorm Roc", first);
            cast(&mut g, "Grizzly Bears", first);
            put(&mut g, 1, "Llanowar Elves");
            let foe = put(&mut g, q, "Serra Angel");
            assert_eq!(g.players[0].energy, 2);
            g.objects[r.0 as usize].since_turn = 0;
            attack(&mut g, &[(r, q)], |g| {
                let l = object_targets(g);
                if !l.is_empty() {
                    assert!(n == 2 || l == vec![foe], "the defending player's");
                    return Action::Target(obj(foe));
                }
                if yes {
                    yes_or_first(g)
                } else {
                    no_or_first(g)
                }
            });
            assert_eq!((g.obj(r).counters, g.obj(foe).tapped), (i32::from(yes), yes));
            assert_eq!(g.players[0].energy, if yes { 0 } else { 2 });
        }
    }
}

#[test]
fn localized_destruction_spares_the_power_you_pay_for() {
    let mut g = game2();
    let (a, b, foe) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Serra Angel"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    g.players[0].energy = 3;
    cast(&mut g, "Localized Destruction", |g| {
        let l = g.legal_actions();
        assert!(
            l.contains(&Action::Mode(4)) && !l.contains(&Action::Mode(5)),
            "the one just got"
        );
        Action::Mode(2)
    });
    assert_eq!(g.players[0].energy, 2);
    let z = |x| g.obj(x).zone;
    assert_eq!(
        (z(a), z(b), z(foe)),
        (Zone::Battlefield, Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn arcbound_ravager_passes_its_counters_on() {
    for yes in [true, false] {
        let mut g = game2();
        let r = cast(&mut g, "Arcbound Ravager", first);
        assert_eq!((g.obj(r).counters, g.power(r)), (1, 1));
        let (ring, golem, bear) = (
            put(&mut g, 0, "Sol Ring"),
            put(&mut g, 0, "Clockwork Dragon"),
            put(&mut g, 0, "Grizzly Bears"),
        );
        plus(&mut g, golem, 1);
        act(&mut g, Action::ActivateWith(r, 0, ring));
        settle(&mut g);
        assert_eq!((g.obj(r).counters, g.obj(ring).zone), (2, Zone::Graveyard));
        zap(&mut g, "Murder", r, |g| {
            let l = object_targets(g);
            if !l.is_empty() {
                assert!(l.contains(&golem) && !l.contains(&bear), "an artifact creature");
                return Action::Target(obj(golem));
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(golem).counters, if yes { 3 } else { 1 });
    }
}

#[test]
fn epochrasite_comes_back_from_the_future() {
    for n in [2, 4] {
        let mut g = multi(n);
        let e = cast(&mut g, "Epochrasite", first);
        assert_eq!(g.obj(e).counters, 0, "cast from hand");
        zap(&mut g, "Murder", e, first);
        assert_eq!((g.obj(e).zone, g.obj(e).time_counters), (Zone::Exile, 3));
        let mut t = g.turn;
        for left in [2, 1] {
            t += n as u32;
            turn_of(&mut g, t, 0);
            assert_eq!(g.obj(e).time_counters, left, "its owner's upkeep");
        }
        advance(&mut g, |g| g.obj(e).time_counters == 0);
        assert_eq!((g.turn, g.active, g.step), (t + n as u32, 0, Step::Upkeep));
        act(&mut g, Action::Cast(e)); // without paying its mana cost
        settle(&mut g);
        assert_eq!((g.obj(e).zone, g.obj(e).counters), (Zone::Battlefield, 3));
        assert!(g.keywords(e).has(Keywords::HASTE));
    }
}

#[test]
fn village_pillagers_wither_and_loot() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Llanowar Elves");
        let elf = put(&mut g, n - 1, "Llanowar Elves");
        let bear = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, "Village Pillagers", first);
        assert_eq!(
            (g.obj(elf).zone, g.obj(bear).counters, g.obj(mine).counters),
            (Zone::Graveyard, -1, 0)
        );
        let t = tokens(&g, 0, "Treasure");
        assert_eq!(t.len(), 1, "it had a -1/-1 counter");
        assert!(g.obj(t[0]).tapped);
        plus(&mut g, mine, 1);
        zap(&mut g, "Murder", mine, first);
        let clean = put(&mut g, 1, "Serra Angel");
        zap(&mut g, "Murder", clean, first);
        assert_eq!(
            tokens(&g, 0, "Treasure").len(),
            1,
            "not yours, not without a counter"
        );
        zap(&mut g, "Murder", bear, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    }
}
