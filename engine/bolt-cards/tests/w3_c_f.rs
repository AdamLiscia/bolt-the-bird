//! Cards push 3, lane C_F (keyword triggers). Scripts in src/scripts/w3_c_f.rs. Helpers copied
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

#[test]
fn every_lane_w3_c_f_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_F_SCRIPTED {
        supported(name);
    }
    // Parked, their keyword built but something else missing:
    // Amphin Mutineer: [needs:token=4/3 blue Salamander Warrior] encore works.
    // Endless Foot Assault: [needs:token=1/1 black Ninja] squad works; its tokens enter attacking
    // each opponent.
    // Roadkill Rodney: [needs:token=Mutagen] squad works.
    // Ultron, Unlimited: [needs:token=2/2 colorless Robot Villain artifact] connive works.
    // Thrill-Kill Disciple: [needs:cost][needs:token=Junk] squad only takes a mana cost.
    // Ruthless Radrat: [needs:cost] squad only takes a mana cost ("exile four cards from your
    // graveyard").
    // Goddric, Cloaked Reveler: [needs:other] a static that replaces creature types ("is a Dragon")
    // and gives an activated ability while celebration holds.
    // Norman Osborn: [needs:zone-cast] his back face gives mayhem to cards in a graveyard, at their
    // mana cost.
    // Baron Helmut Zemo: [needs:copy][needs:cost] boast exiling black cards by their mana symbols,
    // then casting copies of them.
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

/// Casts `card` paying its squad cost `n` times, answering with `f`, and resolves everything.
fn squad_with(g: &mut Game, card: ObjId, n: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, n));
    run(g, f);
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

/// Attacks `q` with each of `who`, then finishes declaring.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    to_attacks(g);
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- Squad ----

#[test]
fn arco_flagellant_brings_a_copy_per_payment_at_2_and_4_seats() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Arco-Flagellant");
        squad_with(&mut g, c, 3, first);
        assert_eq!(tokens(&g, 0, "Arco-Flagellant").len(), 3, "{n} seats");
        // Pay 3 life: indestructible.
        let k = life(&g)[0];
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(life(&g)[0], k - 3);
        assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
        assert!(!g
            .keywords(tokens(&g, 0, "Arco-Flagellant")[0])
            .has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn squad_unpaid_brings_nothing() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Arco-Flagellant");
    squad_with(&mut g, c, 0, first);
    assert_eq!(named(&g, 0, "Arco-Flagellant"), vec![c]);
}

#[test]
fn squad_is_offered_only_as_often_as_it_can_be_paid() {
    let mut g = game_with(2, 1); // five lands: {2}{B} and one {2}
    let c = hand(&mut g, 0, "Arco-Flagellant");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 1)));
    assert!(!l.contains(&Action::CastX(c, 2)));
}

#[test]
fn a_blinked_squad_creature_brings_nothing_again() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Arco-Flagellant");
    squad_with(&mut g, c, 1, first);
    let e = hand(&mut g, 0, "Ephemerate");
    cast_with(&mut g, e, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Arco-Flagellant").len(), 1);
}

#[test]
fn a_squad_creature_killed_in_response_still_brings_its_copies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gary Clone");
    act(&mut g, Action::CastX(c, 2));
    while g.obj(c).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "the squad trigger waits");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Gary Clone").len(), 2);
}

#[test]
fn squad_under_torpor_orb_brings_nothing() {
    let mut g = game2();
    put(&mut g, 1, "Torpor Orb");
    let c = hand(&mut g, 0, "Gary Clone");
    squad_with(&mut g, c, 2, first);
    assert_eq!(named(&g, 0, "Gary Clone"), vec![c]);
}

#[test]
fn gary_clone_pumps_every_gary_clone_you_control() {
    let mut g = game2();
    let a = put(&mut g, 0, "Gary Clone");
    let b = put(&mut g, 0, "Gary Clone");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Gary Clone");
    attack(&mut g, &[a], 1);
    settle(&mut g);
    let p: Vec<i32> = [a, b, bear, theirs].iter().map(|&c| g.power(c)).collect();
    assert_eq!(p, [2, 2, 2, 1]);
}

#[test]
fn imperial_hullbreachers_battle_cry_pumps_the_other_attackers() {
    let mut g = game2();
    let c = put(&mut g, 0, "Imperial Hullbreachers");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[c, bear], 1);
    settle(&mut g);
    assert_eq!((g.power(c), g.power(bear), g.power(home)), (2, 3, 2));
    let mut g = game2();
    let h = hand(&mut g, 0, "Imperial Hullbreachers");
    squad_with(&mut g, h, 1, first);
    let t = tokens(&g, 0, "Imperial Hullbreachers");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn powder_ganger_and_its_copies_each_destroy_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Manalith");
    let c = hand(&mut g, 0, "Powder Ganger");
    let mut left = vec![b, a];
    squad_with(&mut g, c, 1, |g| match left.pop() {
        Some(x) if object_targets(g).contains(&x) => Action::Target(Target::Object(x)),
        _ => first(g),
    });
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    // "Up to one": with none chosen it still resolves.
    let d = hand(&mut g, 0, "Powder Ganger");
    squad_with(&mut g, d, 0, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
}

#[test]
fn securitron_squadron_puts_a_counter_on_each_creature_token() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Securitron Squadron");
    squad_with(&mut g, c, 1, first);
    let t = tokens(&g, 0, "Securitron Squadron")[0];
    // The original's trigger and the token's own both see the token enter.
    assert_eq!((g.obj(c).counters, g.obj(t).counters), (0, 2));
    // A nontoken creature gets nothing.
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(bear).counters, 0);
}

#[test]
fn sicarian_infiltrator_draws_for_each_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sicarian Infiltrator");
    let h = hand_len(&g, 0);
    squad_with(&mut g, c, 2, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 3);
}

#[test]
fn space_marine_devastator_destroys_up_to_one_artifact_or_enchantment() {
    let mut g = game2();
    let a = put(&mut g, 1, "Mass Hysteria");
    let c = hand(&mut g, 0, "Space Marine Devastator");
    squad_with(&mut g, c, 1, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(named(&g, 0, "Space Marine Devastator").len(), 2);
}

#[test]
fn ultramarines_honour_guard_pump_each_other() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ultramarines Honour Guard");
    squad_with(&mut g, c, 2, first);
    let all = named(&g, 0, "Ultramarines Honour Guard");
    assert_eq!(all.len(), 3);
    for x in all {
        assert_eq!((g.power(x), g.toughness(x)), (4, 4));
    }
}

#[test]
fn vanguard_suppressor_draws_on_combat_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Vanguard Suppressor");
        attack(&mut g, &[c], far(n));
        let (hands, mut want): (Vec<usize>, _) = ((0..n).map(|p| hand_len(&g, p)).collect(), life(&g));
        advance(&mut g, |g| g.step == Step::Main2);
        want[far(n)] -= 3;
        assert_eq!(life(&g), want, "{n} seats");
        let now: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
        assert_eq!(now[0], hands[0] + 1);
        assert_eq!(now[1..], hands[1..]);
    }
}

#[test]
fn wasteland_raider_makes_each_player_sacrifice_a_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let kept: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Alpine Grizzly")).collect();
        let c = hand(&mut g, 0, "Wasteland Raider");
        squad_with(&mut g, c, 0, |g| {
            let l = g.legal_actions();
            bears
                .iter()
                .map(|&b| Action::Pick(b))
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        for &b in &bears {
            assert_eq!(g.obj(b).zone, Zone::Graveyard, "{n} seats");
        }
        for &b in &kept {
            assert_eq!(g.obj(b).zone, Zone::Battlefield, "one each");
        }
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
}

#[test]
fn zephyrim_can_pay_squad_with_its_miracle_cost() {
    let mut g = game_with(2, 1); // five lands: miracle {1}{W} and one squad {2}
    let z = g.add_card(0, cid("Zephyrim"), Zone::Library);
    let mut guard = 0; // on through the opponent's turn to the draw step
    while g.obj(z).zone != Zone::Battlefield || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = [Action::CastAlternative(z), Action::Yes, Action::Amount(1)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                l[0]
            });
        act(&mut g, a);
    }
    assert_eq!(tokens(&g, 0, "Zephyrim").len(), 1);
    // Cast normally for {3}{W} it has squad too.
    let mut g = game2();
    let z = hand(&mut g, 0, "Zephyrim");
    squad_with(&mut g, z, 2, first);
    assert_eq!(tokens(&g, 0, "Zephyrim").len(), 2);
}

// ---- The hooks and existing cards ----

/// Other lanes' cards built with this lane's pieces, which open its gate as its own do: "return a
/// creature card from your graveyard to the battlefield".
const BORROWERS: &[&str] = &[
    "Sauron, Lord of the Rings",
    "Fatal Push",                          // w5_mm: revolt
    "Boros Elite",                         // w5 ag/ah/ai
    "Exquisite Huntmaster",                // w5 ag/ah/ai
    "Infernal Captor",                     // w5 ag/ah/ai
    "Kinsbaile Courier",                   // w5 ag/ah/ai
    "Pegasus Guardian // Rescue the Foal", // w5 ag/ah/ai
    "General Thunderbolt Ross",            // w5 ag/ah/ai
    "Rakshasa Gravecaller",                // w5 ag/ah/ai
    "Nesting Dovehawk",                    // w5_pe
    "Lost Days",                           // w5_se
    "Insectoid Exterminator",              // w5_sd: disappear = revolt
    "Michelangelo, Game Master",           // w5_sd
    "Lord Dregg, Insect Invader",          // w5_sd
    "Foot Mystic",                         // w5_sd
    "Temporal Cleansing",                  // w5_sd
    // Push 5 card lanes that borrow this lane's pieces.
    "Fell Stinger",                // w5_d: exploit
    "Rot-Tide Gargantua",          // w5_h: exploit
    "Hidden Stockpile",            // w5_l: revolt
    "Deadeye Harpooner",           // w5_m: revolt
    "Captain America, Skybound",   // w5_n: a W3cF trigger
    "Repository Skaab",            // w5_o: exploit
    "Firemane Avenger",            // w5_p: battalion
    "Mouse Trapper",               // w5_q: valiant
    "Archpriest of Shadows",       // w5_r: backup
    "Endless Foot Assault",        // w5_t: squad
    "Roadkill Rodney",             // w5_t: squad
    "Amphin Mutineer",             // w5_t: encore
    "The Prydwen, Steel Flagship", // w5_t: an artifact-entered static
    "Torens, Fist of the Angels",  // w5_t: training
    "Ultron, Unlimited",           // w5_t: a W3cF trigger
    "Galadhrim Brigade",           // w5_u: squad
    "Ash, Party Crasher",          // w5_w: celebration
    "Saiba Cryptomancer",          // w5_w: backup
    "Boon-Bringer Valkyrie",       // w5_y: backup
    "Falcon, Joaquin Torres",      // w5_aa
    "Gloomfang Mauler",            // w5_aa
    "Elvish Dreadlord",            // w5_ac
    "Haazda Marshal",              // w5_ac
    "Qarsi Sadist",                // w5_ae: exploit
    "Vulturous Aven",              // w5_af: exploit
    "Renegade Rallier",            // w5_af: revolt
    "West Wind Avatar",            // w5_branch: disappear = revolt
    // Their grown tokens: The Prydwen's Human Knight (an artifact-entered static) and Torens's
    // Human Soldier (training).
    "Human Knight",
    "Human Soldier",
];

/// Whether `name` has this lane's pieces.
fn uses_lane(name: &str) -> bool {
    bolt_cards::scripts::W3_C_F_SCRIPTED.contains(&name) || BORROWERS.contains(&name)
}

/// A game of random existing cards (none with this lane's pieces) played by a seeded picker, with this
/// lane's gate as it is (`on` false) or forced open; what was offered and done at each step.
fn played(n: usize, seed: u64, on: bool) -> Vec<String> {
    let pool = set("CMD").unwrap();
    let cards: Vec<usize> = (0..pool.defs.len())
        .filter(|&i| pool.supported[i] && !pool.defs[i].token && !uses_lane(&pool.defs[i].name))
        .collect();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(cid);
    let mut x = seed;
    let mut roll = |k: usize| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) as usize % k
    };
    let decks: Vec<Vec<usize>> = (0..n)
        .map(|_| {
            (0..99)
                .map(|i| {
                    if i % 5 < 2 {
                        lands[roll(5)]
                    } else {
                        cards[roll(cards.len())]
                    }
                })
                .collect()
        })
        .collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let cmd = vec![vec![cid("Bello, Bard of the Brambles")]; n];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(pool.defs.clone(), &decks, &cmd, options, seed, 0);
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            put(&mut g, p, land);
            put(&mut g, p, land);
        }
    }
    assert!(!g.w3cf.on, "no existing card opens the gate");
    g.w3cf.on = on;
    let mut log = Vec::new();
    while !g.is_over() && log.len() < 400 {
        let l = g.legal_actions();
        // Rather act than pass, or the game is all passing.
        let mut a = l[roll(l.len())];
        if a == Action::PassPriority {
            a = l[roll(l.len())];
        }
        log.push(format!("{:?} {:?} {l:?} {a:?} {:?}", g.pending, g.step, life(&g)));
        if g.apply(a).is_err() {
            log.push("refused".into()); // an unpayable announcement, rolled back
        }
    }
    log
}

#[test]
fn existing_cards_play_the_same_with_the_hooks_on() {
    // The decks are drawn from the whole pool, so every new card deals other ones, and now and then a
    // game is over early. Every game is compared; three of each size have to be long ones.
    for n in [2, 4] {
        let mut long = 0;
        for seed in 1..=10 {
            let (off, on) = (played(n, seed, false), played(n, seed, true));
            for (i, (a, b)) in off.iter().zip(&on).enumerate() {
                assert_eq!(a, b, "{n} seats, seed {seed}, step {i}");
            }
            assert_eq!(off.len(), on.len(), "{n} seats, seed {seed}");
            long += usize::from(off.len() > 100);
            if long == 3 {
                break;
            }
        }
        assert_eq!(long, 3, "{n} seats: games of more than 100 steps");
    }
}

/// Everything on the table and what's offered, as text.
fn table(g: &Game) -> String {
    let objects: Vec<_> = g
        .objects
        .iter()
        .map(|o| (o.id, o.def, o.zone, o.controller, o.tapped, o.counters, o.damage))
        .collect();
    let live: Vec<_> = (0..g.n_players())
        .flat_map(|p| g.permanents(p))
        .map(|c| (c, g.power(c), g.toughness(c), format!("{:?}", g.keywords(c))))
        .collect();
    let now = (g.pending, g.step, g.turn, life(g), g.legal_actions());
    format!("{now:?} {objects:?} {live:?}")
}

