//! Cards push 5, lane scope: the cards core lane scope's pieces unlock (src/scripts/w5_scope.rs).
//! Helpers copied from tests/w5_std1.rs and tests/w5_core_small.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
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

/// Declares the attacks (creature, seat) and resolves what triggers.
fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, first);
}

/// Passes until blockers are asked for; the blocks offered then (none if no block was possible,
/// so the defender was never asked).
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let past = [
            Step::FirstStrikeDamage,
            Step::CombatDamage,
            Step::EndCombat,
            Step::Main2,
            Step::End,
        ];
        if past.contains(&g.step) {
            return vec![];
        }
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering Yes to every "may".
fn turn_of(g: &mut Game, turn: u32, q: usize) {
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
            _ => yes(g),
        };
        act(g, a);
    }
}

/// Yes if it's offered, else the first legal action.
fn yes(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can_cast(g: &Game, c: ObjId) -> bool {
    g.legal_actions().contains(&Action::Cast(c))
}

/// Passes to the beginning of combat of the active player's turn (an instant-speed window).
fn to_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat && matches!(g.pending, Pending::Priority(_))
    });
}

/// Answers `x` as the target when offered, else Yes, else the first legal action.
fn aim(x: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(x)) {
            Action::Target(x)
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    }
}

// ---- commander creatures ----

#[test]
fn bastion_protector_pumps_commander_creatures_you_control() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Bastion Protector");
    let c = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.commanders[0] = Some(c);
    g.commanders[2] = Some(theirs);
    assert_eq!(pt(&g, c), (4, 4));
    assert!(kw(&g, c, Keywords::INDESTRUCTIBLE));
    assert_eq!(pt(&g, other), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2), "an opponent's commander");
}

#[test]
fn guardian_augmenter_pumps_and_hexproofs_commanders() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Guardian Augmenter");
    let c = put(&mut g, 0, "Grizzly Bears");
    let rock = put(&mut g, 0, "Mind Stone");
    let other = put(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(c);
    g.partners[0] = Some(rock);
    assert_eq!(pt(&g, c), (4, 4));
    assert!(kw(&g, c, Keywords::HEXPROOF));
    assert!(kw(&g, rock, Keywords::HEXPROOF), "commanders: any permanent");
    assert_eq!(pt(&g, other), (2, 2));
    assert!(!kw(&g, other, Keywords::HEXPROOF));
}

#[test]
fn bloodsworn_steward_gives_commander_creatures_haste() {
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Bloodsworn Steward");
    let c = put(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(c);
    assert_eq!(pt(&g, c), (4, 4));
    assert!(kw(&g, c, Keywords::HASTE));
    assert_eq!(pt(&g, s), (4, 4));
}

// ---- the Lieges ----

#[test]
fn creakwood_liege_pumps_other_black_and_green_and_makes_worms() {
    let mut g = game_with(2, 1);
    let l = put(&mut g, 0, "Creakwood Liege");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let lesson = put(&mut g, 0, "Plaxcaster Frogling"); // green and blue
    let theirs = put(&mut g, 1, "Llanowar Elves");
    assert_eq!(pt(&g, l), (2, 2), "not itself");
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, ghoul), (3, 3));
    assert_eq!(pt(&g, lesson), (1, 1), "a 0/0 graft creature, green once");
    assert_eq!(pt(&g, theirs), (1, 1));
    turn_of(&mut g, 5, 0);
    let worms: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == "Worm")
        .collect();
    assert_eq!(worms.len(), 1);
    assert_eq!(pt(&g, worms[0]), (3, 3), "a black and green Worm, both pumps");
}

