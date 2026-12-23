//! Cards push 3, lane L4. Scripts in src/scripts/w3_l4.rs. Helpers copied from tests/w2_l8.rs (from
//! tests/trc_tb.rs) and tests/week_wa.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// The first of `want` that's legal now (else the first legal action).
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// The names of the cards offered as picks now, sorted.
fn pick_names(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = g
        .legal_actions()
        .iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(g.def_of(*c).name.clone()),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

/// The index of `id`'s activated ability that's legal now, if any.
fn ability(g: &Game, id: ObjId) -> Option<usize> {
    g.legal_actions().into_iter().find_map(|a| match a {
        Action::Activate(x, n) if x == id => Some(n),
        _ => None,
    })
}

/// Player 0 declares `attackers`, then the triggers wait for answers.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn every_lane_w3_l4_card_is_supported() {
    // Parked (each needs a bolt-core piece): Adriana (no granted melee on other creatures), Anowon
    // (no each-player-sacrifices-a-non-Vampire), Hordewing Skaab (no Zombies-deal-combat-damage
    // trigger drawing per opponent dealt damage), Blast-Furnace Hellkite (no artifact offering),
    // Ultima (no blight-counter land rewrite, no extra {C} per land tap), Accumulate Wisdom (no
    // Lesson count for the take-all branch), Cemetery Prowler (no discount by card types exiled
    // with it), Brokkos (no mutate), Guide of Souls (no "becomes an Angel" plus the paid energy
    // reflexive trigger), Lightning, Army of One (no stagger damage doubling), Winota (no put a
    // Human creature card tapped and attacking), Raiyuu (no Samurai-or-Warrior-attacks-alone
    // trigger), Security Bypass (no aura-granted unblockable-alone or granted connive), Disaster
    // Radius (no reveal-a-creature cost with its mana value as X), Solemn Recruit (no revolt condition), Folk Hero (no
    // Background-granted shared-creature-type trigger), Heroes' Podium (no per-other-legendary
    // anthem, no legendary pick), Cleansing Beam (no radiance), Chaos Dragon (no d20 attack
    // restriction), Novijen and Shaile (no counters on each creature that entered this turn, only
    // green ones), Wolfcaller's Howl (no count of opponents with four or more cards in hand),
    // Stoneshock Giant (the can't-block effect covers your creatures too), Kefka (no random exile
    // with free casts and life loss), Spreading Insurrection (storm copies can't take new targets),
    // Glowing One (no rad to the damaged player, no per-card mill trigger), Tuvok (no attack
    // redirect), Director Nick Fury (no Hero discount or Hero pick), Hour of Eternity (no X-target
    // copies as 4/4 black Zombies), Mirror-Style Master (no backup, no modified-attacker copies),
    // Coward // Killer (no Coward type change, no time travel), Vault 13 (no per-player exile with
    // the return-two chapter), Crystalline Resonance (no become-a-copy until your next turn), The
    // Eighth Doctor (no historic cast from graveyard), Walking Skyscraper (no discount per modified
    // creature), Sloppity Bilepiper (no next-creature-spell cascade), Decoy Gambit (no
    // bounce-unless-you-draw choice), Majestic Myriarch (no twice-creatures P/T, no keyword copy),
    // As Foretold (no free cast by time counters), Veronica (no Junk token or first-nonland-discard
    // trigger), Furnace Celebration (no sacrifice-another-permanent trigger), Imperial Recovery Unit
    // (no creature-or-Vehicle graveyard card filter), Midnight Arsonist (no up-to-X targets by
    // Vampires), Nascent Metamorph (no reveal-until-creature copy), Anrakyr (no cast for life),
    // Court of Ire (no 2-else-7-if-monarch damage), Vesuvan Shapeshifter (no face-down turn on the
    // copy), Malanthrope (no counters per creature card exiled), Crown of Doom (no give-control to
    // target player), Heart-Piercer Manticore (no damage by sacrificed power on a trigger, no
    // embalm), Mirko (no surveil-only trigger), Sinister Concierge (no grant suspend),
    // Changing Loyalty (no replicate).
    // Token parks: Down in the Valley (also a saga that gains landfall) needs "Elf, 1/1 green Elf
    // creature token"; Sophia needs "Tiny, a legendary 2/2 green Dog Detective creature token with
    // trample"; Wingmate Roc needs "Bird, 3/4 white Bird creature token with flying"; Zendikar's
    // Roil needs "Elemental, 2/2 green Elemental creature token".
    for name in bolt_cards::scripts::W3_L4_SCRIPTED {
        supported(name);
    }
}

#[test]
fn boughside_wanderers_finds_a_permanent_and_grows_on_landfall() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Boughside Wanderers");
    for name in ["Sol Ring", "Hero's Downfall", "Grizzly Bears", "Island"] {
        g.add_card(0, cid(name), Zone::Library);
    }
    act(&mut g, Action::Cast(w));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        pick_names(&g),
        ["Grizzly Bears", "Island", "Sol Ring"],
        "permanent cards only"
    );
    let bears = g.players[0]
        .library
        .iter()
        .copied()
        .find(|&c| g.def_of(c).name == "Grizzly Bears")
        .unwrap();
    act(&mut g, Action::Pick(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!((g.power(w), g.toughness(w)), (6, 6));
}

#[test]
fn skinrender_puts_three_minus_counters_on_a_creature() {
    let mut g = game2();
    let big = put(&mut g, 1, "Boughside Wanderers");
    let s = hand(&mut g, 0, "Skinrender");
    cast_with(&mut g, s, pick(vec![Target::Object(big)]));
    assert_eq!((g.power(big), g.toughness(big)), (1, 1));
}

#[test]
fn vessel_of_endless_rest_tucks_a_graveyard_card_and_taps_for_any_color() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vessel of Endless Rest");
    cast_with(&mut g, v, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Library);
    assert_eq!(g.players[1].library.first().copied(), Some(x), "the bottom");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(v, 2));
    assert!(g.players[0].pool[0].colors[2]);
}