/// Player 0 does `a`, which has to be legal; what follows is answered with `f`, else the first
/// legal action. Every state on the way goes to `log`.
fn note(g: &mut Game, log: &mut Vec<String>, a: Action, mut f: impl FnMut(&Game) -> Option<Action>) {
    assert!(g.legal_actions().contains(&a), "{a:?} at {:?}", g.pending);
    act(g, a);
    log.push(table(g));
    run(g, |g| {
        log.push(table(g));
        f(g).filter(|a| g.legal_actions().contains(a)).unwrap_or(first(g))
    });
    log.push(table(g));
}

/// Existing cards that each reach one of this lane's hooks (game/w3c_f.rs), at `n` seats.
fn tour(n: usize, on: bool) -> Vec<String> {
    let mut g = game_with(n, 12);
    g.multi_combat = n > 2;
    g.w3cf.on = on;
    let mut log = Vec::new();
    let at = |t| move |_: &Game| Some(Action::Target(Target::Object(t)));
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Llanowar Elves");
    let far = far(n);
    let wall = put(&mut g, far, "Llanowar Elves");
    // A target chosen (valiant's hook), then a copy of the spell (demonstrate's).
    let s = hand(&mut g, 0, "Shock");
    let copy = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(Target::Player(far)));
    note(&mut g, &mut log, Action::Cast(copy), at(s));
    let s = hand(&mut g, 0, "Expedite");
    note(&mut g, &mut log, Action::Cast(s), at(bear));
    // A creature sacrificed and gone; lands discarded.
    let s = hand(&mut g, 0, "Village Rites");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| *a == Action::CastWith(s, elf) || *a == Action::Cast(s))
        .unwrap();
    note(&mut g, &mut log, a, |_| Some(Action::Pick(elf)));
    let s = hand(&mut g, 0, "Faithless Looting");
    note(&mut g, &mut log, Action::Cast(s), |_| None);
    // An additional cost paid any number of times, no squad.
    let s = hand(&mut g, 0, "Everflowing Chalice");
    note(&mut g, &mut log, Action::CastX(s, 2), |_| None);
    // A creature spell copied, its copy a token.
    let engine = put(&mut g, 0, "Lithoform Engine");
    let jug = hand(&mut g, 0, "Juggernaut");
    act(&mut g, Action::Cast(jug));
    note(&mut g, &mut log, Action::Activate(engine, 2), at(jug));
    assert_eq!(named(&g, 0, "Juggernaut").len(), 2);
    // Convoke, an ability of a card in a graveyard, and connive.
    for land in ["Plains", "Swamp", "Mountain"] {
        for _ in 0..8 {
            put(&mut g, 0, land); // the generic costs above may have used up a color
        }
    }
    let s = hand(&mut g, 0, "Conclave Tribunal");
    note(&mut g, &mut log, Action::Cast(s), at(wall));
    let bones = graveyard(&mut g, 0, "Reassembling Skeleton");
    note(&mut g, &mut log, Action::Activate(bones, 0), |_| None);
    let bird = put(&mut g, 0, "Ledger Shredder");
    for _ in 0..2 {
        let s = hand(&mut g, 0, "Expedite");
        note(&mut g, &mut log, Action::Cast(s), at(bird));
    }
    // The legend rule.
    for _ in 0..2 {
        put(&mut g, 0, "Ms. Bumbleflower");
    }
    let s = hand(&mut g, 0, "Expedite");
    note(&mut g, &mut log, Action::Cast(s), at(bear));
    assert_eq!(named(&g, 0, "Ms. Bumbleflower").len(), 1);
    // What a search guesses for each player.
    for viewer in 0..n {
        let mut h = g.clone();
        h.determinize(viewer, 5);
        log.push(table(&h));
    }
    // Attacks that have to be made, blocks, combat damage, the end step, and the turns after.
    for _ in 0..n {
        put(&mut g, far, "Llanowar Elves");
    }
    let turn = g.turn;
    let mut hit = false;
    while g.turn < turn + n as u32 + 1 {
        let l = g.legal_actions();
        let attack = |a: &&Action| match n {
            2 => matches!(a, Action::Attack(_)),
            _ => matches!(a, Action::AttackPlayer(_, q) if *q == far),
        };
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(0) => *l.iter().find(attack).unwrap_or(&l[l.len() - 1]),
            Pending::DeclareAttackers(_) if l.contains(&Action::FinishAttacks) => Action::FinishAttacks,
            _ => l[0],
        };
        act(&mut g, a);
        log.push(table(&g));
        hit |= g.players[far].life < 36;
    }
    assert!(hit, "combat damage was dealt");
    log
}

#[test]
fn each_hook_leaves_existing_cards_as_they_were() {
    for n in [2, 4] {
        let (off, on) = (tour(n, false), tour(n, true));
        assert_eq!(off.len(), on.len());
        for (i, (a, b)) in off.iter().zip(&on).enumerate() {
            assert!(a == b, "{n} seats, state {i}:\n{a}\n{b}");
        }
    }
}

#[test]
fn only_this_lanes_cards_open_its_gate() {
    let pool = set("CMD").unwrap();
    let mut g = game_with(2, 0);
    for i in (0..pool.defs.len()).filter(|&i| !uses_lane(&pool.defs[i].name)) {
        g.add_card(0, i, Zone::Library);
        assert!(!g.w3cf.on, "{}", pool.defs[i].name);
    }
    g.add_card(0, cid(bolt_cards::scripts::W3_C_F_SCRIPTED[0]), Zone::Library);
    assert!(g.w3cf.on);
    for name in BORROWERS {
        let mut g = game_with(2, 0);
        for i in (0..pool.defs.len()).filter(|&i| pool.defs[i].name == *name) {
            g.add_card(0, i, Zone::Library);
        }
        assert!(g.w3cf.on, "{name}");
    }
}

// ---- Valiant ----

/// `p` casts `spell` from hand at `c`, passing for anyone else until it can; everything resolves
/// with `f` answering what isn't that target.
fn cast_at(g: &mut Game, p: usize, spell: &str, c: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let s = hand(g, p, spell);
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(s));
    run(g, |g| {
        let t = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&t) {
            t
        } else {
            f(g)
        }
    });
}

#[test]
fn seedglaive_mentor_triggers_once_each_turn_for_its_controllers_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Seedglaive Mentor");
        cast_at(&mut g, far(n), "Expedite", c, first); // an opponent's spell
        assert_eq!(g.obj(c).counters, 0, "{n} seats");
        cast_at(&mut g, 0, "Expedite", c, first);
        assert_eq!(g.obj(c).counters, 1);
        cast_at(&mut g, 0, "Expedite", c, first); // the second time this turn
        assert_eq!(g.obj(c).counters, 1);
        turn_of(&mut g, 1);
        cast_at(&mut g, 0, "Expedite", c, first); // another turn, an opponent's
        assert_eq!(g.obj(c).counters, 2);
    }
}

#[test]
fn a_stolen_mentor_is_targeted_by_its_new_controller() {
    // "you control" is whoever controls the creature; the trigger is theirs.
    let mut g = game2();
    let c = put(&mut g, 1, "Seedglaive Mentor");
    cast_at(&mut g, 0, "Expedite", c, first);
    assert_eq!(g.obj(c).counters, 0);
    g.objects[c.0 as usize].controller = 0;
    cast_at(&mut g, 0, "Expedite", c, first);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn a_valiant_trigger_resolves_before_the_spell() {
    let mut g = game2();
    let c = put(&mut g, 0, "Seedglaive Mentor");
    let s = hand(&mut g, 0, "Expedite");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(Target::Object(c)));
    while g.obj(c).counters == 0 {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.items.iter().any(|i| i.source == s), "Expedite waits below it");
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn emberheart_challenger_exiles_a_card_playable_this_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Emberheart Challenger");
    let top = *g.players[0].library.last().unwrap();
    cast_at(&mut g, 0, "Expedite", c, first);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    let playable = |g: &Game| g.legal_actions().contains(&Action::PlayLand(top));
    assert!(playable(&g));
    // Prowess, too, for the noncreature spell.
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    turn_of(&mut g, 0);
    assert!(!playable(&g) && g.obj(top).zone == Zone::Exile);
}

#[test]
fn flowerfoot_swordmaster_pumps_your_mice() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Flowerfoot Swordmaster");
    let kicked = g
        .legal_actions()
        .into_iter()
        .find(|a| *a != Action::Cast(c) && format!("{a:?}").contains(&format!("{c:?}")))
        .expect("offspring is offered");
    act(&mut g, kicked);
    settle(&mut g);
    let token = tokens(&g, 0, "Flowerfoot Swordmaster")[0];
    let theirs = put(&mut g, 1, "Seedglaive Mentor");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert_eq!((g.power(token), g.toughness(token)), (1, 1));
    cast_at(&mut g, 0, "Expedite", c, first);
    assert_eq!(
        [g.power(c), g.power(token), g.power(theirs), g.power(elf)],
        [2, 2, 3, 1]
    );
}

#[test]
fn heartfire_hero_hits_each_opponent_for_its_last_power() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Heartfire Hero");
        cast_at(&mut g, 0, "Expedite", c, first);
        assert_eq!(g.power(c), 2);
        let before = life(&g);
        cast_at(&mut g, far(n), "Murder", c, first);
        let after = life(&g);
        assert_eq!(after[0], before[0]);
        for q in 1..n {
            assert_eq!(after[q], before[q] - 2, "seat {q} of {n}");
        }
    }
}

#[test]
fn nettle_guard_gets_tougher_and_breaks_an_artifact() {
    let mut g = game2();
    let c = put(&mut g, 0, "Nettle Guard");
    let ring = put(&mut g, 1, "Sol Ring");
    cast_at(&mut g, 0, "Expedite", c, first);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(
        (g.obj(c).zone, g.obj(ring).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn veteran_guardmouse_gains_first_strike_and_scries() {
    let mut g = game2();
    let c = put(&mut g, 0, "Veteran Guardmouse");
    let mut scried = false;
    cast_at(&mut g, 0, "Expedite", c, |g| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        first(g)
    });
    assert!(scried);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE));
}

#[test]
fn whiskerquill_scribe_may_discard_to_draw() {
    let mut g = game2();
    let c = put(&mut g, 0, "Whiskerquill Scribe");
    let junk = hand(&mut g, 0, "Shock");
    let n = hand_len(&g, 0);
    cast_at(&mut g, 0, "Expedite", c, |g| {
        let l = g.legal_actions();
        [Action::Discard(junk), Action::Pick(junk), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1); // the loot is even; Expedite drew
    turn_of(&mut g, 0);
    let (n, bin) = (hand_len(&g, 0), g.players[0].graveyard.len());
    cast_at(&mut g, 0, "Expedite", c, no_or_first);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.players[0].graveyard.len(), bin + 1); // Expedite alone
}

/// Puts `name` on top of player 0's library.
fn on_top(g: &mut Game, name: &str) -> ObjId {
    g.add_card(0, cid(name), Zone::Library)
}

#[test]
fn whiskervale_forerunner_puts_a_small_creature_onto_the_battlefield_on_your_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Whiskervale Forerunner");
    let elf = on_top(&mut g, "Llanowar Elves");
    let big = on_top(&mut g, "Whiskervale Forerunner");
    let mut offered = Vec::new();
    cast_at(&mut g, 0, "Expedite", c, |g| {
        let l = g.legal_actions();
        offered.extend(l.iter().copied().filter(|a| matches!(a, Action::Pick(_))));
        *l.iter()
            .find(|a| matches!(a, Action::Pick(_) | Action::Yes))
            .unwrap_or(&l[0])
    });
    assert_eq!(offered, vec![Action::Pick(elf)]); // mana value 3 or less only
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    let at = g.players[0].library.iter().position(|&x| x == big).unwrap();
    assert!(at < 5, "the rest go to the bottom");
}

#[test]
fn whiskervale_forerunner_gives_the_card_to_hand_otherwise() {
    // Declined on your own turn, and with no choice on another player's.
    for seat in [0, 1] {
        let mut g = game2();
        let c = put(&mut g, 0, "Whiskervale Forerunner");
        turn_of(&mut g, seat);
        let elf = on_top(&mut g, "Llanowar Elves");
        let mut asked = false;
        cast_at(&mut g, 0, "Expedite", c, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                asked = true;
                return Action::No;
            }
            *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
        });
        assert_eq!(asked, seat == 0);
        assert_eq!(g.obj(elf).zone, Zone::Hand);
    }
}

#[test]
fn whiskervale_forerunner_may_reveal_nothing() {
    let mut g = game2();
    let c = put(&mut g, 0, "Whiskervale Forerunner");
    let elf = on_top(&mut g, "Llanowar Elves");
    cast_at(&mut g, 0, "Expedite", c, no_or_first);
    assert_eq!(g.obj(elf).zone, Zone::Library);
}

// ---- Celebration and revolt ----

/// Casts `name` from player 0's hand and resolves everything.
fn cast_new(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, first);
    c
}

/// Passes to `step` of this turn, then resolves what triggers there, answering with `f`.
fn to_step(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareAttackers(_) => g.legal_actions()[0], // one that has to attack
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
    run(g, f);
}

#[test]
fn armory_mice_count_nonland_permanents_that_entered_under_your_control() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let theirs = put(&mut g, 1, "Armory Mice");
    let elf = cast_new(&mut g, "Llanowar Elves");
    let land = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(land)); // lands don't count
    assert_eq!(g.toughness(mice), 1);
    cast_at(&mut g, 0, "Murder", elf, first); // what entered may be gone
    cast_new(&mut g, "Sol Ring");
    assert_eq!((g.power(mice), g.toughness(mice)), (3, 3));
    assert_eq!(g.toughness(theirs), 1);
    turn_of(&mut g, 1);
    assert_eq!(g.toughness(mice), 1);
}

#[test]
fn armory_mice_count_themselves() {
    let mut g = game2();
    let mice = cast_new(&mut g, "Armory Mice");
    assert_eq!(g.toughness(mice), 1);
    cast_new(&mut g, "Llanowar Elves");
    assert_eq!(g.toughness(mice), 3);
}

#[test]
fn raging_battle_mouse_celebrates_at_combat() {
    for celebrate in [true, false] {
        let mut g = game2();
        let mouse = put(&mut g, 0, "Raging Battle Mouse");
        let theirs = put(&mut g, 1, "Llanowar Elves");
        let elf = cast_new(&mut g, "Llanowar Elves");
        if celebrate {
            cast_new(&mut g, "Sol Ring");
        }
        let mut offered = Vec::new();
        to_step(&mut g, Step::BeginCombat, |g| {
            offered.extend(object_targets(g));
            pick(vec![Target::Object(elf)])(g)
        });
        assert_eq!(g.power(elf), if celebrate { 2 } else { 1 });
        assert_eq!(offered.contains(&mouse), celebrate);
        assert!(!offered.contains(&theirs));
    }
}