#[test]
fn murkfiend_liege_untaps_green_and_blue_on_other_players_untap_steps() {
    let mut g = game_with(4, 0);
    let l = put(&mut g, 0, "Murkfiend Liege");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let goblin = put(&mut g, 0, "Goblin Guide");
    assert_eq!(pt(&g, l), (4, 4));
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, looter), (2, 2));
    assert_eq!(pt(&g, goblin), (2, 2));
    for x in [l, elf, looter, goblin] {
        g.objects[x.0 as usize].tapped = true;
    }
    turn_of(&mut g, 5, 2);
    assert!(!tapped(&g, l) && !tapped(&g, elf) && !tapped(&g, looter));
    assert!(tapped(&g, goblin), "red");
}

#[test]
fn balefire_liege_hits_a_far_player_on_red_and_gains_on_white() {
    let mut g = game_with(4, 2);
    let l = put(&mut g, 0, "Balefire Liege");
    let lions = put(&mut g, 0, "Savannah Lions");
    let goblin = put(&mut g, 0, "Goblin Guide");
    assert_eq!(pt(&g, l), (2, 4));
    assert_eq!(pt(&g, lions), (3, 2));
    assert_eq!(pt(&g, goblin), (3, 3));
    let r = hand(&mut g, 0, "Goblin Guide");
    cast(&mut g, r, aim(Target::Player(2)));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    let w = hand(&mut g, 0, "Savannah Lions");
    cast(&mut g, w, first);
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
}

#[test]
fn deathbringer_liege_taps_then_destroys_a_tapped_creature() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Deathbringer Liege");
    let far = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Grizzly Bears");
    // A black spell while it's untapped: nothing.
    let b = hand(&mut g, 0, "Diregraf Ghoul");
    cast(&mut g, b, aim(obj(far)));
    assert_eq!(zone(&g, far), Zone::Battlefield);
    let w = hand(&mut g, 0, "Savannah Lions");
    cast(&mut g, w, aim(obj(far)));
    assert!(tapped(&g, far));
    let b = hand(&mut g, 0, "Diregraf Ghoul");
    cast(&mut g, b, aim(obj(far)));
    assert_eq!(zone(&g, far), Zone::Graveyard);
    assert_eq!(zone(&g, other), Zone::Battlefield);
}

#[test]
fn deathbringer_liege_a_white_and_black_spell_taps_then_destroys() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Deathbringer Liege");
    let far = put(&mut g, 2, "Grizzly Bears");
    let second = hand(&mut g, 0, "Deathbringer Liege");
    cast(&mut g, second, aim(obj(far)));
    assert_eq!(
        zone(&g, far),
        Zone::Graveyard,
        "the tap resolves first, then the destroy"
    );
}

#[test]
fn glen_elendra_liege_pumps_other_blue_and_black() {
    let mut g = game_with(2, 1);
    let l = put(&mut g, 0, "Glen Elendra Liege");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(pt(&g, l), (2, 3));
    assert_eq!(pt(&g, looter), (2, 2));
    assert_eq!(pt(&g, ghoul), (3, 3));
    assert_eq!(pt(&g, elf), (1, 1));
}

// ---- nontoken ----

#[test]
fn thraben_watcher_and_always_watching_skip_tokens() {
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Thraben Watcher");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, w), (2, 2), "other");
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(kw(&g, bear, Keywords::VIGILANCE));
    put(&mut g, 0, "Always Watching");
    assert_eq!(pt(&g, w), (3, 3));
    assert_eq!(pt(&g, bear), (4, 4));
    let pest = g.defs.iter().position(|d| d.token && d.name == "Pest").unwrap();
    let p = g.add_card(0, pest, Zone::Battlefield);
    assert_eq!(pt(&g, p), (1, 1), "a token");
    assert!(!kw(&g, p, Keywords::VIGILANCE));
}

// ---- anyone's ----

#[test]
fn bad_moon_pumps_every_black_creature() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Bad Moon");
    let mine = put(&mut g, 0, "Diregraf Ghoul");
    let far = put(&mut g, 2, "Vampire Nighthawk");
    let elf = put(&mut g, 2, "Llanowar Elves");
    assert_eq!(pt(&g, mine), (3, 3));
    assert_eq!(pt(&g, far), (3, 4));
    assert_eq!(pt(&g, elf), (1, 1));
}