#[test]
fn nomads_assembly_makes_kor_soldiers_per_creature_and_rebounds() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Nomads' Assembly");
    cast_with(&mut g, c, first);
    let kor = tokens(&g, 0, "Kor Soldier");
    assert_eq!(kor.len(), 2);
    assert!(g.colors_of(kor[0])[0], "white");
    assert_eq!(g.obj(c).zone, Zone::Exile, "rebound");
    g.start_turn(5, 0);
    while !matches!(g.pending, Pending::FreeCast(0)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "cast from exile: no rebound");
    assert_eq!(
        tokens(&g, 0, "Kor Soldier").len(),
        6,
        "four creatures at the rebound"
    );
}

#[test]
fn vashta_nerada_grows_only_after_a_death() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vashta Nerada");
    assert!(g.keywords(v).has(Keywords::SHADOW) && g.keywords(v).has(Keywords::INDESTRUCTIBLE));
    advance(&mut g, |g| g.step == Step::Cleanup);
    assert_eq!(g.obj(v).counters, 0, "nothing died");
    let bears = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    let s = hand(&mut g, 0, "Skinrender");
    cast_with(&mut g, s, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    advance(&mut g, |g| g.step == Step::Cleanup);
    assert_eq!(g.obj(v).counters, 1);
}

#[test]
fn trygon_prime_grows_itself_and_another_attacker_which_cant_be_blocked() {
    let mut g = game2();
    let t = put(&mut g, 0, "Trygon Prime");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[t, bears]);
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bears) && !offered.contains(&t),
        "another attacker"
    );
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(t).counters, 1);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(t).has(Keywords::UNBLOCKABLE));
}

#[test]
fn the_wasp_shields_a_hero_and_taps_a_defender() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "The Wasp, Winsome Avenger");
    act(&mut g, Action::Cast(w));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&w) && !offered.contains(&bears), "a Hero");
    run(&mut g, pick(vec![Target::Object(w)]));
    assert!(g.keywords(w).has(Keywords::HEXPROOF));

    let mut g = game2();
    let w = put(&mut g, 0, "The Wasp, Winsome Avenger");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[w]);
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert!(g.obj(theirs).tapped);
}

#[test]
fn the_balrog_of_moria_cycles_for_treasures_and_exiles_on_death() {
    let mut g = game2();
    let b = hand(&mut g, 0, "The Balrog of Moria");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n, "-1 cycled, +1 drawn");
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);

    let mut g = game2();
    let b = put(&mut g, 0, "The Balrog of Moria");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ig = hand(&mut g, 0, "Infernal Grasp");
    cast_with(
        &mut g,
        ig,
        prefer(vec![
            Action::Target(Target::Object(b)),
            Action::Yes,
            Action::Target(Target::Object(theirs)),
        ]),
    );
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
}

#[test]
fn crack_in_time_exiles_on_entering_and_each_first_main_phase() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crack in Time");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(c).time_counters, 3);
    let b = put(&mut g, 1, "Trygon Prime");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(c).time_counters, 2);
    assert_eq!(g.obj(b).zone, Zone::Exile);
}

#[test]
fn spectral_shepherd_returns_a_spirit_you_control() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spectral Shepherd");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&s) && !offered.contains(&bears), "Spirits only");
    run(&mut g, pick(vec![Target::Object(s)]));
    assert_eq!(g.obj(s).zone, Zone::Hand);
}

#[test]
fn sceptre_of_eternal_glory_makes_three_with_three_same_named_lands() {
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Sceptre of Eternal Glory");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Island");
    assert_eq!(ability(&g, s), None, "two Plains");
    put(&mut g, 0, "Plains");
    let n = ability(&g, s).expect("three Plains");
    act(&mut g, Action::Activate(s, n));
    while let Pending::Decide(_) = g.pending {
        let a = g.legal_actions()[0];
        act(&mut g, a);
    }
    assert_eq!(g.players[0].pool.len(), 3, "{:?}", g.players[0].pool);
}

#[test]
fn soul_of_innistrad_returns_up_to_three_creatures_from_play_and_from_the_graveyard() {
    let mut g = game_with(2, 0);
    for _ in 0..10 {
        put(&mut g, 0, "Swamp");
    }
    let soul = put(&mut g, 0, "Soul of Innistrad");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Llanowar Elves");
    let c = graveyard(&mut g, 0, "Grizzly Bears");
    let land = graveyard(&mut g, 0, "Forest");
    assert!(
        !g.legal_actions().contains(&Action::Activate(soul, 1)),
        "the second ability works only from the graveyard"
    );
    act(&mut g, Action::Activate(soul, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Object(land))),
        "creature cards only"
    );
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Object(a))),
        "no card picked twice"
    );
    act(&mut g, Action::Target(Target::Object(b)));
    assert!(
        g.legal_actions().contains(&Action::No),
        "up to three: stop at two"
    );
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone, g.obj(c).zone),
        (Zone::Hand, Zone::Hand, Zone::Graveyard)
    );
    assert_eq!(g.obj(soul).zone, Zone::Battlefield);

    // From the graveyard, exiling itself as the cost; zero targets is legal.
    let dead = graveyard(&mut g, 0, "Soul of Innistrad");
    act(&mut g, Action::Activate(dead, 1));
    act(&mut g, Action::Target(Target::Object(c)));
    act(&mut g, Action::No);
    assert_eq!(g.obj(dead).zone, Zone::Exile, "exiled as the cost");
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
}