#[test]
fn raging_battle_mouse_makes_your_second_spell_cheaper() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Raging Battle Mouse");
    put(&mut g, 0, "Forest");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_new(&mut g, "Llanowar Elves");
    assert!(
        g.legal_actions().contains(&Action::Cast(ring)),
        "free as the second"
    );
    cast_with(&mut g, ring, first);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

#[test]
fn solemn_recruit_grows_only_when_a_permanent_left_under_your_control() {
    for (owner, n) in [(0, 1), (1, 0)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Solemn Recruit");
        let elf = put(&mut g, owner, "Llanowar Elves");
        cast_at(&mut g, 0, "Murder", elf, first);
        to_step(&mut g, Step::End, first);
        assert_eq!(g.obj(c).counters, n, "owner {owner}");
        turn_of(&mut g, 0);
        to_step(&mut g, Step::End, first);
        assert_eq!(g.obj(c).counters, n, "nothing left on this turn");
    }
}

#[test]
fn revolt_follows_who_controlled_the_permanent() {
    let mut g = game2();
    let c = put(&mut g, 0, "Solemn Recruit");
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].controller = 1; // yours, but theirs as it left
    cast_at(&mut g, 0, "Murder", elf, first);
    to_step(&mut g, Step::End, first);
    assert_eq!(g.obj(c).counters, 0);
}

#[test]
fn revolt_doesnt_trigger_on_other_players_turns() {
    let mut g = game2();
    let c = put(&mut g, 0, "Solemn Recruit");
    let elf = put(&mut g, 0, "Llanowar Elves");
    turn_of(&mut g, 1);
    cast_at(&mut g, 1, "Murder", elf, first);
    to_step(&mut g, Step::End, first);
    assert_eq!(g.obj(c).counters, 0);
}

#[test]
fn call_for_unity_grows_your_creatures() {
    let mut g = game2();
    let u = put(&mut g, 0, "Call for Unity");
    let bear = put(&mut g, 0, "Armory Mice");
    let theirs = put(&mut g, 1, "Armory Mice");
    for (turn, k) in [(3, 1), (5, 2)] {
        if turn > 3 {
            turn_of(&mut g, 0);
        }
        let elf = put(&mut g, 0, "Llanowar Elves");
        cast_at(&mut g, 0, "Murder", elf, first);
        to_step(&mut g, Step::End, first);
        assert_eq!(g.obj(u).kind_counters, k);
        assert_eq!((g.power(bear), g.toughness(bear)), (3 + k, 1 + k));
        assert_eq!(g.power(theirs), 3);
    }
}

/// Aid from the Cowl with `top` on top, after a revolt; answers each yes/no from `say`. Where the
/// card went, whether it's on the bottom, and how many times player 0 was asked.
fn cowl(top: &str, say: &[Action]) -> (Zone, bool, usize) {
    let mut g = game2();
    put(&mut g, 0, "Aid from the Cowl");
    let elf = put(&mut g, 0, "Llanowar Elves");
    cast_at(&mut g, 0, "Murder", elf, first);
    let c = on_top(&mut g, top);
    let mut asked = 0;
    to_step(&mut g, Step::End, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            asked += 1;
            say[asked - 1]
        } else {
            first(g)
        }
    });
    (g.obj(c).zone, g.players[0].library.first() == Some(&c), asked)
}

#[test]
fn aid_from_the_cowl_puts_a_permanent_or_bottoms_the_card() {
    use Action::{No, Yes};
    assert_eq!(cowl("Sol Ring", &[Yes]), (Zone::Battlefield, false, 1));
    assert_eq!(cowl("Plains", &[Yes]), (Zone::Battlefield, false, 1));
    // Not put onto the battlefield: it may go on the bottom instead (its ruling).
    assert_eq!(cowl("Sol Ring", &[No, Yes]), (Zone::Library, true, 2));
    assert_eq!(cowl("Sol Ring", &[No, No]), (Zone::Library, false, 2));
    assert_eq!(cowl("Murder", &[Yes]), (Zone::Library, true, 1));
    assert_eq!(cowl("Murder", &[No]), (Zone::Library, false, 1));
}

// ---- Exploit ----

/// Answers exploit by sacrificing `c`, `Yes` to a may, else the first legal action.
fn exploiting(c: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Pick(c), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn sidisi_exploits_a_creature_to_search() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Sidisi, Undead Vizier");
    let n = hand_len(&g, 0) - 1;
    let mut offered = Vec::new();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            offered = g.legal_actions();
        }
        exploiting(elf)(g)
    });
    assert!(offered.contains(&Action::Pick(c)) && offered.contains(&Action::No));
    assert!(!offered.contains(&Action::Pick(theirs)));
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn sidisi_may_decline_to_exploit() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Sidisi, Undead Vizier");
    let n = hand_len(&g, 0) - 1;
    cast_with(&mut g, c, no_or_first);
    assert_eq!(
        (g.obj(elf).zone, g.obj(c).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn sidisi_can_exploit_herself() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sidisi, Undead Vizier");
    let n = hand_len(&g, 0) - 1;
    cast_with(&mut g, c, exploiting(c));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn a_dead_sidisi_exploits_nothing_but_the_sacrifice_happens() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Sidisi, Undead Vizier");
    act(&mut g, Action::Cast(c));
    while g.obj(c).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(c)));
    let n = hand_len(&g, 0);
    run(&mut g, exploiting(elf));
    assert_eq!(
        (g.obj(c).zone, g.obj(elf).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(hand_len(&g, 0), n); // no search
}

#[test]
fn overcharged_amalgam_counters_a_spell() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = hand(&mut g, 1, "Murder");
    let bear = put(&mut g, 0, "Armory Mice");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Object(bear)));
    act(&mut g, Action::PassPriority);
    let c = hand(&mut g, 0, "Overcharged Amalgam"); // flash
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(elf), Action::Target(Target::Object(theirs))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(bear).zone, g.obj(elf).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn colonel_autumn_gives_other_legends_exploit() {
    let mut g = game2();
    let autumn = put(&mut g, 0, "Colonel Autumn");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    // A nonlegendary creature has no exploit.
    let mut asked = 0;
    let mice = hand(&mut g, 0, "Armory Mice");
    cast_with(&mut g, mice, |g| {
        asked += 1;
        first(g)
    });
    assert_eq!(asked, 0);
    let legend = hand(&mut g, 0, "Sidisi, Undead Vizier"); // her own exploit and Autumn's
    let mut exploits = 0;
    cast_with(&mut g, legend, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            exploits += 1;
            if l.contains(&Action::Pick(elf)) {
                return Action::Pick(elf);
            }
        }
        no_or_first(g)
    });
    assert_eq!(exploits, 2);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    for c in [autumn, mice, legend] {
        assert_eq!(g.obj(c).counters, 1);
    }
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn colonel_autumn_has_exploit() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Colonel Autumn");
    cast_with(&mut g, c, exploiting(elf));
    assert_eq!((g.obj(elf).zone, g.obj(c).counters), (Zone::Graveyard, 1));
}

// ---- Battalion ----

/// `n` Grizzly-sized attackers for player 0.
fn squadmates(g: &mut Game, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, 0, "Armory Mice")).collect()
}

#[test]
fn tajic_needs_two_other_attackers() {
    for (others, power) in [(1, 2), (2, 7)] {
        let mut g = game2();
        let tajic = put(&mut g, 0, "Tajic, Blade of the Legion");
        let mut who = squadmates(&mut g, others);
        who.push(tajic);
        attack(&mut g, &who, 1);
        settle(&mut g);
        assert_eq!(g.power(tajic), power, "{others} others");
    }
    // Two others attack without him: nothing.
    let mut g = game2();
    let tajic = put(&mut g, 0, "Tajic, Blade of the Legion");
    let who = squadmates(&mut g, 3);
    attack(&mut g, &who, 1);
    settle(&mut g);
    assert_eq!(g.power(tajic), 2);
}

#[test]
fn battalion_counts_attackers_at_different_players() {
    let mut g = multi(4);
    let tajic = put(&mut g, 0, "Tajic, Blade of the Legion");
    let others = squadmates(&mut g, 2);
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(tajic, 1));
    act(&mut g, Action::AttackPlayer(others[0], 2));
    act(&mut g, Action::AttackPlayer(others[1], 3));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.power(tajic), 7);
}

#[test]
fn frontline_medic_shields_your_creatures() {
    let mut g = game2();
    let medic = put(&mut g, 0, "Frontline Medic");
    let home = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let mut who = squadmates(&mut g, 2);
    who.push(medic);
    attack(&mut g, &who, 1);
    settle(&mut g);
    for c in [medic, home, who[0]] {
        assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    }
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn frontline_medic_counters_only_x_spells() {
    // The opponent casts a spell without {X}: the Medic can't be activated at it.
    let mut g = game2();
    put(&mut g, 0, "Frontline Medic");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let medic = named(&g, 0, "Frontline Medic")[0];
    let m = hand(&mut g, 1, "Murder");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(elf)));
    act(&mut g, Action::PassPriority);
    assert!(!g.legal_actions().contains(&Action::Activate(medic, 0)));
    // An {X} spell with nothing left to pay {3} with is countered.
    let mut g = game_with(2, 0);
    let medic = put(&mut g, 0, "Frontline Medic");
    for land in ["Plains", "Island", "Island", "Island"] {
        put(&mut g, 1, land);
    }
    let fire = hand(&mut g, 1, "Sphinx's Revelation");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::CastX(fire, 1));
    act(&mut g, Action::PassPriority);
    let k = life(&g);
    act(&mut g, Action::Activate(medic, 0));
    run(&mut g, pick(vec![Target::Object(fire)]));
    assert_eq!(g.obj(medic).zone, Zone::Graveyard);
    assert_eq!(g.obj(fire).zone, Zone::Graveyard);
    assert_eq!(life(&g), k);
}

#[test]
fn legion_loyalist_makes_tokens_unable_to_block() {
    let mut g = game2();
    let goblin = put(&mut g, 0, "Legion Loyalist");
    let mut who = squadmates(&mut g, 2);
    who.push(goblin);
    // A creature token and a creature card on the other side.
    let card = put(&mut g, 1, "Seedglaive Mentor");
    let token = put(&mut g, 1, "Seedglaive Mentor");
    g.objects[token.0 as usize].copy_token = true;
    attack(&mut g, &who, 1);
    settle(&mut g);
    assert!(g.keywords(who[0]).has(Keywords::FIRST_STRIKE));
    assert!(g.keywords(who[0]).has(Keywords::TRAMPLE));
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    let blocks = |b: ObjId| {
        l.iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == b))
    };
    assert!(blocks(card) && !blocks(token));
}

#[test]
fn paladin_elizabeth_taggerdy_brings_a_creature_attacking_the_chosen_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let paladin = put(&mut g, 0, "Paladin Elizabeth Taggerdy");
        let mut who = squadmates(&mut g, 2);
        who.push(paladin);
        let small = hand(&mut g, 0, "Seedglaive Mentor"); // mana value 3, her power
        let huge = hand(&mut g, 0, "Sidisi, Undead Vizier"); // 5
        let cards = hand_len(&g, 0);
        attack(&mut g, &who, 1);
        let mut offered = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            offered.extend(l.clone());
            [Action::Pick(small), Action::ChoosePlayer(far(n))]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert!(!offered.contains(&Action::Pick(huge)));
        assert_eq!(hand_len(&g, 0), cards); // one drawn, one put
        assert_eq!(g.obj(small).zone, Zone::Battlefield);
        assert!(g.obj(small).tapped);
        assert!(g.combat.as_ref().unwrap().attackers.contains(&small));
        assert_eq!(g.defending_player(small), far(n), "{n} seats");
        // The damage: the Mentor's 3 at the far player, the others' 9 at seat 1.
        let before = life(&g);
        to_step(&mut g, Step::EndCombat, first);
        let after = life(&g);
        for q in 1..n {
            let hit = if q == 1 { 9 } else { 0 } + if q == far(n) { 3 } else { 0 };
            assert_eq!(before[q] - after[q], hit, "seat {q} of {n}");
        }
    }
}

#[test]
fn sentinel_sarah_lyons_counts_artifacts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let sarah = put(&mut g, 0, "Sentinel Sarah Lyons");
        let mut who = squadmates(&mut g, 2);
        who.push(sarah);
        put(&mut g, 0, "Sol Ring"); // there since before this turn
        assert_eq!(g.power(sarah), 4);
        cast_new(&mut g, "Sol Ring");
        assert_eq!((g.power(sarah), g.toughness(who[0])), (6, 3));
        let before = life(&g);
        attack(&mut g, &who, 1);
        run(&mut g, pick(vec![Target::Player(far(n))]));
        let after = life(&g);
        for q in 0..n {
            assert_eq!(
                before[q] - after[q],
                if q == far(n) { 2 } else { 0 },
                "seat {q} of {n}"
            );
        }
        turn_of(&mut g, 1);
        assert_eq!(g.power(sarah), 4);
    }
}

#[test]
fn sontaran_general_goads_one_creature_of_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let general = put(&mut g, 0, "Sontaran General");
        let mut who = squadmates(&mut g, 2);
        who.push(general);
        let theirs: Vec<[ObjId; 2]> = (1..n)
            .map(|q| [0, 1].map(|_| put(&mut g, q, "Seedglaive Mentor")))
            .collect();
        let want: Vec<Target> = theirs.iter().map(|t| Target::Object(t[0])).collect();
        attack(&mut g, &who, 1);
        run(&mut g, pick(want));
        for t in &theirs {
            assert!(g.is_goaded(t[0]) && !g.is_goaded(t[1]));
        }
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            act(&mut g, Action::PassPriority);
        }
        let l = g.legal_actions();
        let blocks = |b: ObjId| {
            l.iter()
                .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == b))
        };
        assert!(blocks(theirs[0][1]) && !blocks(theirs[0][0]), "{n} seats");
        // Goaded through every opponent's turn, until your next one.
        for q in 1..n {
            turn_of(&mut g, q);
            assert!(theirs.iter().all(|t| g.is_goaded(t[0])), "seat {q}'s turn");
        }
        turn_of(&mut g, 0);
        assert!(theirs.iter().all(|t| !g.is_goaded(t[0])));
    }
}