#[test]
fn celestial_crusader_pumps_other_white_creatures_and_has_split_second() {
    let mut g = game_with(4, 1);
    let c = put(&mut g, 0, "Celestial Crusader");
    let far = put(&mut g, 2, "Savannah Lions");
    assert_eq!(pt(&g, c), (2, 2));
    assert_eq!(pt(&g, far), (3, 2));
    assert!(g.def_of(c).split_second);
}

#[test]
fn field_marshal_gives_other_soldiers_first_strike() {
    let mut g = game_with(4, 1);
    let m = put(&mut g, 0, "Field Marshal");
    let other = put(&mut g, 2, "Field Marshal");
    let bear = put(&mut g, 2, "Grizzly Bears");
    assert_eq!(pt(&g, m), (3, 3), "the other Marshal's");
    assert_eq!(pt(&g, other), (3, 3));
    assert!(kw(&g, other, Keywords::FIRST_STRIKE));
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn lord_of_the_undead_pumps_other_zombies_and_returns_one() {
    let mut g = game_with(4, 2);
    let l = put(&mut g, 0, "Lord of the Undead");
    let far = put(&mut g, 2, "Diregraf Ghoul");
    assert_eq!(pt(&g, l), (2, 2));
    assert_eq!(pt(&g, far), (3, 3));
    let z = graveyard(&mut g, 0, "Gravedigger");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![obj(z)]));
    assert_eq!(zone(&g, z), Zone::Hand);
}

#[test]
fn elvish_champion_gives_other_elves_forestwalk() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Elvish Champion");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Llanowar Elves");
    put(&mut g, 2, "Forest");
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, theirs), (2, 2));
    attack(&mut g, &[(elf, 2)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(theirs, elf)), "{offered:?}");
}

#[test]
fn goblin_king_gives_other_goblins_mountainwalk_against_the_far_seat() {
    for mountain in [true, false] {
        let mut g = game_with(4, 0);
        let k = put(&mut g, 0, "Goblin King");
        let gob = put(&mut g, 0, "Goblin Guide");
        let blocker = put(&mut g, 2, "Grizzly Bears");
        let their_goblin = put(&mut g, 2, "Goblin Guide");
        put(&mut g, 1, "Mountain");
        if mountain {
            put(&mut g, 2, "Mountain");
        }
        assert_eq!(pt(&g, gob), (3, 3));
        assert_eq!(pt(&g, their_goblin), (3, 3), "anyone's Goblins");
        assert_eq!(pt(&g, k), (2, 2));
        attack(&mut g, &[(gob, 2), (k, 2)]);
        let offered = blocks_offered(&mut g);
        assert_eq!(!offered.contains(&(blocker, gob)), mountain, "{offered:?}");
        assert!(offered.contains(&(blocker, k)));
    }
}

#[test]
fn death_baron_pumps_skeletons_and_other_zombies_you_control() {
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Death Baron");
    let z = put(&mut g, 0, "Diregraf Ghoul");
    let theirs = put(&mut g, 1, "Diregraf Ghoul");
    let shape = put(&mut g, 0, "Changeling Outcast"); // a Skeleton and a Zombie: once
    assert_eq!(pt(&g, b), (2, 2));
    assert_eq!(pt(&g, z), (3, 3));
    assert!(kw(&g, z, Keywords::DEATHTOUCH));
    assert_eq!(pt(&g, theirs), (2, 2));
    assert_eq!(pt(&g, shape), (2, 2));
}

#[test]
fn spider_ham_makes_food_and_pumps_other_animals() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Spider-Ham, Peter Porker");
    let lions = put(&mut g, 0, "Savannah Lions");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    cast(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    assert_eq!(pt(&g, lions), (3, 2));
    assert_eq!(pt(&g, bear), (3, 3));
    assert_eq!(pt(&g, elf), (1, 1));
    assert_eq!(pt(&g, c), (2, 2), "other");
}

#[test]
fn ultron_pumps_other_robots_and_constructs() {
    let mut g = game_with(2, 1);
    let u = put(&mut g, 0, "Ultron, Machine Overlord");
    let memnite = put(&mut g, 0, "Memnite");
    let thopter = put(&mut g, 0, "Ornithopter");
    assert_eq!(pt(&g, u), (4, 4));
    assert_eq!(pt(&g, memnite), (3, 3));
    assert_eq!(pt(&g, thopter), (0, 2));
}

// ---- attacking, tapped legendary ----

#[test]
fn crossway_troublemakers_arms_attacking_vampires_and_draws_on_death() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Crossway Troublemakers");
    let v = put(&mut g, 0, "Bloodflow Connoisseur");
    let home = put(&mut g, 0, "Bloodflow Connoisseur");
    assert!(!kw(&g, v, Keywords::DEATHTOUCH));
    attack(&mut g, &[(v, 2)]);
    assert!(kw(&g, v, Keywords::DEATHTOUCH) && kw(&g, v, Keywords::LIFELINK));
    assert!(!kw(&g, home, Keywords::DEATHTOUCH), "not attacking");

    // A Vampire you control dies: pay 2 life, draw.
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Crossway Troublemakers");
    let v = put(&mut g, 0, "Bloodflow Connoisseur");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = hand_len(&g, 0);
    cast(&mut g, bolt, aim(obj(v)));
    assert_eq!(zone(&g, v), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before, "the Bolt left, a card was drawn");
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn blight_mound_pests_and_tokens_on_nontoken_deaths() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Blight Mound");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, aim(obj(bear)));
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1);
    let pest = pests[0];
    assert_eq!(pt(&g, pest), (1, 1));
    g.objects[pest.0 as usize].since_turn = 0;
    attack(&mut g, &[(pest, 2)]);
    assert_eq!(pt(&g, pest), (2, 1));
    assert!(kw(&g, pest, Keywords::MENACE));
}

#[test]
fn feral_appetite_exiles_and_makes_a_pest_for_a_creature_card() {
    let mut g = game_with(4, 2);
    let f = put(&mut g, 0, "Feral Appetite");
    let bear = graveyard(&mut g, 2, "Grizzly Bears");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    activate(&mut g, f, 0, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1);
    activate(&mut g, f, 0, pick(vec![obj(bolt)]));
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1, "not a creature card");
}

#[test]
fn elderfang_venom_drains_each_opponent_when_an_elf_dies() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Elderfang Venom");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, aim(obj(bear)));
    assert_eq!(life(&g), vec![40, 40, 40, 40], "not an Elf");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, aim(obj(elf)));
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Elderfang Venom");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(elf, 2), (bear, 2)]);
    assert!(kw(&g, elf, Keywords::DEATHTOUCH));
    assert!(!kw(&g, bear, Keywords::DEATHTOUCH));
}