#[test]
fn sontaran_general_may_goad_nothing() {
    let mut g = game2();
    let general = put(&mut g, 0, "Sontaran General");
    let mut who = squadmates(&mut g, 2);
    who.push(general);
    let theirs = put(&mut g, 1, "Seedglaive Mentor");
    attack(&mut g, &who, 1);
    run(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(&l[0])
    });
    assert!(!g.is_goaded(theirs));
}

// ---- Encore ----

/// Encores `name` from player 0's graveyard, answering with `f`; the tokens made.
fn encore(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> Vec<ObjId> {
    let c = graveyard(g, 0, name);
    act(g, Action::Activate(c, 0));
    assert_eq!(g.obj(c).zone, Zone::Exile);
    run(g, f);
    tokens(g, 0, name)
}

/// The attacks `c` may be declared for now.
fn attacks_of(g: &Game, c: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| match *a {
            Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
            _ => false,
        })
        .collect()
}

#[test]
fn encore_makes_a_token_for_each_opponent_that_must_attack_them() {
    for n in [2, 4] {
        let mut g = multi(n);
        let made = encore(&mut g, "Kangee's Lieutenant", first);
        assert_eq!(made.len(), n - 1, "{n} seats");
        assert!(made.iter().all(|&c| g.keywords(c).has(Keywords::HASTE)));
        to_attacks(&mut g);
        for (i, &c) in made.iter().enumerate() {
            let at = if n == 2 {
                Action::Attack(c)
            } else {
                Action::AttackPlayer(c, i + 1)
            };
            assert_eq!(attacks_of(&g, c), vec![at], "only the attack on its own opponent");
            assert!(!g.legal_actions().contains(&Action::FinishAttacks));
            act(&mut g, at);
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        for (i, &c) in made.iter().enumerate() {
            assert_eq!(g.defending_player(c), i + 1);
            // Each Lieutenant attacking pumps the attacking fliers.
            assert_eq!(g.power(c), 1 + (n as i32 - 1));
        }
        to_step(&mut g, Step::End, first);
        assert!(tokens(&g, 0, "Kangee's Lieutenant").is_empty(), "sacrificed");
    }
}

#[test]
fn encore_is_a_sorcery_speed_ability_of_the_graveyard_card() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Impulsive Pilferer");
    let theirs = graveyard(&mut g, 1, "Impulsive Pilferer");
    let field = put(&mut g, 0, "Impulsive Pilferer");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Activate(c, 0)));
    assert!(!l.contains(&Action::Activate(theirs, 0)) && !l.contains(&Action::Activate(field, 0)));
    to_step(&mut g, Step::BeginCombat, first);
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
}

#[test]
fn an_encore_token_isnt_made_to_pay_an_attack_tax() {
    let mut g = game2();
    put(&mut g, 1, "Propaganda");
    let made = encore(&mut g, "Kangee's Lieutenant", first);
    to_attacks(&mut g);
    let l = g.legal_actions();
    assert!(l.contains(&Action::FinishAttacks));
    assert!(l.contains(&Action::Attack(made[0])));
}

#[test]
fn an_encore_token_that_cant_attack_its_opponent_is_free_to_attack_others() {
    let mut g = multi(4);
    put(&mut g, 2, "Propaganda");
    let made = encore(&mut g, "Kangee's Lieutenant", first);
    to_attacks(&mut g);
    // The token for seat 2 would have to pay: it may attack anyone, or not at all.
    let all: Vec<Action> = (1..4).map(|q| Action::AttackPlayer(made[1], q)).collect();
    let l = attacks_of(&g, made[1]);
    assert!(all.iter().all(|a| l.contains(a)));
    act(&mut g, Action::AttackPlayer(made[0], 1));
    act(&mut g, Action::AttackPlayer(made[2], 3));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn encore_sacrifices_only_tokens_you_still_control() {
    let mut g = game2();
    let made = encore(&mut g, "Kangee's Lieutenant", first);
    g.objects[made[0].0 as usize].controller = 1;
    to_step(&mut g, Step::End, first);
    assert_eq!(g.obj(made[0]).zone, Zone::Battlefield);
    g.objects[made[0].0 as usize].controller = 0;
    turn_of(&mut g, 0);
    to_step(&mut g, Step::End, first);
    assert_eq!(g.obj(made[0]).zone, Zone::Battlefield, "never again");
}

#[test]
fn encore_leaves_other_creatures_free() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let made = encore(&mut g, "Kangee's Lieutenant", first);
    to_attacks(&mut g);
    assert_eq!(attacks_of(&g, mice), vec![Action::Attack(mice)]);
    act(&mut g, Action::Attack(made[0]));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn angel_of_indemnity_returns_a_cheap_permanent_card() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let pricey = graveyard(&mut g, 0, "Sidisi, Undead Vizier");
    let instant = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Angel of Indemnity");
    let mut offered = Vec::new();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert_eq!(offered, vec![ring]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    for x in [pricey, instant, theirs] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
}

#[test]
fn coastline_marauders_count_the_defending_players_lands() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Coastline Marauders");
        put(&mut g, far(n), "Forest"); // 26 there, 25 elsewhere
        attack(&mut g, &[c], far(n));
        settle(&mut g);
        assert_eq!((g.power(c), g.toughness(c)), (26, 3), "{n} seats");
    }
}

#[test]
fn encored_coastline_marauders_each_count_their_own_defender() {
    let mut g = multi(4);
    put(&mut g, 2, "Forest");
    let made = encore(&mut g, "Coastline Marauders", first);
    to_attacks(&mut g);
    for (i, &c) in made.iter().enumerate() {
        act(&mut g, Action::AttackPlayer(c, i + 1));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    let powers: Vec<i32> = made.iter().map(|&c| g.power(c)).collect();
    assert_eq!(powers, [25, 26, 25]);
}

#[test]
fn impulsive_pilferer_leaves_treasure_even_when_encored() {
    let mut g = game2();
    let c = put(&mut g, 0, "Impulsive Pilferer");
    cast_at(&mut g, 0, "Murder", c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    encore(&mut g, "Impulsive Pilferer", first);
    to_step(&mut g, Step::End, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn impulsivity_casts_an_instant_from_any_graveyard_and_exiles_it() {
    let mut g = game2();
    let shock = graveyard(&mut g, 1, "Shock");
    let elf = graveyard(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Impulsivity");
    let mut offered = Vec::new();
    act(&mut g, Action::Cast(c));
    let before = life(&g);
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered.extend(object_targets(g));
        [
            Action::Target(Target::Object(shock)),
            Action::Target(Target::Player(1)),
            Action::Yes,
            Action::Cast(shock),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    if g.legal_actions().contains(&Action::Cast(shock)) {
        cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    }
    assert!(!offered.contains(&elf));
    assert_eq!(life(&g)[1], before[1] - 2);
    assert_eq!(g.obj(shock).zone, Zone::Exile);
}

#[test]
fn jubilation_pumps_your_creatures() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = cast_new(&mut g, "Jubilation");
    assert_eq!([g.power(c), g.power(elf), g.power(theirs)], [7, 3, 1]);
    assert!(g.keywords(elf).has(Keywords::TRAMPLE));
}

#[test]
fn kangees_lieutenant_pumps_only_attacking_fliers() {
    let mut g = game2();
    let c = put(&mut g, 0, "Kangee's Lieutenant");
    let home = put(&mut g, 0, "Kangee's Lieutenant");
    let walker = put(&mut g, 0, "Armory Mice");
    attack(&mut g, &[c, walker], 1);
    settle(&mut g);
    assert_eq!([g.power(c), g.power(home), g.power(walker)], [2, 1, 3]);
}

#[test]
fn lamentation_destroys_an_opponents_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Llanowar Elves");
        let theirs: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
        let c = hand(&mut g, 0, "Lamentation");
        let before = life(&g);
        let mut offered = Vec::new();
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            pick(vec![Target::Object(theirs[far(n) - 1])])(g)
        });
        assert_eq!(offered, theirs);
        assert_eq!(g.obj(mine).zone, Zone::Battlefield);
        for (i, &x) in theirs.iter().enumerate() {
            assert_eq!(g.obj(x).zone == Zone::Graveyard, i + 1 == far(n));
        }
        assert_eq!(life(&g)[0], before[0] + 3);
        assert_eq!(life(&g)[1..], before[1..]);
    }
}

#[test]
fn mist_dancer_helps_other_merfolk() {
    let mut g = game2();
    let c = put(&mut g, 0, "Mist Dancer");
    let d = put(&mut g, 0, "Mist Dancer");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let fish = put(&mut g, 0, "Merfolk Mistbinder"); // others +1/+1
    let theirs = put(&mut g, 1, "Merfolk Mistbinder");
    assert_eq!((g.power(c), g.toughness(c)), (5, 4));
    assert_eq!((g.power(fish), g.toughness(fish)), (4, 2));
    assert!(g.keywords(fish).has(Keywords::FLYING));
    assert!(!g.keywords(elf).has(Keywords::FLYING) && !g.keywords(theirs).has(Keywords::FLYING));
    let _ = d;
}

#[test]
fn rakshasa_debaser_takes_from_the_defending_players_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Rakshasa Debaser");
        let mine = graveyard(&mut g, 0, "Llanowar Elves");
        let theirs: Vec<ObjId> = (1..n).map(|q| graveyard(&mut g, q, "Llanowar Elves")).collect();
        graveyard(&mut g, far(n), "Murder");
        let want = theirs[far(n) - 1];
        attack(&mut g, &[c], far(n));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            first(g)
        });
        assert_eq!(offered, vec![want], "{n} seats");
        assert_eq!((g.obj(want).zone, g.obj(want).controller), (Zone::Battlefield, 0));
        for &x in theirs.iter().chain([&mine]).filter(|&&x| x != want) {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn soul_of_eternity_is_as_big_as_your_life_total() {
    let mut g = game2();
    let c = put(&mut g, 0, "Soul of Eternity");
    assert_eq!((g.power(c), g.toughness(c)), (40, 40));
    g.players[0].life = 13;
    assert_eq!((g.power(c), g.toughness(c)), (13, 13));
    let made = encore(&mut g, "Soul of Eternity", first);
    assert_eq!(g.power(made[0]), 13);
}

#[test]
fn subterfuge_draws_for_combat_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mice = put(&mut g, 0, "Armory Mice");
        let c = hand(&mut g, 0, "Subterfuge");
        cast_with(&mut g, c, pick(vec![Target::Object(mice)]));
        assert!(g.keywords(mice).has(Keywords::FLYING));
        let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
        let before = life(&g);
        attack(&mut g, &[mice], far(n));
        to_step(&mut g, Step::EndCombat, first);
        for q in 0..n {
            assert_eq!(hand_len(&g, q), hands[q] + if q == 0 { 3 } else { 0 });
            assert_eq!(before[q] - life(&g)[q], if q == far(n) { 3 } else { 0 });
        }
        assert!(tokens(&g, 0, "Subterfuge").is_empty());
    }
}

#[test]
fn belonging_brings_three_changelings_with_each_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast_new(&mut g, "Belonging");
        assert_eq!(tokens(&g, 0, "Shapeshifter").len(), 3);
        turn_of(&mut g, 0); // the lands untap
        let made = encore(&mut g, "Belonging", first);
        assert_eq!(made.len(), n - 1);
        let shifters = tokens(&g, 0, "Shapeshifter");
        assert_eq!(shifters.len(), 3 * n);
        assert_eq!((g.power(shifters[0]), g.toughness(shifters[0])), (1, 1));
        assert!(g.has_subtype(shifters[0], "Merfolk") && !g.def_of(shifters[0]).colors.contains(&true));
    }
}

#[test]
fn phyrexian_triniform_leaves_golems_behind() {
    let mut g = game2();
    let made = encore(&mut g, "Phyrexian Triniform", first);
    assert_eq!(made.len(), 1);
    assert!(tokens(&g, 0, "Phyrexian Golem").is_empty());
    to_step(&mut g, Step::End, |g| g.legal_actions()[0]);
    // The token was sacrificed: it died.
    let golems = tokens(&g, 0, "Phyrexian Golem");
    assert_eq!(golems.len(), 3);
    assert_eq!((g.power(golems[0]), g.toughness(golems[0])), (3, 3));
    assert!(g.def_of(golems[0]).types.artifact && !g.def_of(golems[0]).colors.contains(&true));
}

#[test]
fn broodmate_tyrant_brings_a_mate_each_time() {
    for n in [2, 4] {
        let mut g = multi(n);
        assert_eq!(encore(&mut g, "Broodmate Tyrant", first).len(), n - 1);
        let mates = tokens(&g, 0, "Dragon");
        assert_eq!(mates.len(), n - 1);
        assert_eq!((g.power(mates[0]), g.toughness(mates[0])), (5, 5));
        assert!(g.keywords(mates[0]).has(Keywords::FLYING) && g.def_of(mates[0]).colors[3]);
    }
}

// ---- Training ----

#[test]
fn arthur_maxson_trains_tokens_attacking_with_something_stronger() {
    let mut g = game2();
    let maxson = put(&mut g, 0, "Elder Arthur Maxson"); // 4/2
    let token = put(&mut g, 0, "Llanowar Elves");
    let home = put(&mut g, 0, "Llanowar Elves");
    for t in [token, home] {
        g.objects[t.0 as usize].copy_token = true;
    }
    let card = put(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[maxson, token, card], 1);
    settle(&mut g);
    let counters = [maxson, token, home, card].map(|c| g.obj(c).counters);
    assert_eq!(counters, [0, 1, 0, 0]);
}

#[test]
fn training_needs_strictly_greater_power() {
    let mut g = game2();
    put(&mut g, 0, "Elder Arthur Maxson"); // stays home
    let token = put(&mut g, 0, "Llanowar Elves");
    g.objects[token.0 as usize].copy_token = true;
    let equal = put(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[token, equal], 1);
    settle(&mut g);
    assert_eq!(g.obj(token).counters, 0);
}