#[test]
fn the_seriema_tutors_and_shields_other_tapped_legends() {
    let mut g = game_with(2, 3);
    let legend = g.add_card(0, cid("Ms. Bumbleflower"), Zone::Library);
    let s = hand(&mut g, 0, "The Seriema");
    let mut seen = vec![];
    cast(&mut g, s, |g: &Game| {
        let l = g.legal_actions();
        seen.push(format!("{:?} {:?}", g.decision, l));
        if l.contains(&Action::Pick(legend)) {
            Action::Pick(legend)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, s), Zone::Battlefield, "{seen:?}");
    assert_eq!(zone(&g, legend), Zone::Hand, "{seen:?}");
    let tapped_legend = put(&mut g, 0, "Ms. Bumbleflower");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[tapped_legend.0 as usize].tapped = true;
    g.objects[bear.0 as usize].tapped = true;
    assert!(
        kw(&g, tapped_legend, Keywords::INDESTRUCTIBLE),
        "not a station ability"
    );
    assert!(!kw(&g, bear, Keywords::INDESTRUCTIBLE), "not legendary");
    g.objects[tapped_legend.0 as usize].tapped = false;
    assert!(!kw(&g, tapped_legend, Keywords::INDESTRUCTIBLE), "untapped");
}

#[test]
fn marwyn_hexproofs_lands_and_returns_a_land_card() {
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Marwyn, the Preserver");
    let forest = put(&mut g, 0, "Forest");
    let theirs = put(&mut g, 1, "Forest");
    assert!(kw(&g, forest, Keywords::HEXPROOF));
    assert!(!kw(&g, theirs, Keywords::HEXPROOF));
    let land = graveyard(&mut g, 0, "Island");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![obj(land)]));
    assert_eq!(zone(&g, land), Zone::Hand);
}

#[test]
fn fountain_watch_gives_artifacts_and_enchantments_shroud() {
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Fountain Watch");
    let rock = put(&mut g, 0, "Mind Stone");
    let moon = put(&mut g, 0, "Bad Moon");
    let theirs = put(&mut g, 1, "Mind Stone");
    assert!(kw(&g, rock, Keywords::SHROUD));
    assert!(kw(&g, moon, Keywords::SHROUD));
    assert!(!kw(&g, theirs, Keywords::SHROUD));
    assert!(!kw(&g, w, Keywords::SHROUD));
}

// ---- flash for a kind of spell ----

#[test]
fn shimmer_myr_casts_artifacts_at_instant_speed() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Shimmer Myr");
    let rock = hand(&mut g, 0, "Mind Stone");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    to_combat(&mut g);
    assert!(can_cast(&g, rock));
    assert!(!can_cast(&g, bear));
}

#[test]
fn raff_capashen_casts_historic_spells_at_instant_speed() {
    let mut g = game_with(2, 5);
    put(&mut g, 0, "Raff Capashen, Ship's Mage");
    let rock = hand(&mut g, 0, "Mind Stone");
    let legend = hand(&mut g, 0, "Sliver Hivelord");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    to_combat(&mut g);
    assert!(can_cast(&g, rock));
    assert!(can_cast(&g, legend));
    assert!(!can_cast(&g, bear));
}

#[test]
fn quick_sliver_lets_any_player_cast_slivers_at_instant_speed() {
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Quick Sliver");
    let theirs = hand(&mut g, 2, "Muscle Sliver");
    let bear = hand(&mut g, 2, "Grizzly Bears");
    let mine = hand(&mut g, 0, "Muscle Sliver");
    to_combat(&mut g);
    assert!(can_cast(&g, mine));
    turn_of(&mut g, 5, 2);
    to_combat(&mut g);
    assert!(can_cast(&g, theirs), "the far seat too");
    assert!(!can_cast(&g, bear));
}

#[test]
fn hypersonic_dragon_and_wizards_of_thay_cast_sorceries_at_instant_speed() {
    for name in ["Hypersonic Dragon", "Wizards of Thay"] {
        let mut g = game_with(2, 2);
        put(&mut g, 0, name);
        let s = hand(&mut g, 0, "Pest Summoning");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        to_combat(&mut g);
        assert!(can_cast(&g, s), "{name}");
        assert!(!can_cast(&g, bear), "{name}");
    }
    let w = &set("CMD").unwrap().defs[cid("Wizards of Thay")];
    assert_eq!(w.mana_ext.myriad, 1);
    assert_eq!(w.mana_ext.instant_sorcery_discount, 1);
}

/// The flash grant reaches an Adventure's sorcery half (the Omen path) and a modal card's back face.
#[test]
fn sorcery_flash_reaches_an_adventure_half_and_artifact_flash_a_back_face() {
    let mut g = game_with(2, 2);
    let pair = hand(&mut g, 0, "Curious Pair // Treats to Share");
    to_combat(&mut g);
    assert!(!g.legal_actions().contains(&Action::CastOmen(pair)));
    put(&mut g, 0, "Hypersonic Dragon");
    assert!(
        g.legal_actions().contains(&Action::CastOmen(pair)),
        "Treats to Share, a sorcery"
    );
    assert!(!can_cast(&g, pair), "the creature half isn't a sorcery");

    let mut g = game_with(2, 2);
    let tergrid = hand(&mut g, 0, "Tergrid, God of Fright // Tergrid's Lantern");
    to_combat(&mut g);
    assert!(!g.legal_actions().contains(&Action::CastModal(tergrid, 1)));
    put(&mut g, 0, "Shimmer Myr");
    assert!(
        g.legal_actions().contains(&Action::CastModal(tergrid, 1)),
        "Tergrid's Lantern, an artifact"
    );
    assert!(!can_cast(&g, tergrid), "the front face isn't an artifact");
}

#[test]
fn rattlechains_hexproofs_a_spirit_and_flashes_spirits() {
    let mut g = game_with(2, 2);
    let spirit = put(&mut g, 0, "Rattlechains");
    let c = hand(&mut g, 0, "Rattlechains");
    to_combat(&mut g);
    assert!(can_cast(&g, c), "itself has flash; Spirits too");
    cast(&mut g, c, aim(obj(spirit)));
    assert!(kw(&g, spirit, Keywords::HEXPROOF));
}

#[test]
fn singer_of_swift_rivers_shields_another_creature_and_flashes_merfolk() {
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Singer of Swift Rivers");
    let looter = hand(&mut g, 0, "Merfolk Looter");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    to_combat(&mut g);
    assert!(can_cast(&g, looter));
    assert!(!can_cast(&g, bear));
    let mut g = game_with(2, 3);
    let target = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Singer of Swift Rivers");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&s));
        aim(obj(target))(g)
    });
    assert_eq!(g.objects[target.0 as usize].shield_counters, 1);
}

// ---- monstrosity ----

#[test]
fn giggling_skitterspike_hits_each_opponent_and_becomes_monstrous() {
    let mut g = game_with(4, 5);
    let s = put(&mut g, 0, "Giggling Skitterspike");
    activate(&mut g, s, 0, first);
    assert_eq!(pt(&g, s), (6, 6));
    activate(&mut g, s, 0, first);
    assert_eq!(pt(&g, s), (6, 6), "once");
    attack(&mut g, &[(s, 2)]);
    assert_eq!(life(&g), vec![40, 34, 34, 34]);
}

#[test]
fn fleecemane_lion_is_hexproof_and_indestructible_once_monstrous() {
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Fleecemane Lion");
    assert!(!kw(&g, l, Keywords::HEXPROOF));
    activate(&mut g, l, 0, first);
    assert_eq!(pt(&g, l), (4, 4));
    assert!(kw(&g, l, Keywords::HEXPROOF) && kw(&g, l, Keywords::INDESTRUCTIBLE));
}