#[test]
fn arthur_maxson_betrays_another_creature() {
    let mut g = game2();
    let maxson = put(&mut g, 0, "Elder Arthur Maxson");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| format!("{a:?}").contains(&format!("Activate({maxson:?}"))));
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let go = g
        .legal_actions()
        .into_iter()
        .find(|a| {
            let s = format!("{a:?}");
            s.starts_with("Activate") && s.contains(&format!("{maxson:?}"))
        })
        .expect("Blind Betrayal");
    act(&mut g, go);
    settle(&mut g);
    assert!(g.keywords(maxson).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(
        (g.obj(elf).zone, g.obj(theirs).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn jenny_flint_trains_and_rewards_a_sacrificed_clue() {
    let mut g = game2();
    let jenny = put(&mut g, 0, "Jenny Flint");
    let mice = put(&mut g, 0, "Armory Mice"); // power 3 to her 2
    attack(&mut g, &[jenny, mice], 1);
    settle(&mut g);
    assert_eq!((g.obj(jenny).counters, g.obj(mice).counters), (1, 0));
    // A Food of her controller's, sacrificed: another creature grows, not her.
    turn_of(&mut g, 0);
    let strider = cast_new(&mut g, "Orchard Strider"); // two Food tokens
    let food = tokens(&g, 0, "Food")[0];
    let go = g
        .legal_actions()
        .into_iter()
        .rfind(|a| {
            let s = format!("{a:?}");
            s.starts_with("Activate") && s.contains(&format!("{food:?}"))
        })
        .expect("a Food to eat");
    act(&mut g, go);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        pick(vec![Target::Object(mice)])(g)
    });
    assert_eq!(offered, vec![mice, strider]);
    assert_eq!((g.obj(jenny).counters, g.obj(mice).counters), (1, 1));
}

#[test]
fn jenny_flint_lets_the_target_player_fetch_madame_vastra() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let vastra: Vec<ObjId> = (0..n)
            .map(|p| g.add_card(p, cid("Madame Vastra"), Zone::Library))
            .collect();
        let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
        let c = hand(&mut g, 0, "Jenny Flint");
        let mut asked = Vec::new();
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            let l = g.legal_actions();
            [Action::Target(Target::Player(q)), Action::Pick(vastra[q])]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(asked, vec![q], "{n} seats: the target player searches");
        for p in 0..n {
            let zone = if p == q { Zone::Hand } else { Zone::Library };
            assert_eq!(g.obj(vastra[p]).zone, zone);
            assert_eq!(hand_len(&g, p), hands[p] + usize::from(p == q));
        }
    }
}

// ---- Connive ----

/// Discards `card` to a connive, answers `Yes` to a may, else takes the first legal action.
fn discarding(card: ObjId) -> impl FnMut(&Game) -> Action {
    exploiting(card)
}

/// Player `p`'s hand emptied onto the bottom of their library, then `card` alone in it.
fn only_card(g: &mut Game, p: usize, card: &str) -> ObjId {
    for c in g.players[p].hand.clone() {
        g.players[p].hand.retain(|&x| x != c);
        g.players[p].library.insert(0, c);
        g.objects[c.0 as usize].zone = Zone::Library;
    }
    hand(g, p, card)
}

#[test]
fn baron_strucker_has_a_villain_connive_once_each_turn() {
    let mut g = game2();
    let baron = put(&mut g, 0, "Baron Strucker, HYDRA Overlord");
    let mut asked = 0;
    let mut go = |g: &mut Game, name: &str, say: Action| {
        let x = hand(g, 0, "Shock");
        let c = hand(g, 0, name);
        cast_with(g, c, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                asked += 1;
                return say;
            }
            discarding(x)(g)
        });
        g.obj(c).counters
    };
    assert_eq!(go(&mut g, "Kang, Temporal Tyrant", Action::No), 0); // declined: still available
    assert_eq!(go(&mut g, "Red Ghost, Intangible Genius", Action::Yes), 1);
    assert_eq!(go(&mut g, "Scorpion, Seething Striker", Action::Yes), 0); // once each turn
    assert_eq!(go(&mut g, "Armory Mice", Action::Yes), 0); // no Villain
    assert_eq!(asked, 2);
    assert_eq!(g.obj(baron).counters, 0);
}

#[test]
fn baron_strucker_makes_villains_cheaper() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Swamp");
    let c = hand(&mut g, 0, "Iron Monger, Sadistic Tycoon"); // {2}{B}
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    put(&mut g, 0, "Baron Strucker, HYDRA Overlord");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn iron_monger_sees_every_connive_you_control() {
    let mut g = game2();
    let monger = put(&mut g, 0, "Iron Monger, Sadistic Tycoon");
    let mice = put(&mut g, 0, "Armory Mice");
    let theirs = put(&mut g, 1, "Kang, Temporal Tyrant");
    // An existing conniver (Kang), discarding a land: he connived all the same (CR 701.50f).
    let kang = put(&mut g, 0, "Kang, Temporal Tyrant");
    let x = hand(&mut g, 0, "Forest");
    attack(&mut g, &[kang], 1);
    run(&mut g, discarding(x));
    let counters = |g: &Game| [monger, kang, mice, theirs].map(|c| g.obj(c).counters);
    assert_eq!(counters(&g), [1, 1, 0, 0]);
    // An opponent's creature conniving is nothing to him.
    turn_of(&mut g, 1);
    let y = hand(&mut g, 1, "Forest");
    attack(&mut g, &[theirs], 0);
    run(&mut g, discarding(y));
    assert_eq!(counters(&g), [1, 1, 0, 0]);
}

#[test]
fn kamiz_makes_one_attacker_unblockable_and_a_lesser_one_strike_twice() {
    let mut g = game2();
    let kamiz = put(&mut g, 0, "Kamiz, Obscura Oculus"); // 2/4
    let mice = put(&mut g, 0, "Armory Mice"); // 3/1
    let elf = put(&mut g, 0, "Llanowar Elves"); // 1/1
    let x = hand(&mut g, 0, "Shock");
    attack(&mut g, &[kamiz, mice], 1);
    let (mut targets, mut lesser) = (Vec::new(), Vec::new());
    run(&mut g, |g| {
        targets.extend(object_targets(g));
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            lesser = g.legal_actions();
        }
        let l = g.legal_actions();
        [Action::Target(Target::Object(mice)), Action::Pick(x)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(targets, vec![kamiz, mice]);
    assert_eq!(lesser, vec![Action::Pick(kamiz)]); // not optional; the Elves aren't attacking
    assert_eq!(g.obj(mice).counters, 1);
    assert!(g.keywords(mice).has(Keywords::UNBLOCKABLE));
    assert!(g.keywords(kamiz).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(mice).has(Keywords::DOUBLE_STRIKE) && !g.keywords(elf).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn leader_draws_a_card_before_each_connive() {
    let mut g = game2();
    let leader = put(&mut g, 0, "Leader, Super-Genius");
    let mice = put(&mut g, 0, "Armory Mice");
    let x = hand(&mut g, 0, "Shock");
    let (n, lib) = (hand_len(&g, 0), g.players[0].library.len());
    to_step(&mut g, Step::BeginCombat, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(mice)), Action::Pick(x)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.players[0].library.len(), lib - 2);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!((g.obj(mice).counters, g.obj(leader).counters), (1, 0));
    // An existing conniver's too, but not an opponent's.
    let kang = put(&mut g, 0, "Kang, Temporal Tyrant");
    let y = hand(&mut g, 0, "Shock");
    let lib = g.players[0].library.len();
    attack(&mut g, &[kang], 1);
    run(&mut g, discarding(y));
    assert_eq!((g.players[0].library.len(), g.obj(kang).counters), (lib - 2, 1));
    turn_of(&mut g, 1);
    let theirs = put(&mut g, 1, "Kang, Temporal Tyrant");
    let z = hand(&mut g, 1, "Shock");
    let lib = g.players[1].library.len();
    attack(&mut g, &[theirs], 0);
    run(&mut g, discarding(z));
    assert_eq!(g.players[1].library.len(), lib - 1);
}

/// Attaches `gear` to `c`.
fn attach(g: &mut Game, gear: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[gear.0 as usize].attached_to = Some((c, zcc));
}

#[test]
fn mask_of_the_schemer_connives_the_damage_dealt() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mask = put(&mut g, 0, "Mask of the Schemer");
        let mice = put(&mut g, 0, "Armory Mice");
        act(&mut g, Action::Activate(mask, 0));
        run(&mut g, pick(vec![Target::Object(mice)]));
        only_card(&mut g, 0, "Shock");
        hand(&mut g, 0, "Shock");
        hand(&mut g, 0, "Forest");
        let lib = g.players[0].library.len();
        let others: Vec<usize> = (1..n).map(|q| hand_len(&g, q)).collect();
        attack(&mut g, &[mice], far(n));
        to_step(&mut g, Step::EndCombat, |g| {
            // The three cards held before: two Shocks and the Forest.
            let l = g.legal_actions();
            *l.iter()
                .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name != "Plains"))
                .unwrap_or(&l[0])
        });
        assert_eq!(g.players[0].library.len(), lib - 3, "{n} seats");
        assert_eq!(hand_len(&g, 0), 3);
        assert_eq!(g.obj(mice).counters, 2);
        assert_eq!(others, (1..n).map(|q| hand_len(&g, q)).collect::<Vec<_>>());
    }
}

#[test]
fn mechanical_mobster_exiles_up_to_one_card() {
    for exile in [true, false] {
        let mut g = game2();
        let theirs = graveyard(&mut g, 1, "Murder");
        let x = hand(&mut g, 0, "Shock");
        let c = hand(&mut g, 0, "Mechanical Mobster");
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            let at = Action::Target(Target::Object(theirs));
            if l.contains(&at) && !exile {
                return *l
                    .iter()
                    .find(|a| !matches!(a, Action::Target(_)))
                    .expect("optional");
            }
            [at, Action::Target(Target::Object(c)), Action::Pick(x)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        let zone = if exile { Zone::Exile } else { Zone::Graveyard };
        assert_eq!((g.obj(theirs).zone, g.obj(c).counters), (zone, 1));
    }
}

#[test]
fn mob_lookout_has_a_creature_of_yours_connive() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let theirs = put(&mut g, 1, "Armory Mice");
    let x = hand(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Mob Lookout");
    let mut offered = Vec::new();
    let a = first_cast(&g, c);
    act(&mut g, a);
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        let l = g.legal_actions();
        [Action::Target(Target::Object(mice)), Action::Pick(x)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(offered.contains(&mice) && offered.contains(&c) && !offered.contains(&theirs));
    assert_eq!((g.obj(mice).counters, g.obj(c).counters), (1, 0));
}

/// The first legal way to cast `c`.
fn first_cast(g: &Game, c: ObjId) -> Action {
    g.legal_actions()
        .into_iter()
        .find(|a| {
            let s = format!("{a:?}");
            s.starts_with("Cast") && s.contains(&format!("{c:?}"))
        })
        .expect("castable")
}

#[test]
fn scorpion_connives_only_after_a_death() {
    for dies in [true, false] {
        let mut g = game2();
        let c = put(&mut g, 0, "Scorpion, Seething Striker");
        let elf = put(&mut g, 1, "Llanowar Elves");
        if dies {
            cast_at(&mut g, 0, "Murder", elf, first);
        }
        let x = hand(&mut g, 0, "Shock");
        to_step(&mut g, Step::End, discarding(x));
        assert_eq!(g.obj(c).counters, i32::from(dies));
    }
}

#[test]
fn security_bypass_sneaks_a_lone_attacker_through_and_it_connives() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mice = put(&mut g, 0, "Armory Mice");
        let aura = hand(&mut g, 0, "Security Bypass");
        cast_with(&mut g, aura, pick(vec![Target::Object(mice)]));
        assert_eq!(g.obj(aura).attached_to.map(|e| e.0), Some(mice));
        let guard = put(&mut g, far(n), "Seedglaive Mentor");
        let x = hand(&mut g, 0, "Shock");
        let lib = g.players[0].library.len();
        let before = life(&g);
        attack(&mut g, &[mice], far(n));
        let mut blocks = Vec::new();
        while g.step != Step::EndCombat {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => {
                    blocks.extend(g.legal_actions());
                    Action::FinishBlocks
                }
                _ => discarding(x)(&g),
            };
            act(&mut g, a);
        }
        assert!(
            !blocks.iter().any(|a| matches!(a, Action::Block { .. })),
            "{n} seats"
        );
        for q in 0..n {
            assert_eq!(before[q] - life(&g)[q], if q == far(n) { 3 } else { 0 });
        }
        assert_eq!(g.obj(mice).counters, 1);
        assert_eq!(g.players[0].library.len(), lib - 1);
        let _ = guard;
    }
}

#[test]
fn security_bypass_isnt_unblockable_with_company_and_connives_for_the_creatures_controller() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let aura = put(&mut g, 1, "Security Bypass"); // the opponent's Aura on your creature
    attach(&mut g, aura, mice);
    let guard = put(&mut g, 1, "Seedglaive Mentor");
    let x = hand(&mut g, 0, "Shock");
    let theirs = hand_len(&g, 1);
    attack(&mut g, &[mice, elf], 1);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.legal_actions().contains(&Action::Block {
        blocker: guard,
        attacker: mice
    }));
    act(&mut g, Action::FinishBlocks);
    to_step(&mut g, Step::EndCombat, discarding(x));
    assert_eq!((g.obj(mice).counters, g.obj(x).zone), (1, Zone::Graveyard));
    assert_eq!(hand_len(&g, 1), theirs);
}

#[test]
fn swordsman_hands_out_equipment_and_its_bearer_connives() {
    for gear in [true, false] {
        let mut g = game2();
        let sword = put(&mut g, 0, "Swordsman, Sharp Scoundrel");
        let mask = put(&mut g, 0, "Mask of the Schemer");
        let ring = put(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Scorpion, Seething Striker");
        let mut offered = Vec::new();
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            offered.extend(object_targets(g));
            let l = g.legal_actions();
            let at = Action::Target(Target::Object(mask));
            if l.contains(&at) && !gear {
                return *l
                    .iter()
                    .find(|a| !matches!(a, Action::Target(_)))
                    .expect("up to one");
            }
            [at, Action::Target(Target::Object(sword))]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert!(!offered.contains(&ring));
        assert_eq!(g.obj(mask).attached_to.map(|e| e.0), gear.then_some(sword));
        let x = hand(&mut g, 0, "Shock");
        attack(&mut g, &[sword], 1);
        run(&mut g, discarding(x));
        assert_eq!(g.obj(sword).counters, i32::from(gear));
    }
}

#[test]
fn tricksters_stratagem_lets_the_owner_place_the_creature() {
    for n in [2, 4] {
        for second in [true, false] {
            let mut g = multi(n);
            let q = far(n);
            let elf = put(&mut g, q, "Llanowar Elves");
            put(&mut g, 1, "Llanowar Elves");
            let mice = put(&mut g, 0, "Armory Mice");
            let x = hand(&mut g, 0, "Shock");
            let c = hand(&mut g, 0, "Trickster's Stratagem");
            let mut asked = Vec::new();
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                let l = g.legal_actions();
                if let (Pending::Decide(p), true) = (g.pending, l.contains(&Action::Yes)) {
                    asked.push(p);
                    return if second { Action::Yes } else { Action::No };
                }
                [
                    Action::Target(Target::Object(elf)),
                    Action::Target(Target::Object(mice)),
                    Action::Pick(x),
                ]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
            });
            assert_eq!(asked, vec![q], "its owner chooses");
            let lib = &g.players[q].library;
            let at = if second { lib.len() - 2 } else { 0 };
            assert_eq!(lib[at], elf);
            assert_eq!(g.obj(mice).counters, 1);
        }
    }
}

#[test]
fn unstable_experiment_draws_for_the_target_player_then_connives() {
    for n in [2, 4] {
        for connives in [true, false] {
            let mut g = multi(n);
            let mice = put(&mut g, 0, "Armory Mice");
            let x = hand(&mut g, 0, "Shock");
            let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
            let c = hand(&mut g, 0, "Unstable Experiment");
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                let l = g.legal_actions();
                let at = Action::Target(Target::Object(mice));
                if l.contains(&at) && !connives {
                    return *l
                        .iter()
                        .find(|a| !matches!(a, Action::Target(_)))
                        .expect("up to one");
                }
                [Action::Target(Target::Player(far(n))), at, Action::Pick(x)]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            for p in 0..n {
                assert_eq!(
                    hand_len(&g, p),
                    hands[p] + usize::from(p == far(n)),
                    "seat {p} of {n}"
                );
            }
            assert_eq!(g.obj(mice).counters, i32::from(connives));
        }
    }
}

// ---- Offering ----

/// `n` seats, player 0 with `lands` of `land` and `card` in hand, player 0's main phase.
fn offering_game(n: usize, land: &str, lands: usize, card: &str) -> (Game, ObjId) {
    let mut g = game_with(n, 0);
    g.multi_combat = n > 2;
    for _ in 0..lands {
        put(&mut g, 0, land);
    }
    let c = hand(&mut g, 0, card);
    (g, c)
}

#[test]
fn artifact_offering_takes_off_the_artifacts_mana_cost() {
    // {7}{R}{R}. (artifact, Mountains it's castable with at least)
    for (artifact, need) in [
        ("Gilded Lotus", 4),           // {5}, itself making three: {2}{R}{R}, less the Lotus's mana
        ("Time Sieve", 7),             // {U}{B}, neither in the cost: generic
        ("Enthusiastic Mechanaut", 7), // {U}{R}
        ("Goldhound", 8),              // {R}
        ("Treasure", 9),               // no mana cost; sacrificed for its mana, it can't be offered too
        ("Mask of the Schemer", 6),    // {2}{U}
    ] {
        let need = if artifact == "Gilded Lotus" {
            need - 3
        } else {
            need
        };
        for lands in [need - 1, need] {
            let (mut g, c) = offering_game(2, "Mountain", lands, "Blast-Furnace Hellkite");
            let def = |d: &bolt_core::CardDef| d.name == artifact;
            let a = g.defs.iter().position(def).expect("a card or token");
            let a = g.add_card(0, a, Zone::Battlefield);
            let cast = Action::CastWith(c, a);
            assert_eq!(
                g.legal_actions().contains(&cast),
                lands == need,
                "{artifact}, {lands} Mountains"
            );
            if lands == need {
                act(&mut g, cast);
                assert_ne!(g.obj(a).zone, Zone::Battlefield); // a token is gone altogether
                settle(&mut g);
                assert_eq!(g.obj(c).zone, Zone::Battlefield);
                assert!(g
                    .permanents(0)
                    .filter(|&x| g.def_of(x).types.land)
                    .all(|x| g.obj(x).tapped));
            }
        }
    }
}

#[test]
fn artifact_offering_is_optional_and_gives_flash() {
    let (mut g, c) = offering_game(2, "Mountain", 9, "Blast-Furnace Hellkite");
    let a = put(&mut g, 0, "Mask of the Schemer");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Mask of the Schemer");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(c)) && l.contains(&Action::CastWith(c, a)));
    assert!(!l.contains(&Action::CastWith(c, elf)) && !l.contains(&Action::CastWith(c, theirs)));
    // On an opponent's turn only with the sacrifice.
    turn_of(&mut g, 1);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(c)) && l.contains(&Action::CastWith(c, a)));
    act(&mut g, Action::CastWith(c, a));
    settle(&mut g);
    assert_eq!(
        (g.obj(c).zone, g.obj(a).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn blast_furnace_hellkite_gives_double_strike_to_attackers_of_its_opponents() {
    let mut g = multi(4);
    put(&mut g, 0, "Blast-Furnace Hellkite");
    let mine = put(&mut g, 0, "Armory Mice");
    let before = life(&g);
    assert!(!g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
    attack(&mut g, &[mine], 2);
    assert!(g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
    to_step(&mut g, Step::EndCombat, first);
    let lost: Vec<i32> = (0..4).map(|q| before[q] - life(&g)[q]).collect();
    assert_eq!(lost, [0, 0, 6, 0]);
    // Anyone's creature attacking an opponent of yours has it; one attacking you doesn't.
    turn_of(&mut g, 1);
    let a = put(&mut g, 1, "Armory Mice");
    let b = put(&mut g, 1, "Armory Mice");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(a, 3));
    act(&mut g, Action::AttackPlayer(b, 0));
    act(&mut g, Action::FinishAttacks);
    assert!(g.keywords(a).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn blast_furnace_hellkite_at_two_seats() {
    let mut g = game2();
    put(&mut g, 0, "Blast-Furnace Hellkite");
    let mine = put(&mut g, 0, "Armory Mice");
    let theirs = put(&mut g, 1, "Armory Mice");
    let before = life(&g);
    attack(&mut g, &[mine], 1);
    to_step(&mut g, Step::EndCombat, first);
    assert_eq!(before[1] - life(&g)[1], 6);
    turn_of(&mut g, 1);
    attack(&mut g, &[theirs], 0);
    assert!(!g.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn patron_of_the_nezumi_offers_a_rat_and_drains_the_graveyards_owner() {
    // {5}{B}{B} less Pack Rat's {1}{B}: {4}{B}.
    let (mut g, c) = offering_game(2, "Swamp", 5, "Patron of the Nezumi");
    let rat = put(&mut g, 0, "Pack Rat");
    let mask = put(&mut g, 0, "Mask of the Schemer");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(c)) && !l.contains(&Action::CastWith(c, mask)));
    act(&mut g, Action::CastWith(c, rat));
    settle(&mut g);
    assert_eq!(
        (g.obj(c).zone, g.obj(rat).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );

    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Patron of the Nezumi");
        let before = life(&g);
        let lost = |g: &Game| (0..n).map(|p| before[p] - life(g)[p]).collect::<Vec<_>>();
        let only = |k: i32| (0..n).map(|p| if p == q { k } else { 0 }).collect::<Vec<_>>();
        let x = put(&mut g, q, "Llanowar Elves");
        cast_at(&mut g, 0, "Murder", x, first);
        assert_eq!(lost(&g), only(1), "{n} seats");
        // Your own permanent, and a card that wasn't a permanent, are nothing to it.
        let y = put(&mut g, 0, "Llanowar Elves");
        cast_at(&mut g, 0, "Murder", y, first);
        assert_eq!(lost(&g), only(1));
        let z = put(&mut g, q, "Sol Ring");
        cast_at(&mut g, 0, "Disenchant", z, first);
        assert_eq!(lost(&g), only(2));
    }
}

// ---- Backup ----

/// Casts `name`, putting its backup counters on `on` (itself: `None`).
fn back(g: &mut Game, name: &str, on: Option<ObjId>) -> ObjId {
    let c = hand(g, 0, name);
    let t = on.unwrap_or(c);
    let a = first_cast(g, c);
    act(g, a);
    run(g, pick(vec![Target::Object(t)]));
    c
}

#[test]
fn backup_keeps_its_abilities_when_it_backs_itself_up() {
    let mut g = game2();
    let c = back(&mut g, "Conclave Sledge-Captain", None);
    assert_eq!(g.obj(c).counters, 3);
    let mice = put(&mut g, 0, "Armory Mice");
    assert!(!g.keywords(mice).has(Keywords::TRAMPLE));
}

#[test]
fn conclave_sledge_captain_gives_trample_and_the_damage_trigger() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mice = put(&mut g, 0, "Armory Mice"); // 3/1
        let elf = put(&mut g, 0, "Llanowar Elves");
        let hand0 = hand(&mut g, 0, "Conclave Sledge-Captain");
        act(&mut g, Action::Cast(hand0));
        // One backup on the Elves, two on the Mice.
        let mut order = vec![mice, mice, elf];
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                return Action::Target(Target::Object(order.pop().unwrap()));
            }
            first(g)
        });
        assert_eq!((g.obj(mice).counters, g.obj(elf).counters), (2, 1));
        assert!(g.keywords(mice).has(Keywords::TRAMPLE) && g.keywords(elf).has(Keywords::TRAMPLE));
        let before = life(&g);
        attack(&mut g, &[mice, elf], far(n));
        to_step(&mut g, Step::EndCombat, first);
        for q in 0..n {
            assert_eq!(
                before[q] - life(&g)[q],
                if q == far(n) { 7 } else { 0 },
                "seat {q} of {n}"
            );
        }
        // Each instance triggers: the Mice twice for 5, the Elves once for 2.
        assert_eq!((g.obj(mice).counters, g.obj(elf).counters), (12, 3));
        turn_of(&mut g, 1);
        assert!(!g.keywords(mice).has(Keywords::TRAMPLE)); // until end of turn
        turn_of(&mut g, 0);
        attack(&mut g, &[elf], far(n));
        to_step(&mut g, Step::EndCombat, first);
        assert_eq!(g.obj(elf).counters, 3);
    }
}

#[test]
fn bright_palm_doubles_counters_and_slips_past_the_small() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    back(&mut g, "Bright-Palm, Soul Awakener", Some(mice));
    let small = put(&mut g, 1, "Seedglaive Mentor"); // 3/2
    let tiny = put(&mut g, 1, "Llanowar Elves"); // 1/1
    attack(&mut g, &[mice], 1);
    run(&mut g, pick(vec![Target::Object(mice)]));
    assert_eq!(g.obj(mice).counters, 2);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    let block = |blocker| Action::Block {
        blocker,
        attacker: mice,
    };
    assert!(l.contains(&block(small)) && !l.contains(&block(tiny)));
}

#[test]
fn bright_palm_itself_attacks_with_the_ability() {
    let mut g = game2();
    let c = back(&mut g, "Bright-Palm, Soul Awakener", None);
    let mice = put(&mut g, 0, "Armory Mice");
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    attack(&mut g, &[c, mice], 1);
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!((g.obj(c).counters, g.obj(mice).counters), (2, 0)); // the Mice gained nothing
}

#[test]
fn death_greeters_champion_dashes_and_lends_double_strike() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let c = hand(&mut g, 0, "Death-Greeter's Champion");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![Target::Object(mice)]));
    assert!(g.keywords(c).has(Keywords::HASTE) && !g.keywords(mice).has(Keywords::HASTE)); // dash is printed above
    assert!(g.keywords(mice).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.obj(mice).counters, 1);
    turn_of(&mut g, 1);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert!(!g.keywords(mice).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn emergent_woodwurm_digs_as_deep_as_the_attackers_power() {
    for take in [true, false] {
        let mut g = game2();
        let mice = put(&mut g, 0, "Armory Mice"); // 6/4 with the counters
        let deep = on_top(&mut g, "Sol Ring"); // seventh from the top: out of reach
        for _ in 0..3 {
            on_top(&mut g, "Shock");
        }
        let big = on_top(&mut g, "Conclave Sledge-Captain"); // mana value 6
        let huge = on_top(&mut g, "Blast-Furnace Hellkite"); // 9
        let land = on_top(&mut g, "Forest");
        back(&mut g, "Emergent Woodwurm", Some(mice));
        assert_eq!(g.power(mice), 6);
        attack(&mut g, &[mice], 1);
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
                offered = g.legal_actions();
                return if take { Action::Pick(big) } else { Action::No };
            }
            first(g)
        });
        assert_eq!(offered.len(), 3, "{offered:?}");
        assert!(offered.contains(&Action::Pick(big)) && offered.contains(&Action::Pick(land)));
        assert_eq!(
            g.obj(big).zone,
            if take { Zone::Battlefield } else { Zone::Library }
        );
        assert_eq!(g.players[0].library.last(), Some(&deep));
        assert!(g.players[0].library[..6].contains(&huge));
    }
}

#[test]
fn guardian_scalelord_reanimates_by_the_attackers_power() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice"); // 4/2 with the counter
    let ok = graveyard(&mut g, 0, "Seedglaive Mentor");
    let big = graveyard(&mut g, 0, "Conclave Sledge-Captain");
    let land = graveyard(&mut g, 0, "Forest");
    let spell = graveyard(&mut g, 0, "Shock");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    back(&mut g, "Guardian Scalelord", Some(mice));
    assert!(g.keywords(mice).has(Keywords::FLYING));
    attack(&mut g, &[mice], 1);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert!([big, land, spell, theirs].iter().all(|c| !offered.contains(c)));
    assert_eq!(g.obj(ok).zone, Zone::Battlefield);
}

#[test]
fn mirror_style_master_copies_the_modified_attackers_until_end_of_combat() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mice = put(&mut g, 0, "Armory Mice");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let plain = put(&mut g, 0, "Seedglaive Mentor");
        let idle = put(&mut g, 0, "Mob Lookout");
        for c in [elf, idle] {
            g.objects[c.0 as usize].counters = 1;
        }
        back(&mut g, "Mirror-Style Master", Some(mice));
        attack(&mut g, &[mice, elf, plain], 1);
        let mut asked = 0;
        run(&mut g, |g| {
            let at = Action::ChoosePlayer(far(n));
            if g.legal_actions().contains(&at) {
                asked += 1;
                return at;
            }
            first(g)
        });
        assert_eq!(asked, if n == 2 { 0 } else { 2 }, "each copy's player is chosen");
        let copies: Vec<ObjId> = g.permanents(0).filter(|&c| g.obj(c).copy_token).collect();
        let names: Vec<&str> = copies.iter().map(|&c| g.def_of(c).name.as_str()).collect();
        assert_eq!(copies.len(), 2, "{names:?}");
        assert!(names.contains(&"Armory Mice") && names.contains(&"Llanowar Elves"));
        for &c in &copies {
            assert!(g.obj(c).tapped && g.obj(c).counters == 0);
            assert!(g.combat.as_ref().unwrap().attackers.contains(&c));
            assert_eq!(g.defending_player(c), far(n));
        }
        to_step(&mut g, Step::Main2, first);
        assert!(!g.permanents(0).any(|c| g.obj(c).copy_token));
    }
}

// ---- Demonstrate ----