#[test]
fn alpha_deathclaw_destroys_on_entering_and_becoming_monstrous() {
    let mut g = game_with(4, 3);
    let a = put(&mut g, 2, "Mind Stone");
    let b = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Alpha Deathclaw");
    cast(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    activate(&mut g, c, 0, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(pt(&g, c), (10, 10));
}

#[test]
fn stormbreath_dragon_hits_each_opponent_by_their_hand() {
    let mut g = game_with(4, 3);
    let d = put(&mut g, 0, "Stormbreath Dragon");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    for _ in 0..2 {
        hand(&mut g, 2, "Plains");
    }
    activate(&mut g, d, 0, first);
    assert_eq!(pt(&g, d), (7, 7));
    let want: Vec<i32> = (0..4)
        .map(|p| {
            if p == 0 {
                40
            } else {
                40 - (hands[p] + if p == 2 { 2 } else { 0 }) as i32
            }
        })
        .collect();
    assert_eq!(life(&g), want);
    assert!(g.keywords(d).has(Keywords::FLYING) && g.keywords(d).has(Keywords::HASTE));
}

#[test]
fn arbor_colossus_destroys_an_opponents_flier() {
    let mut g = game_with(4, 3);
    let c = put(&mut g, 0, "Arbor Colossus");
    let flier = put(&mut g, 2, "Vampire Nighthawk");
    let mine = put(&mut g, 0, "Vampire Nighthawk");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&mine));
        }
        pick(vec![obj(flier)])(g)
    });
    assert_eq!(zone(&g, flier), Zone::Graveyard);
    assert_eq!(pt(&g, c), (9, 9));
}

#[test]
fn maester_seymour_grows_another_creature_and_monstrosity_counts_counters() {
    let mut g = game_with(2, 3);
    let m = put(&mut g, 0, "Maester Seymour");
    let bear = put(&mut g, 0, "Grizzly Bears");
    to_combat(&mut g);
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(counters(&g, bear), 1, "Seymour's power");
    activate(&mut g, m, 0, first);
    assert_eq!(counters(&g, m), 1, "one counter among creatures you control");
}

// ---- greater power ----

#[test]
fn ant_man_dodges_bigger_blockers_and_makes_treasures() {
    let mut g = game_with(4, 0);
    let a = put(&mut g, 0, "Ant-Man, Elusive Avenger");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let elf = put(&mut g, 2, "Llanowar Elves");
    attack(&mut g, &[(a, 2)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(bear, a)), "{offered:?}");
    assert!(offered.contains(&(elf, a)));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn prehistoric_pet_dodges_bigger_blockers_and_bounces_on_your_turn() {
    let mut g = game_with(2, 2);
    let p = put(&mut g, 0, "Prehistoric Pet");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(can_activate(&g, p, 0));
    activate(&mut g, p, 0, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    let blocker = put(&mut g, 1, "Grizzly Bears");
    g.objects[p.0 as usize].tapped = false;
    attack(&mut g, &[(p, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(blocker, p)));
    assert!(g.def_of(p).activated[0].your_turn_only);
}

// ---- skulk ----

#[test]
fn vampire_cutthroat_has_skulk() {
    let mut g = game_with(2, 0);
    let v = put(&mut g, 0, "Vampire Cutthroat");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let elf = put(&mut g, 1, "Llanowar Elves");
    attack(&mut g, &[(v, 1)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(bear, v)), "{offered:?}");
    assert!(offered.contains(&(elf, v)));
}

#[test]
fn behind_the_scenes_gives_your_creatures_skulk_and_pumps() {
    let mut g = game_with(4, 3);
    let b = put(&mut g, 0, "Behind the Scenes");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let their_elf = put(&mut g, 2, "Llanowar Elves");
    activate(&mut g, b, 0, first);
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, their_elf), (1, 1));
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Behind the Scenes");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear2 = put(&mut g, 2, "Grizzly Bears");
    let elf2 = put(&mut g, 2, "Llanowar Elves");
    attack(&mut g, &[(elf, 2)]);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(bear2, elf)), "{offered:?}");
    assert!(offered.contains(&(elf2, elf)));
}

// ---- commanders ----

#[test]
fn falthis_gives_commanders_menace_and_deathtouch() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Falthis, Shadowcat Familiar");
    let c = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(c);
    assert!(kw(&g, c, Keywords::MENACE) && kw(&g, c, Keywords::DEATHTOUCH));
    assert!(!kw(&g, other, Keywords::MENACE));
}

// ---- All Sliver creatures ----