/// Casts `name` from hand and resolves everything: demonstrate answered with `copy`, player `who`
/// chosen, each target the first of `want` that is legal for its chooser, `f` for the rest.
fn demonstrating(
    g: &mut Game,
    name: &str,
    copy: bool,
    who: usize,
    want: Vec<ObjId>,
    mut f: impl FnMut(&Game) -> Action,
) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut asked = false;
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => want
                .iter()
                .map(|&t| Action::Target(Target::Object(t)))
                .find(|a| l.contains(a))
                .unwrap_or(l[0]),
            Pending::Decide(p) if l == [Action::Yes, Action::No] && !asked => {
                assert_eq!(p, 0);
                asked = true;
                if copy {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            Pending::Decide(p) if l.iter().any(|a| matches!(a, Action::ChoosePlayer(_))) => {
                assert_eq!(p, 0);
                assert!(!l.contains(&Action::ChoosePlayer(0)));
                Action::ChoosePlayer(who)
            }
            _ => f(g),
        };
        act(g, a);
    }
    assert!(asked);
    c
}

#[test]
fn replication_technique_is_copied_by_you_and_the_chosen_opponent() {
    for n in [2, 4] {
        for copy in [true, false] {
            let mut g = multi(n);
            let q = far(n);
            let mine = put(&mut g, 0, "Armory Mice");
            let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
            demonstrating(
                &mut g,
                "Replication Technique",
                copy,
                q,
                [vec![mine], theirs].concat(),
                first,
            );
            assert_eq!(named(&g, 0, "Armory Mice").len(), if copy { 3 } else { 2 });
            for p in 1..n {
                let k = if copy && p == q { 2 } else { 1 };
                assert_eq!(named(&g, p, "Llanowar Elves").len(), k, "seat {p} of {n}");
            }
        }
    }
}

#[test]
fn excavation_technique_gives_treasures_to_each_victims_controller() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Sol Ring");
    let b = put(&mut g, 3, "Sol Ring");
    let c = put(&mut g, 0, "Sol Ring");
    let mut left = vec![c, b, a];
    // The spell at seat 2, your copy at seat 3; seat 2's own copy at you.
    let s = hand(&mut g, 0, "Excavation Technique");
    act(&mut g, Action::Cast(s));
    let mut choosers = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Pending::ChooseTarget(p) = g.pending {
            choosers.push(p);
            return Action::Target(Target::Object(left.pop().unwrap()));
        }
        [Action::ChoosePlayer(2), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(choosers, vec![0, 0, 2]);
    assert!([a, b, c].iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    let treasures = [0, 1, 2, 3].map(|p| tokens(&g, p, "Treasure").len());
    assert_eq!(treasures, [2, 0, 2, 2]);
}

#[test]
fn healing_technique_returns_gains_and_exiles_only_itself() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Sol Ring"); // 1
    let b = graveyard(&mut g, 0, "Seedglaive Mentor"); // 3
    let theirs = graveyard(&mut g, 1, "Murder"); // 3
    let before = life(&g);
    let mut want = vec![theirs, b, a];
    let c = hand(&mut g, 0, "Healing Technique");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return Action::Target(Target::Object(want.pop().unwrap()));
        }
        yes_or_first(g)
    });
    assert!([a, b, theirs].iter().all(|&x| g.obj(x).zone == Zone::Hand));
    assert_eq!(life(&g), vec![before[0] + 4, before[1] + 3]);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn incarnation_technique_mills_and_reanimates_for_each_copy() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Armory Mice");
    let b = graveyard(&mut g, 0, "Seedglaive Mentor");
    let q = graveyard(&mut g, 2, "Llanowar Elves");
    let other = graveyard(&mut g, 1, "Llanowar Elves");
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    demonstrating(&mut g, "Incarnation Technique", true, 2, vec![], first);
    let milled: Vec<usize> = (0..4).map(|p| libs[p] - g.players[p].library.len()).collect();
    assert_eq!(milled, [10, 0, 5, 0]);
    assert!([a, b, q].iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
    assert_eq!((g.obj(q).controller, g.obj(other).zone), (2, Zone::Graveyard));
}

#[test]
fn creative_technique_casts_the_first_nonland_card_free() {
    for cast in [true, false] {
        let mut g = game2();
        let x = g.add_card(0, cid("Sol Ring"), Zone::Library); // the only nonland card
        let lib = g.players[0].library.len();
        let c = hand(&mut g, 0, "Creative Technique");
        act(&mut g, Action::Cast(c));
        let mut guard = 0;
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::FreeCast(p) => {
                    assert_eq!(p, 0);
                    assert!(g.legal_actions().contains(&Action::Cast(x)));
                    if cast {
                        Action::Cast(x)
                    } else {
                        Action::PassPriority
                    }
                }
                _ => Action::No, // no demonstrate
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(x).zone, if cast { Zone::Battlefield } else { Zone::Exile });
        assert_eq!(g.players[0].library.len(), lib - 1);
    }
}

#[test]
fn transforming_flourish_lets_the_destroyed_permanents_controller_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let elf = put(&mut g, q, "Llanowar Elves");
        let mine = put(&mut g, 0, "Llanowar Elves");
        let x = g.add_card(q, cid("Sol Ring"), Zone::Library);
        g.add_card(q, cid("Forest"), Zone::Library); // on top: exiled on the way
        let c = hand(&mut g, 0, "Transforming Flourish");
        act(&mut g, Action::Cast(c));
        assert!(!object_targets(&g).contains(&mine));
        let mut guard = 0;
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::ChooseTarget(_) => Action::Target(Target::Object(elf)),
                Pending::FreeCast(p) => {
                    assert_eq!(p, q, "its controller casts");
                    Action::Cast(x)
                }
                _ => Action::No,
            };
            act(&mut g, a);
        }
        assert_eq!(
            (g.obj(elf).zone, g.obj(mine).zone),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!((g.obj(x).zone, g.obj(x).controller), (Zone::Battlefield, q));
    }
    // Not destroyed: nothing is exiled.
    let mut g = game2();
    let god = put(&mut g, 1, "Darksteel Ingot");
    let lib = g.players[1].library.len();
    demonstrating(&mut g, "Transforming Flourish", false, 1, vec![god], first);
    assert_eq!(
        (g.obj(god).zone, g.players[1].library.len()),
        (Zone::Battlefield, lib)
    );
}

#[test]
fn silverquill_lecturer_gives_your_creature_spells_demonstrate() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, 0, "Silverquill Lecturer");
        demonstrating(&mut g, "Armory Mice", true, q, vec![], first);
        let mice: Vec<usize> = (0..n).map(|p| named(&g, p, "Armory Mice").len()).collect();
        let want: Vec<usize> = (0..n)
            .map(|p| match p {
                0 => 2,
                _ if p == q => 1,
                _ => 0,
            })
            .collect();
        assert_eq!(mice, want);
        assert_eq!(tokens(&g, 0, "Armory Mice").len(), 1);
        // Not a noncreature spell, nor an opponent's creature spell.
        cast_new(&mut g, "Sol Ring");
        assert_eq!(named(&g, 0, "Sol Ring").len(), 1);
        turn_of(&mut g, 1);
        let c = hand(&mut g, 1, "Mob Lookout");
        act(&mut g, Action::Cast(c));
        run(&mut g, first);
        assert_eq!(named(&g, 1, "Mob Lookout").len(), 1);
    }
}

#[test]
fn the_twelfth_doctor_demonstrates_the_first_spell_from_elsewhere() {
    let mut g = multi(4);
    let doctor = put(&mut g, 0, "The Twelfth Doctor");
    cast_new(&mut g, "Sol Ring"); // from hand: no
    assert_eq!((named(&g, 0, "Sol Ring").len(), g.obj(doctor).counters), (1, 0));
    let go = |g: &mut Game| {
        let c = graveyard(g, 0, "Faithless Looting"); // flashback {2}{R}
        act(g, Action::CastFlashback(c));
        let mut asked = 0;
        run(g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                asked += 1;
                return Action::Yes;
            }
            if l.contains(&Action::ChoosePlayer(2)) {
                return Action::ChoosePlayer(2);
            }
            l[0]
        });
        asked
    };
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(go(&mut g), 1);
    let drawn: Vec<usize> = (0..4).map(|p| libs[p] - g.players[p].library.len()).collect();
    assert_eq!(drawn, [4, 0, 2, 0]);
    assert_eq!(g.obj(doctor).counters, 1); // your copy, not seat 2's
    assert_eq!(go(&mut g), 0); // only the first each turn
}

#[test]
fn change_of_plans_connives_each_target_in_your_order_and_phases_some_out() {
    let mut g = game2();
    let mice = put(&mut g, 0, "Armory Mice");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let idle = put(&mut g, 0, "Armory Mice");
    let x = hand(&mut g, 0, "Shock");
    let land = hand(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Change of Plans");
    act(&mut g, Action::CastX(c, 2));
    let mut asks: Vec<Vec<Action>> = Vec::new();
    let mut targets = vec![elf, mice];
    let mut discards = vec![land, x];
    run(&mut g, |g| {
        let l = g.legal_actions();
        match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Object(targets.pop().unwrap())),
            _ if matches!(g.decision, Some(Decision::LpPbAsk { .. })) => {
                asks.push(l.clone());
                if asks.len() == 1 {
                    Action::Pick(elf) // the Elves first
                } else if l.contains(&Action::Pick(mice)) {
                    Action::Pick(mice)
                } else {
                    Action::No
                }
            }
            _ => Action::Pick(discards.pop().unwrap()),
        }
    });
    assert_eq!(asks[0], vec![Action::Pick(mice), Action::Pick(elf)]);
    // The Elves connived first (the Shock), then the Mice (the Forest).
    assert_eq!(
        (g.obj(elf).counters, g.obj(mice).counters, g.obj(idle).counters),
        (1, 0, 0)
    );
    assert!(g.permanents(0).any(|c| c == elf) && !g.permanents(0).any(|c| c == mice));
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    assert!(g.permanents(0).any(|c| c == mice)); // phased in
}

#[test]
fn doctor_doom_drains_for_lands_and_has_a_villain_connive() {
    for n in [2, 4] {
        for (card, loss) in [("Forest", 2), ("Shock", 0)] {
            let mut g = multi(n);
            let doom = put(&mut g, 0, "Doctor Doom, King of Latveria");
            let mice = put(&mut g, 0, "Armory Mice");
            let x = hand(&mut g, 0, card);
            let before = life(&g);
            let mut offered = Vec::new();
            to_step(&mut g, Step::BeginCombat, |g| {
                offered.extend(object_targets(g));
                discarding(x)(g)
            });
            assert!(!offered.contains(&mice));
            assert!(g.keywords(doom).has(Keywords::MENACE));
            assert_eq!(g.obj(doom).counters, i32::from(loss == 0));
            for q in 0..n {
                assert_eq!(
                    before[q] - life(&g)[q],
                    if q == 0 { 0 } else { loss },
                    "seat {q} of {n}"
                );
            }
        }
    }
}

#[test]
fn glorious_purpose_pays_off_on_the_sixth_connive() {
    let mut g = game2();
    let plan = put(&mut g, 0, "Glorious Purpose");
    let c = put(&mut g, 0, "Kang, Temporal Tyrant");
    let theirs = put(&mut g, 1, "Kang, Temporal Tyrant");
    turn_of(&mut g, 1);
    let y = hand(&mut g, 1, "Forest");
    attack(&mut g, &[theirs], 0);
    run(&mut g, discarding(y));
    assert_eq!(g.obj(plan).kind_counters, 0);
    turn_of(&mut g, 0);
    let x = hand(&mut g, 0, "Forest");
    attack(&mut g, &[c], 1);
    run(&mut g, discarding(x));
    assert_eq!((g.obj(plan).kind_counters, g.obj(c).counters), (1, 1));
    // The sixth.
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    g.objects[plan.0 as usize].kind_counters = 5;
    let deep = on_top(&mut g, "Sol Ring"); // the fifth card down once a card is drawn
    let land = on_top(&mut g, "Forest");
    let keep = on_top(&mut g, "Shock");
    let ring = on_top(&mut g, "Sol Ring");
    let elf = on_top(&mut g, "Llanowar Elves");
    on_top(&mut g, "Plains"); // drawn by the connive
    let x = hand(&mut g, 0, "Forest");
    attack(&mut g, &[c], 1);
    let mut casts = vec![elf, ring];
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::FreeCast(p) => {
                assert_eq!(p, 0);
                casts.pop().map_or(Action::PassPriority, Action::Cast)
            }
            _ => discarding(x)(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(plan).zone, Zone::Graveyard);
    assert!([ring, elf].iter().all(|&c| g.obj(c).zone == Zone::Battlefield));
    assert!([keep, land].iter().all(|&c| g.obj(c).zone == Zone::Hand));
    assert_eq!(g.obj(deep).zone, Zone::Library);
}

#[test]
fn lethal_scheme_has_its_convokers_connive() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Swamp");
    }
    let a = put(&mut g, 0, "Armory Mice");
    let b = put(&mut g, 0, "Seedglaive Mentor");
    let victim = put(&mut g, 1, "Llanowar Elves");
    let x = hand(&mut g, 0, "Shock");
    let y = hand(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "Lethal Scheme");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(victim)));
    // Another creature that didn't convoke it.
    let late = put(&mut g, 0, "Armory Mice");
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(x), Action::Pick(y)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!([a, b, late].map(|c| g.obj(c).counters), [1, 1, 0]);
}

#[test]
fn lethal_scheme_paid_with_mana_connives_nothing() {
    let mut g = game2();
    let victim = put(&mut g, 1, "Llanowar Elves");
    let n = hand_len(&g, 0);
    cast_at(&mut g, 0, "Lethal Scheme", victim, first);
    assert_eq!((g.obj(victim).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
}

/// The number of Obscura Confluence's modes `a`, `b`, `c` (0..3, in order) together.
fn confluence_mode(want: [usize; 3]) -> u8 {
    let mut k = 0;
    for a in 0..3 {
        for b in a..3 {
            for c in b..3 {
                if [a, b, c] == want {
                    return k;
                }
                k += 1;
            }
        }
    }
    unreachable!()
}

#[test]
fn obscura_confluence_does_each_of_its_modes() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let scale = put(&mut g, q, "Blast-Furnace Hellkite");
        let mice = put(&mut g, 0, "Armory Mice");
        let back = graveyard(&mut g, q, "Llanowar Elves");
        let other = graveyard(&mut g, q, "Seedglaive Mentor");
        let not = graveyard(&mut g, q, "Shock");
        let x = hand(&mut g, 0, "Shock");
        let c = hand(&mut g, 0, "Obscura Confluence");
        act(&mut g, Action::CastModal(c, confluence_mode([0, 1, 2])));
        let mut targets = vec![Target::Player(q), Target::Object(mice), Target::Object(scale)];
        let mut asked = Vec::new();
        run(&mut g, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(targets.pop().unwrap()),
            Pending::Decide(p) if matches!(g.decision, Some(Decision::LpPbAsk { .. })) => {
                asked.push((p, g.legal_actions()));
                Action::Pick(other)
            }
            _ => Action::Pick(x),
        });
        assert_eq!(asked, vec![(q, vec![Action::Pick(back), Action::Pick(other)])]);
        assert_eq!(
            (g.obj(other).zone, g.obj(not).zone),
            (Zone::Hand, Zone::Graveyard)
        );
        assert_eq!(g.obj(mice).counters, 1);
        assert_eq!((g.power(scale), g.toughness(scale)), (1, 1));
        assert!(!g.keywords(scale).has(Keywords::FLYING));
        turn_of(&mut g, 1);
        assert_eq!(g.power(scale), 5);
        assert!(g.keywords(scale).has(Keywords::FLYING));
    }
}

#[test]
fn obscura_confluence_may_repeat_a_mode_on_one_creature() {
    let mut g = game2();
    let mice = put(&mut g, 1, "Armory Mice"); // its controller connives
    let shocks: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 1, "Shock")).collect();
    let c = hand(&mut g, 0, "Obscura Confluence");
    act(&mut g, Action::CastModal(c, confluence_mode([1, 1, 1])));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if let Pending::Decide(p) = g.pending {
            assert_eq!(p, 1);
            return *l
                .iter()
                .find(|a| shocks.iter().any(|&s| **a == Action::Pick(s)))
                .unwrap();
        }
        Action::Target(Target::Object(mice))
    });
    assert_eq!(g.obj(mice).counters, 3);
}

#[test]
fn villainous_hideout_pays_for_villains_and_has_one_connive() {
    // Its colored mana: a Villain spell, not another.
    for (card, ok) in [("Iron Monger, Sadistic Tycoon", true), ("Divination", false)] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Villainous Hideout");
        put(&mut g, 0, "Plains");
        put(&mut g, 0, "Plains");
        let c = hand(&mut g, 0, card);
        assert_eq!(g.legal_actions().contains(&Action::Cast(c)), ok, "{card}");
    }
    let mut g = game2();
    let land = put(&mut g, 0, "Villainous Hideout");
    let c = put(&mut g, 0, "Scorpion, Seething Striker");
    let mice = put(&mut g, 0, "Armory Mice");
    let x = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Activate(land, 0));
    let mut offered = object_targets(&g);
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        discarding(x)(g)
    });
    assert!(!offered.contains(&mice));
    assert_eq!((g.obj(c).counters, g.obj(land).tapped), (1, true));
    turn_of(&mut g, 1);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!g.legal_actions().contains(&Action::Activate(land, 0)));
}

#[test]
fn eumidian_wastewaker_costs_you_and_the_defending_player() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let c = put(&mut g, 0, "Eumidian Wastewaker");
        let land = hand(&mut g, 0, "Forest");
        let theirs = g.permanents(q).next().unwrap(); // one of their lands
        let counts =
            |g: &Game| -> Vec<usize> { (0..n).map(|p| hand_len(g, p) + g.permanents(p).count()).collect() };
        let (before, hand0) = (counts(&g), hand_len(&g, 0));
        attack(&mut g, &[c], q);
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let Pending::Decide(p) = g.pending else {
                return first(g);
            };
            asked.push(p);
            let l = g.legal_actions();
            assert!(!l.contains(&Action::No), "one or the other");
            Action::Pick(if p == 0 { land } else { theirs })
        });
        assert_eq!(asked, vec![0, q], "the active player first");
        assert_eq!(
            (g.obj(land).zone, g.obj(theirs).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(hand_len(&g, 0), hand0 - 1 + 2); // two land cards
        let after = counts(&g);
        for p in 1..n {
            assert_eq!(before[p] - after[p], usize::from(p == q), "seat {p} of {n}");
        }
    }
}

#[test]
fn spellbinding_soprano_makes_spells_cheaper_for_the_turn() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Spellbinding Soprano");
    for (p, land) in [(0, "Island"), (0, "Swamp"), (1, "Swamp"), (1, "Swamp")] {
        put(&mut g, p, land);
    }
    let div = hand(&mut g, 0, "Divination"); // {2}{U}
    let elf = hand(&mut g, 0, "Iron Monger, Sadistic Tycoon"); // {2}{B}, a creature
    let theirs = hand(&mut g, 1, "Murder"); // {1}{B}{B}
    assert!(!g.legal_actions().contains(&Action::Cast(div)));
    attack(&mut g, &[c], 1);
    settle(&mut g);
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!g.legal_actions().contains(&Action::Cast(theirs)), "yours only");
    to_step(&mut g, Step::Main2, first);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(div)) && !l.contains(&Action::Cast(elf)));
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(div)), "that turn only");
}

// ---- What the other players see of a choice ----

/// The choice being made: its kind as text.
fn asked(g: &Game) -> Option<String> {
    match g.decision {
        Some(Decision::LpPbAsk { why, .. }) => Some(format!("{why:?}")),
        _ => None,
    }
}

/// Plays on, answering with `f`, until a choice whose kind starts with `kind`.
fn until_asked(g: &mut Game, kind: &str, mut f: impl FnMut(&Game) -> Action) {
    for _ in 0..200 {
        if asked(g).is_some_and(|a| a.starts_with(&format!("W3cFPick({kind}"))) {
            return;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    panic!("never asked {kind}");
}

/// Player 0 is choosing among `cards`, hidden from the others: the choice's text names no object
/// but its source, only player 0 may answer, and what another player can work out
/// (`Game::determinize`) isn't fixed, while the chooser's view keeps each card.
fn hidden_from_others(g: &Game, kind: &str, cards: &[ObjId]) {
    assert_eq!(asked(g).unwrap(), format!("W3cFPick({kind})"));
    assert_eq!(g.pending, Pending::Decide(0));
    let Some(Decision::LpPbAsk { source, .. }) = g.decision else {
        panic!()
    };
    assert_eq!(g.obj(source).zone, Zone::Battlefield);
    for &c in cards {
        assert!(
            matches!(g.obj(c).zone, Zone::Library | Zone::Hand),
            "not revealed"
        );
        let name = g.def_of(c).name.clone();
        let seen = |viewer: usize| {
            (0..20).all(|seed| {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                h.def_of(c).name == name
            })
        };
        assert!(seen(0));
        for q in 1..g.n_players() {
            assert!(!seen(q), "seat {q} can't tell {name}");
        }
    }
}

#[test]
fn hidden_cards_on_offer_stay_hidden_from_the_other_players() {
    for n in [2, 4] {
        // Whiskervale Forerunner: the top five; then the revealed card is public.
        let mut g = multi(n);
        let c = put(&mut g, 0, "Whiskervale Forerunner");
        let big = on_top(&mut g, "Blast-Furnace Hellkite");
        let elf = on_top(&mut g, "Llanowar Elves");
        let s = hand(&mut g, 0, "Expedite");
        act(&mut g, Action::Cast(s));
        until_asked(&mut g, "ForerunnerReveal", |g| {
            let t = Action::Target(Target::Object(c));
            assert!(g.legal_actions().contains(&t));
            t
        });
        hidden_from_others(&g, "ForerunnerReveal", &[elf]);
        act(&mut g, Action::Pick(elf));
        assert_eq!(asked(&g).unwrap(), format!("W3cFPick(ForerunnerPut({elf:?}))"));
        for viewer in 0..n {
            let mut h = g.clone();
            h.determinize(viewer, 7);
            assert_eq!(h.def_of(elf).name, "Llanowar Elves", "revealed to all");
            if viewer == 0 {
                assert_eq!(h.def_of(big).name, "Blast-Furnace Hellkite", "looked at");
            }
        }

        // Paladin Elizabeth Taggerdy: a card in hand, also while its attack is chosen.
        let mut g = multi(n);
        let paladin = put(&mut g, 0, "Paladin Elizabeth Taggerdy");
        let mut who = squadmates(&mut g, 2);
        who.push(paladin);
        let small = hand(&mut g, 0, "Seedglaive Mentor");
        attack(&mut g, &who, 1);
        until_asked(&mut g, "AttackingCard", first);
        hidden_from_others(&g, "AttackingCard", &[small]);
        act(&mut g, Action::Pick(small));
        if n > 2 {
            assert_eq!(
                asked(&g).unwrap(),
                "W3cFPick(AttackWhat)",
                "still in hand: not named"
            );
        }

        // Emergent Woodwurm: the top cards.
        let mut g = multi(n);
        let mice = put(&mut g, 0, "Armory Mice");
        let land = on_top(&mut g, "Forest");
        back(&mut g, "Emergent Woodwurm", Some(mice));
        attack(&mut g, &[mice], 1);
        until_asked(&mut g, "TopPut", first);
        hidden_from_others(&g, "TopPut", &[land]);
    }
}

// ---- Encore given to cards in a graveyard ----

/// Player 0's Activate options for `c`.
fn activations_of(g: &Game, c: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Activate(x, _) if *x == c))
        .collect()
}

/// Whether player 0 can activate `c` with only `lands` of `land` besides `granter`.
fn encorable_with(granter: &str, card: &str, land: &str, lands: usize) -> bool {
    let mut g = game_with(2, 0);
    for _ in 0..lands {
        put(&mut g, 0, land);
    }
    put(&mut g, 0, granter);
    let c = graveyard(&mut g, 0, card);
    !activations_of(&g, c).is_empty()
}

#[test]
fn graywaters_fixer_gives_outlaws_encore_for_their_mana_value() {
    for (n, seats) in [(2, 1), (4, 3)] {
        let mut g = multi(n);
        let fixer = put(&mut g, 0, "Graywater's Fixer");
        let theirs = graveyard(&mut g, 1, "Universal Automaton");
        let bird = graveyard(&mut g, 0, "Baleful Strix"); // no outlaw; a changeling is one
        let held = hand(&mut g, 0, "Universal Automaton");
        let c = graveyard(&mut g, 0, "Universal Automaton");
        assert!(activations_of(&g, bird).is_empty() && activations_of(&g, theirs).is_empty());
        assert!(activations_of(&g, held).is_empty());
        assert_eq!(activations_of(&g, c), [Action::Activate(c, 0)]);
        act(&mut g, Action::Activate(c, 0));
        assert_eq!(g.obj(c).zone, Zone::Exile);
        // It resolves even with the Fixer someone else's.
        g.objects[fixer.0 as usize].controller = 1;
        settle(&mut g);
        let made = tokens(&g, 0, "Universal Automaton");
        assert_eq!(made.len(), seats, "{n} seats");
        to_attacks(&mut g);
        for (i, &t) in made.iter().enumerate() {
            let at = if n == 2 {
                Action::Attack(t)
            } else {
                Action::AttackPlayer(t, i + 1)
            };
            assert_eq!(attacks_of(&g, t), [at], "its own opponent");
            act(&mut g, at);
        }
        act(&mut g, Action::FinishAttacks);
        to_step(&mut g, Step::End, first);
        assert!(tokens(&g, 0, "Universal Automaton").is_empty(), "sacrificed");
    }
}

#[test]
fn a_granted_encore_ends_with_its_granter_and_costs_the_mana_value() {
    for lands in [0, 1] {
        assert_eq!(
            encorable_with("Graywater's Fixer", "Universal Automaton", "Island", lands),
            lands == 1
        );
    }
    let mut g = game2();
    let fixer = put(&mut g, 0, "Graywater's Fixer");
    let c = graveyard(&mut g, 0, "Universal Automaton");
    cast_at(&mut g, 0, "Murder", fixer, first);
    assert_eq!(g.obj(fixer).zone, Zone::Graveyard);
    assert!(activations_of(&g, c).is_empty());
    assert!(activations_of(&g, fixer).is_empty());
}

#[test]
fn wire_surgeons_give_artifact_creatures_encore_for_their_mana_cost() {
    // Baleful Strix, {U}{B}: the colors matter.
    assert!(!encorable_with("Wire Surgeons", "Baleful Strix", "Island", 2));
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Wire Surgeons");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Swamp");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let mask = graveyard(&mut g, 0, "Mask of the Schemer");
    let c = graveyard(&mut g, 0, "Baleful Strix");
    assert!(activations_of(&g, elf).is_empty(), "not an artifact");
    assert!(activations_of(&g, mask).is_empty(), "not a creature");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Baleful Strix").len(), 1);
    assert_eq!(hand_len(&g, 0), before + 1, "the token entered");
    // Goldhound's own ability comes first.
    let mut g = game2();
    put(&mut g, 0, "Wire Surgeons");
    let dog = graveyard(&mut g, 0, "Goldhound");
    assert_eq!(activations_of(&g, dog), [Action::Activate(dog, 1)]);
    act(&mut g, Action::Activate(dog, 1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goldhound").len(), 1);
}

#[test]
fn granted_encores_that_cost_the_same_are_offered_once() {
    let mut g = game2();
    put(&mut g, 0, "Wire Surgeons");
    put(&mut g, 0, "Graywater's Fixer");
    let c = graveyard(&mut g, 0, "Universal Automaton"); // {1} by either
    let pirate = graveyard(&mut g, 0, "Impulsive Pilferer");
    assert_eq!(activations_of(&g, c), [Action::Activate(c, 0)]);
    // Its own encore ({3}{R}) and the Fixer's ({1}).
    let both = [Action::Activate(pirate, 0), Action::Activate(pirate, 1)];
    assert_eq!(activations_of(&g, pirate), both);
}

#[test]
fn sliver_gravemother_frees_slivers_from_the_legend_rule() {
    let mut g = game2();
    let a = put(&mut g, 0, "Sliver Gravemother");
    let b = put(&mut g, 0, "Sliver Gravemother");
    let x = put(&mut g, 0, "Kamiz, Obscura Oculus");
    let y = put(&mut g, 0, "Kamiz, Obscura Oculus");
    cast_at(&mut g, 0, "Expedite", a, first);
    assert!([a, b, y].iter().all(|&c| g.obj(c).zone == Zone::Battlefield));
    assert_eq!(g.obj(x).zone, Zone::Graveyard, "not a Sliver");
}

#[test]
fn sliver_gravemother_encores_slivers_and_itself() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sliver Gravemother");
        let elf = graveyard(&mut g, 0, "Llanowar Elves");
        let c = graveyard(&mut g, 0, "Gemhide Sliver");
        assert!(activations_of(&g, elf).is_empty());
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Gemhide Sliver").len(), n - 1);
        // Its own encore: legendary tokens that all stay, one for each opponent.
        let mut g = multi(n);
        let made = encore(&mut g, "Sliver Gravemother", first);
        assert_eq!(made.len(), n - 1);
    }
}