#[test]
fn sliver_lords_reach_every_sliver_and_changelings() {
    let mut g = game_with(4, 1);
    let m = put(&mut g, 0, "Muscle Sliver");
    let far = put(&mut g, 2, "Horned Sliver");
    let shape = put(&mut g, 2, "Changeling Outcast");
    let bear = put(&mut g, 2, "Grizzly Bears");
    assert_eq!(pt(&g, m), (2, 2), "itself too");
    assert_eq!(pt(&g, far), (3, 3));
    assert!(
        kw(&g, m, Keywords::TRAMPLE),
        "Horned Sliver's trample, anyone's Slivers"
    );
    assert_eq!(pt(&g, shape), (2, 2), "a changeling is a Sliver");
    assert_eq!(pt(&g, bear), (2, 2));
    for (name, k) in [
        ("Heart Sliver", Keywords::HASTE),
        ("Battering Sliver", Keywords::TRAMPLE),
        ("Shadow Sliver", Keywords::SHADOW),
        ("Spinneret Sliver", Keywords::REACH),
    ] {
        let mut g = game_with(4, 1);
        let s = put(&mut g, 0, name);
        let far = put(&mut g, 2, "Muscle Sliver");
        let shape = put(&mut g, 2, "Changeling Outcast");
        let bear = put(&mut g, 2, "Grizzly Bears");
        assert!(kw(&g, s, k) && kw(&g, far, k) && kw(&g, shape, k), "{name}");
        assert!(!kw(&g, bear, k), "{name}");
    }
}

// ---- attacks alone ----

#[test]
fn altar_of_the_goyf_pumps_a_lone_attacker() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Altar of the Goyf");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Lightning Bolt");
    graveyard(&mut g, 2, "Grizzly Bears");
    graveyard(&mut g, 3, "Mind Stone");
    attack(&mut g, &[(bear, 2)]);
    assert_eq!(pt(&g, bear), (5, 5), "instant, creature, artifact");
    assert_eq!(pt(&g, other), (2, 2));
}

// ---- support, parks, guard ----

#[test]
fn every_lane_w5_scope_card_is_supported() {
    for name in bolt_cards::scripts::W5_SCOPE_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Shipbreaker Kraken: [needs:other] tapped targets "don't untap for as long as you control this creature".
    // Stoneshock Giant: [needs:other] "creatures without flying your opponents control can't block this turn".
    // Everett K. Ross, Hapless Attaché: [needs:other] "attacks you" counts players only (OpponentAttacksWithAtLeastTwo includes planeswalkers).
    // Rienne, Angel of Rebirth: [needs:keyword-trigger] another multicolored creature you control dies, delayed return to hand.
    // Shanid, Sleepers' Scourge: [needs:keyword-trigger] play a legendary land or cast a legendary spell.
    // Tolsimir, Midnight's Light: [needs:token=Voja, legendary 2/2 green and white Wolf creature token]
    // Raphael, Fiendish Savior: [needs:token=1/1 red Devil with "When this token dies, it deals 1 damage to any target"]
    // Locke, Treasure Hunter: [needs:zone-cast] cast spells from among cards milled this way.
    // Gandalf, Friend of the Shire: [needs:keyword-trigger] Ring-bearer trigger.
    // Harmonious Archon: [needs:other] non-Archon creatures have base power and toughness 1/3.
    // Verdeloth the Ancient: [needs:cost] kicker {X}.
    // Darkheart Sliver, Spectral Sliver: [needs:other] an activated ability granted to every Sliver (any player's).
    // Sliver Legion: [needs:count] its Sliver count (w3ca_subtype) misses changelings.
}

/// Only this lane's cards use core lane scope's pieces (`Scope::W5cScope`, `W5cScopeExt`,
/// `Effect::LaneW5cScope`, `StaticCondition::W5cScopeMonstrous`).
#[test]
fn only_lane_w5_scope_cards_use_the_scope_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_SCOPE_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_scope != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics
                );
                s.contains("W5cScope")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane scope's pieces",
                d.name
            );
        }
    }
}
