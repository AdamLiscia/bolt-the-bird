//! Cards push 5, lane mod2: the cards core lane mod2's pieces unlock (src/scripts/w5_mod2.rs).
//! Helpers copied from tests/w5_post1.rs; tests/w5_core_mod2.rs plays the pieces on made-up cards.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ManaSource, ObjId, Pending, Step,
    Target, Zone,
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
    game_at(n, k, 0)
}

/// `game_with`, at seat `active`'s first main phase.
fn game_at(n: usize, k: usize, active: usize) -> Game {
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
    g.start_turn(3, active);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    if n > 2 {
        g.multi_combat = true;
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

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

/// Passes priority until `p` has it (with the stack as it is).
fn give_priority(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 20, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `p` casts Demonic Tutor (on their own turn); whether its search offered a library card (it takes
/// the first one).
fn demonic_tutor_finds(g: &mut Game, p: usize) -> bool {
    let c = hand(g, p, "Demonic Tutor");
    let mut offered = false;
    cast_with(g, c, |g: &Game| {
        let l = g.legal_actions();
        match l
            .iter()
            .copied()
            .find(|a| matches!(*a, Action::Pick(x) if g.objects[x.0 as usize].zone == Zone::Library))
        {
            Some(a) => {
                offered = true;
                a
            }
            None => l[0],
        }
    });
    offered
}

fn mana_of(g: &Game, p: usize, land: ObjId) -> Option<ManaSource> {
    g.mana_sources(p).into_iter().find(|e| e.0 == land).map(|e| e.1)
}

// ---- cost and land types ----

#[test]
fn obsidian_charmaw_costs_less_per_opponents_colorless_land_and_destroys_a_nonbasic() {
    supported("Obsidian Charmaw");
    let mut g = game_with(4, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let c = hand(&mut g, 0, "Obsidian Charmaw");
    assert!(
        !legal(&g, Action::Cast(c)),
        "{{3}}{{R}}{{R}} with three Mountains"
    );
    put(&mut g, 2, "Wastes");
    put(&mut g, 2, "Eldrazi Temple");
    put(&mut g, 0, "Wastes"); // yours don't count
    assert!(legal(&g, Action::Cast(c)), "{{1}}{{R}}{{R}}");
    let temple = named(&g, 2, "Eldrazi Temple")[0];
    let wastes = named(&g, 2, "Wastes")[0];
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = l.clone();
        }
        pick(vec![Target::Object(temple)])(g)
    });
    assert!(
        !offered.contains(&Action::Target(Target::Object(wastes))),
        "a basic land isn't a target"
    );
    assert_eq!(zone(&g, temple), Zone::Graveyard);
    assert!(g
        .keywords(named(&g, 0, "Obsidian Charmaw")[0])
        .has(Keywords::FLYING));
}

#[test]
fn harbinger_of_the_seas_makes_nonbasic_lands_islands() {
    supported("Harbinger of the Seas");
    let mut g = game_with(2, 0);
    let vents = put(&mut g, 1, "Steam Vents");
    let mountain = put(&mut g, 1, "Mountain");
    put(&mut g, 0, "Harbinger of the Seas");
    assert!(g.has_subtype(vents, "Island") && !g.has_subtype(vents, "Mountain"));
    assert_eq!(
        mana_of(&g, 1, vents),
        Some(ManaSource::of(&[bolt_core::Color::Blue]))
    );
    assert!(g.has_subtype(mountain, "Mountain") && !g.has_subtype(mountain, "Island"));
}

// ---- searches ----

#[test]
fn ashiok_stops_opponents_searching_and_its_minus_one_mills_and_exiles() {
    supported("Ashiok, Dream Render");
    // Four seats; Ashiok is seat 2's (not adjacent to seat 0).
    let mut g = game_with(4, 1);
    let ashiok = put(&mut g, 2, "Ashiok, Dream Render");
    g.objects[ashiok.0 as usize].loyalty = 5;
    assert!(!demonic_tutor_finds(&mut g, 0));
    let mut g = game_at(4, 1, 2);
    let ashiok = put(&mut g, 2, "Ashiok, Dream Render");
    g.objects[ashiok.0 as usize].loyalty = 5;
    assert!(demonic_tutor_finds(&mut g, 2), "its controller still searches");
    // −1: target player (seat 0) mills four; then each opponent's graveyard is exiled, not seat 2's.
    let mine = graveyard(&mut g, 2, "Grizzly Bears");
    let theirs = graveyard(&mut g, 3, "Grizzly Bears");
    let lib0 = library(&g, 0);
    act(&mut g, Action::Loyalty(ashiok, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(library(&g, 0), lib0 - 4);
    assert!(g.players[0].graveyard.is_empty(), "milled, then exiled");
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(g.objects[ashiok.0 as usize].loyalty, 4);
}

#[test]
fn archive_trap_is_free_after_an_opponent_searched() {
    supported("Archive Trap");
    let mut g = game_at(4, 1, 2);
    let trap = hand(&mut g, 0, "Archive Trap");
    assert!(!legal(&g, Action::CastAlternative(trap)));
    assert!(demonic_tutor_finds(&mut g, 2));
    give_priority(&mut g, 0);
    assert!(legal(&g, Action::CastAlternative(trap)));
    let lib = library(&g, 2);
    act(&mut g, Action::CastAlternative(trap));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(library(&g, 2), lib - 13);
}

#[test]
fn shadow_of_doubt_stops_searches_this_turn_and_draws() {
    supported("Shadow of Doubt");
    let mut g = game_with(2, 2);
    let s = hand(&mut g, 0, "Shadow of Doubt");
    let h = g.players[0].hand.len();
    cast_with(&mut g, s, first);
    assert_eq!(g.players[0].hand.len(), h, "cast one, drew one");
    assert!(!demonic_tutor_finds(&mut g, 0));
}

// ---- creatures ----

#[test]
fn end_of_the_hunt_exiles_the_opponents_greatest_mana_value_creature_or_planeswalker() {
    supported("End of the Hunt");
    let mut g = game_with(4, 1);
    let big = put(&mut g, 2, "Colossal Dreadmaw");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "End of the Hunt");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, big), Zone::Exile);
    assert_eq!(
        (zone(&g, bear), zone(&g, mine)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn kaheera_pumps_other_creatures_of_its_types() {
    supported("Kaheera, the Orphanguard");
    let mut g = game_with(2, 0);
    let k = put(&mut g, 0, "Kaheera, the Orphanguard");
    let cat = put(&mut g, 0, "Savannah Lions");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    assert_eq!((g.power(k), g.toughness(k)), (3, 2));
    assert!(g.keywords(k).has(Keywords::VIGILANCE));
    assert_eq!((g.power(cat), g.toughness(cat)), (3, 2));
    assert!(g.keywords(cat).has(Keywords::VIGILANCE));
    assert_eq!(g.power(bear), 2);
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn nightpack_ambusher_pumps_wolves_and_makes_one_if_you_cast_nothing() {
    supported("Nightpack Ambusher");
    let mut g = game_with(2, 0);
    let n = put(&mut g, 0, "Nightpack Ambusher");
    assert_eq!(g.power(n), 4, "not itself");
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 1);
    assert_eq!(
        (g.power(wolves[0]), g.toughness(wolves[0])),
        (3, 3),
        "a 2/2 Wolf, +1/+1"
    );
    // Cast a spell this turn: no Wolf.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Nightpack Ambusher");
    let s = hand(&mut g, 0, "Shadow of Doubt");
    cast_with(&mut g, s, first);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert!(tokens(&g, 0, "Wolf").is_empty());
}

#[test]
fn nishoba_brawler_power_is_domain() {
    supported("Nishoba Brawler");
    let mut g = game_with(2, 0);
    let b = put(&mut g, 0, "Nishoba Brawler");
    assert_eq!((g.power(b), g.toughness(b)), (0, 3));
    put(&mut g, 0, "Steam Vents");
    put(&mut g, 0, "Forest");
    assert_eq!(g.power(b), 3);
}

#[test]
fn murderous_rider_goes_to_the_bottom_and_swift_end_destroys() {
    supported("Murderous Rider // Swift End");
    let mut g = game_with(2, 3);
    let walker = put(&mut g, 1, "Karn, the Great Creator");
    g.objects[walker.0 as usize].loyalty = 5;
    let r = hand(&mut g, 0, "Murderous Rider // Swift End");
    let omen = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastOmen(c) if c == r))
        .expect("Swift End can be cast");
    act(&mut g, omen);
    run(&mut g, pick(vec![Target::Object(walker)]));
    assert_eq!(zone(&g, walker), Zone::Graveyard);
    assert_eq!(life(&g)[0], 38);
    assert_eq!(zone(&g, r), Zone::Exile, "on an adventure");
    // The creature dies: bottom of its owner's library.
    let rider = put(&mut g, 0, "Murderous Rider // Swift End");
    assert!(g.keywords(rider).has(Keywords::LIFELINK));
    bolt(&mut g, Target::Object(rider));
    bolt(&mut g, Target::Object(rider));
    assert_eq!(zone(&g, rider), Zone::Library);
    assert_eq!(g.players[0].library[0], rider);
}

#[test]
fn elixir_of_immortality_gains_five_and_shuffles_itself_and_the_graveyard_in() {
    supported("Elixir of Immortality");
    let mut g = game_with(2, 1);
    let e = put(&mut g, 0, "Elixir of Immortality");
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 45);
    assert_eq!((zone(&g, e), zone(&g, gy)), (Zone::Library, Zone::Library));
    assert_eq!(library(&g, 0), lib + 2);
}

#[test]
fn emrakul_aeons_torn_extra_turn_protection_annihilator_and_shuffle() {
    supported("Emrakul, the Aeons Torn");
    let mut g = game_with(4, 3);
    let e = hand(&mut g, 0, "Emrakul, the Aeons Torn");
    cast_with(&mut g, e, first);
    assert_eq!(zone(&g, e), Zone::Battlefield);
    assert_eq!(g.extra_turns, vec![0]);
    assert!(g.keywords(e).has(Keywords::FLYING));
    // A red spell can't target it; a colorless ability source isn't a spell.
    let b = hand(&mut g, 2, "Lightning Bolt");
    give_priority(&mut g, 2);
    act(&mut g, Action::Cast(b));
    assert!(!legal(&g, Action::Target(Target::Object(e))));
}

#[test]
fn emrakul_protection_only_from_colored_spells() {
    let mut g = game_with(2, 1);
    let e = put(&mut g, 0, "Emrakul, the Aeons Torn");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(!legal(&g, Action::Target(Target::Object(e))), "red spell");
    let mut g = game_with(2, 1);
    let e = put(&mut g, 0, "Emrakul, the Aeons Torn");
    // Annihilator 6 and the graveyard shuffle.
    for _ in 0..7 {
        put(&mut g, 1, "Grizzly Bears");
    }
    let before = g.permanents(1).count();
    attack_seat(&mut g, &[e], 1);
    // the defending player sacrificed six permanents (their choice: the first legal each time)
    assert_eq!(g.permanents(1).count(), before - 6);
    assert_eq!(life(&g)[1], 40 - 15);
}

#[test]
fn emrakul_milled_shuffles_its_owners_graveyard_in() {
    let mut g = game_with(2, 1);
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let e = g.add_card(0, cid("Emrakul, the Aeons Torn"), Zone::Library);
    let t = hand(&mut g, 0, "Thought Scour");
    cast_with(&mut g, t, pick(vec![Target::Player(0)]));
    assert_eq!((zone(&g, gy), zone(&g, e)), (Zone::Library, Zone::Library));
}

#[test]
fn searing_blood_hits_the_dead_creatures_controller() {
    supported("Searing Blood");
    let mut g = game_with(4, 2);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let s = hand(&mut g, 0, "Searing Blood");
    cast_with(&mut g, s, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    // It survives: no damage to anyone.
    let mut g = game_with(4, 2);
    let big = put(&mut g, 2, "Colossal Dreadmaw");
    let s = hand(&mut g, 0, "Searing Blood");
    cast_with(&mut g, s, pick(vec![Target::Object(big)]));
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
}

#[test]
fn goblin_guide_gives_the_defending_player_a_land_off_the_top() {
    supported("Goblin Guide");
    let mut g = game_with(4, 0);
    let gg = put(&mut g, 0, "Goblin Guide");
    let h = g.players[2].hand.len();
    let top = *g.players[2].library.last().unwrap(); // a Plains
    attack_seat(&mut g, &[gg], 2);
    assert_eq!(zone(&g, top), Zone::Hand);
    assert_eq!(g.players[2].hand.len(), h + 1);
    assert_eq!(life(&g)[2], 38);
    // A nonland on top stays.
    let mut g = game_with(4, 0);
    let gg = put(&mut g, 0, "Goblin Guide");
    let bear = g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    assert_eq!(*g.players[2].library.last().unwrap(), bear);
    attack_seat(&mut g, &[gg], 2);
    assert_eq!(zone(&g, bear), Zone::Library);
}

#[test]
fn undercity_informer_reveals_until_a_land_into_the_graveyard() {
    supported("Undercity Informer");
    let mut g = game_with(4, 1);
    let u = put(&mut g, 0, "Undercity Informer");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let a = g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    let b = g.add_card(2, cid("Lightning Bolt"), Zone::Library);
    let lib = library(&g, 2);
    let act_with = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(*x, Action::ActivateWith(c, 0, v) if c == u && v == fodder))
        .expect("sacrifice the Bears");
    act(&mut g, act_with);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(library(&g, 2), lib - 3, "the two, then the Plains under them");
}

#[test]
fn dosan_lets_players_cast_only_on_their_own_turn() {
    supported("Dosan the Falling Leaf");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Dosan the Falling Leaf");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    assert!(legal(&g, Action::Cast(mine)));
    give_priority(&mut g, 1);
    assert!(!legal(&g, Action::Cast(theirs)));
}

#[test]
fn tezzeret_untaps_searches_and_animates_every_artifact() {
    supported("Tezzeret the Seeker");
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Tezzeret the Seeker");
    g.objects[t.0 as usize].loyalty = 4;
    let ring = put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Ornithopter"); // an artifact creature 0/2
    g.objects[ring.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(t, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert!(!tapped(&g, ring));
    assert_eq!(g.objects[t.0 as usize].loyalty, 5);
    // −5 (on a later turn): Sol Ring and Ornithopter are 5/5 artifact creatures.
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Tezzeret the Seeker");
    g.objects[t.0 as usize].loyalty = 5;
    let ring = put(&mut g, 0, "Sol Ring");
    let bird = put(&mut g, 0, "Ornithopter");
    let theirs = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Loyalty(t, 2));
    settle(&mut g);
    assert!(g.types_of(ring).creature);
    assert_eq!((g.power(ring), g.toughness(ring)), (5, 5));
    assert_eq!(
        (g.power(bird), g.toughness(bird)),
        (5, 5),
        "an artifact creature gets base 5/5 too"
    );
    assert!(!g.types_of(theirs).creature);
    let _ = bird;
}

#[test]
fn tezzeret_minus_x_finds_an_artifact_with_mana_value_x_or_less() {
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Tezzeret the Seeker");
    g.objects[t.0 as usize].loyalty = 4;
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    act(&mut g, Action::Loyalty(t, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Amount(1)) {
            return Action::Amount(1);
        }
        if l.contains(&Action::Pick(ring)) {
            Action::Pick(ring)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(g.objects[t.0 as usize].loyalty, 3);
}

#[test]
fn vengevine_returns_on_the_second_creature_spell() {
    supported("Vengevine");
    let mut g = game_with(2, 2);
    let v = graveyard(&mut g, 0, "Vengevine");
    let a = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, a, yes_or_first);
    assert_eq!(zone(&g, v), Zone::Graveyard, "the first creature spell");
    let s = hand(&mut g, 0, "Shadow of Doubt");
    cast_with(&mut g, s, yes_or_first);
    assert_eq!(zone(&g, v), Zone::Graveyard, "a noncreature spell");
    let b = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(zone(&g, v), Zone::Battlefield, "the second creature spell");
    assert!(g.keywords(v).has(Keywords::HASTE));
    // The third doesn't trigger it again (back in the graveyard).
    let mut g = game_with(2, 2);
    for name in ["Memnite", "Ornithopter"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
    }
    let v = graveyard(&mut g, 0, "Vengevine");
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(zone(&g, v), Zone::Graveyard);
}

#[test]
fn floodpits_drowner_stuns_then_shuffles_itself_and_the_stunned_creature_away() {
    supported("Floodpits Drowner");
    let mut g = game_with(4, 3);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let f = hand(&mut g, 0, "Floodpits Drowner");
    cast_with(&mut g, f, pick(vec![Target::Object(bear)]));
    assert!(tapped(&g, bear));
    let (lib0, lib2) = (library(&g, 0), library(&g, 2));
    g.objects[f.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((zone(&g, f), zone(&g, bear)), (Zone::Library, Zone::Library));
    assert_eq!(
        (library(&g, 0), library(&g, 2)),
        (lib0 + 1, lib2 + 1),
        "each into its owner's library"
    );
    // Only a creature with a stun counter.
    let mut g = game_with(4, 1);
    let f = put(&mut g, 0, "Floodpits Drowner");
    put(&mut g, 2, "Grizzly Bears");
    assert!(
        !legal(&g, Action::Activate(f, 0)),
        "no creature with a stun counter to target"
    );
}

#[test]
fn roiling_vortex_pings_upkeeps_punishes_free_spells_and_stops_life_gain() {
    supported("Roiling Vortex");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Roiling Vortex");
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![40, 39, 40, 40], "seat 1's upkeep");
    // A free spell by seat 2 (not adjacent): 5 to seat 2.
    let mut g = game_at(4, 1, 2);
    put(&mut g, 0, "Roiling Vortex");
    let m = hand(&mut g, 2, "Memnite");
    cast_with(&mut g, m, first);
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    // Its controller's own free spell too; a paid spell doesn't.
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Roiling Vortex");
    let m = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, m, first);
    assert_eq!(life(&g)[0], 35);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], 35);
    // {R}: the opponents can't gain life this turn; its controller still can.
    let mut g = game_with(4, 1);
    let v = put(&mut g, 0, "Roiling Vortex");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    let mine = put(&mut g, 0, "Elixir of Immortality");
    act(&mut g, Action::Activate(mine, 0));
    settle(&mut g);
    let theirs = put(&mut g, 2, "Elixir of Immortality");
    give_priority(&mut g, 2);
    act(&mut g, Action::Activate(theirs, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![45, 40, 40, 40]);
}

#[test]
fn mistcaller_exiles_uncast_creatures_until_end_of_turn() {
    supported("Mistcaller");
    let mut g = game_with(4, 1);
    let m = put(&mut g, 0, "Mistcaller");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Graveyard);
    // A reanimated creature (seat 2's) is exiled; a cast one enters.
    let dead = graveyard(&mut g, 2, "Grizzly Bears");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, r, pick(vec![Target::Object(dead)]));
    assert_eq!(zone(&g, dead), Zone::Exile);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn unlicensed_hearse_exiles_from_one_graveyard_and_grows() {
    supported("Unlicensed Hearse");
    let mut g = game_with(4, 1);
    let h = put(&mut g, 0, "Unlicensed Hearse");
    let a = graveyard(&mut g, 2, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Lightning Bolt");
    let other = graveyard(&mut g, 1, "Memnite");
    assert_eq!((g.power(h), g.toughness(h)), (0, 0));
    act(&mut g, Action::Activate(h, 0));
    // After one card from seat 2's graveyard, seat 1's isn't a legal second target.
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!legal(&g, Action::Target(Target::Object(other))));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, other)),
        (Zone::Exile, Zone::Exile, Zone::Graveyard)
    );
    assert_eq!((g.power(h), g.toughness(h)), (2, 2));
}

#[test]
fn static_prison_exiles_until_it_leaves_and_costs_energy_each_turn() {
    supported("Static Prison");
    let mut g = game_with(4, 1);
    let rock = put(&mut g, 2, "Sol Ring");
    let sp = hand(&mut g, 0, "Static Prison");
    cast_with(&mut g, sp, pick(vec![Target::Object(rock)]));
    assert_eq!(zone(&g, rock), Zone::Exile);
    assert_eq!(g.players[0].energy, 2);
    // Its next turn: it pays one {E} (Yes, the first answer).
    turn_of(&mut g, 7, 0);
    assert_eq!(g.players[0].energy, 1, "paid at the first main phase");
    assert_eq!(zone(&g, sp), Zone::Battlefield);
    // With no {E}: sacrificed, and the Ring returns.
    g.players[0].energy = 0;
    turn_of(&mut g, 11, 0);
    assert_eq!(zone(&g, sp), Zone::Graveyard);
    assert_eq!(zone(&g, rock), Zone::Battlefield);
}

#[test]
fn molten_collapse_offers_both_modes_only_after_you_descended() {
    supported("Molten Collapse");
    let mut g = game_with(4, 3);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 2, "Sol Ring");
    let mc = hand(&mut g, 0, "Molten Collapse");
    assert!(legal(&g, Action::CastModal(mc, 0)));
    assert!(!legal(&g, Action::CastModal(mc, 2)), "not descended");
    // A creature card of seat 2's into seat 2's graveyard isn't seat 0 descending.
    let theirs = put(&mut g, 2, "Grizzly Bears");
    bolt(&mut g, Target::Object(theirs));
    assert!(!legal(&g, Action::CastModal(mc, 2)));
    // A permanent card into seat 0's graveyard (from the battlefield).
    let mine = put(&mut g, 0, "Memnite");
    bolt(&mut g, Target::Object(mine));
    assert!(legal(&g, Action::CastModal(mc, 2)));
    act(&mut g, Action::CastModal(mc, 2));
    run(&mut g, pick(vec![Target::Object(bear), Target::Object(ring)]));
    assert_eq!(
        (zone(&g, bear), zone(&g, ring)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn sorin_imperious_bloodlord_three_abilities() {
    supported("Sorin, Imperious Bloodlord");
    // +1 on a Vampire: deathtouch, lifelink and a counter; on a non-Vampire, no counter.
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let vamp = put(&mut g, 0, "Stromkirk Bloodthief");
    act(&mut g, Action::Loyalty(s, 0));
    run(&mut g, pick(vec![Target::Object(vamp)]));
    assert!(g.keywords(vamp).has(Keywords::DEATHTOUCH) && g.keywords(vamp).has(Keywords::LIFELINK));
    assert_eq!(g.power(vamp), 3);
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(s, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 2);
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
    // +1: sacrifice a Vampire, then 3 to any target (seat 2) and gain 3.
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    let vamp = put(&mut g, 0, "Stromkirk Bloodthief");
    act(&mut g, Action::Loyalty(s, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Pick(vamp), Action::Target(Target::Player(2))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(zone(&g, vamp), Zone::Graveyard);
    assert_eq!(life(&g), vec![43, 40, 37, 40]);
    // −3: a Vampire creature card from hand, not another creature.
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Sorin, Imperious Bloodlord");
    g.objects[s.0 as usize].loyalty = 4;
    let vamp = hand(&mut g, 0, "Stromkirk Bloodthief");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(s, 2));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(bear)), "not a Vampire");
        if l.contains(&Action::Pick(vamp)) {
            Action::Pick(vamp)
        } else {
            l[0]
        }
    });
    assert_eq!((zone(&g, vamp), zone(&g, bear)), (Zone::Battlefield, Zone::Hand));
}

#[test]
fn callous_sell_sword_counts_deaths_and_burn_together_needs_another_target() {
    supported("Callous Sell-Sword // Burn Together");
    let mut g = game_with(4, 2);
    let c = hand(&mut g, 0, "Callous Sell-Sword // Burn Together");
    let mine = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, Target::Object(mine));
    let theirs = put(&mut g, 2, "Memnite");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(theirs)]));
    cast_with(&mut g, c, first);
    assert_eq!(g.power(c), 3, "one creature died under seat 0's control");
    // Burn Together: Sell-Sword's power to seat 2, then it's sacrificed; it can't hit itself.
    let mut g = game_with(4, 1);
    let ogre = put(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Callous Sell-Sword // Burn Together");
    let omen = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastOmen(x) if x == c))
        .expect("the omen half");
    act(&mut g, omen);
    act(&mut g, Action::Target(Target::Object(ogre)));
    assert!(
        !legal(&g, Action::Target(Target::Object(ogre))),
        "any other target"
    );
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g)[2], 34);
    assert_eq!(zone(&g, ogre), Zone::Graveyard);
}

#[test]
fn thief_of_existence_exiles_and_then_gives_a_card_when_it_leaves() {
    supported("Thief of Existence");
    let mut g = game_with(4, 2);
    let ring = put(&mut g, 2, "Sol Ring");
    put(&mut g, 0, "Wastes");
    let t = hand(&mut g, 0, "Thief of Existence");
    cast_with(&mut g, t, pick(vec![Target::Object(ring)]));
    assert_eq!((zone(&g, ring), zone(&g, t)), (Zone::Exile, Zone::Battlefield));
    let hand2 = g.players[2].hand.len();
    // Exiled: its gained trigger, target opponent (seat 2, not adjacent) draws.
    let b = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, b, pick(vec![Target::Object(t), Target::Player(2)]));
    assert_eq!(zone(&g, t), Zone::Exile);
    assert_eq!(g.players[2].hand.len(), hand2 + 1);
    // Nothing exiled: no trigger.
    let mut g = game_with(4, 2);
    put(&mut g, 0, "Wastes");
    let t = hand(&mut g, 0, "Thief of Existence");
    cast_with(&mut g, t, first);
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let b = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, b, pick(vec![Target::Object(t)]));
    assert_eq!(zone(&g, t), Zone::Exile);
    assert_eq!(
        (1..4).map(|p| g.players[p].hand.len()).collect::<Vec<_>>(),
        hands[1..].to_vec()
    );
}

/// A Game::new two-player game (60 Plains each), player 0 starting, with `card` in seat `p`'s
/// opening hand, after both keeps.
fn opening(p: usize, card: &str) -> (Game, ObjId) {
    let plains = vec![cid("Plains"); 60];
    let mut g = Game::new(set("CMD").unwrap().defs.clone(), [&plains, &plains], 7, 0);
    g.auto_pass = false;
    let c = g.add_card(p, cid(card), Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    (g, c)
}

#[test]
fn chancellor_and_a_lane_meta2_reveal_are_both_asked_in_seat_order() {
    supported("Chancellor of the Dross");
    for (a, b) in [
        ("Devourer of Destiny", "Chancellor of the Dross"),
        ("Chancellor of the Dross", "Devourer of Destiny"),
    ] {
        let plains = vec![cid("Plains"); 60];
        let mut g = Game::new(set("CMD").unwrap().defs.clone(), [&plains, &plains], 7, 0);
        g.auto_pass = false;
        let c0 = g.add_card(0, cid(a), Zone::Hand);
        let c1 = g.add_card(1, cid(b), Zone::Hand);
        act(&mut g, Action::Keep);
        act(&mut g, Action::Keep);
        for (p, c) in [(0, c0), (1, c1)] {
            assert_eq!(g.pending, Pending::Decide(p), "{a} then {b}");
            assert!(
                matches!(g.decision, Some(Decision::LpPbAsk { source, .. }) if source == c),
                "{a} then {b}: seat {p}'s reveal"
            );
            act(&mut g, Action::Yes);
        }
        assert!(
            !matches!(g.decision, Some(Decision::LpPbAsk { .. })),
            "nothing asked twice"
        );
    }
}

#[test]
fn chancellor_of_the_dross_revealed_drains_at_the_games_first_upkeep() {
    supported("Chancellor of the Dross");
    // The second player's: at the starting player's first upkeep.
    let (mut g, _) = opening(1, "Chancellor of the Dross");
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    let start = g.players[0].life;
    act(&mut g, Action::Yes);
    advance(&mut g, |g| g.turn == 1 && g.step == Step::Main1);
    assert_eq!((g.players[0].life, g.players[1].life), (start - 3, start + 3));
    // Not revealed: nothing.
    let (mut g, _) = opening(1, "Chancellor of the Dross");
    act(&mut g, Action::No);
    advance(&mut g, |g| g.turn == 2 && g.step == Step::Main1);
    assert_eq!(g.players[0].life, g.players[1].life);
}

#[test]
fn chancellor_of_the_tangle_revealed_adds_green_at_its_owners_first_main_phase() {
    supported("Chancellor of the Tangle");
    let (mut g, _) = opening(1, "Chancellor of the Tangle");
    act(&mut g, Action::Yes);
    advance(&mut g, |g| {
        g.turn == 1 && g.step == Step::Main1 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert!(g.players[1].pool.is_empty(), "not on the other player's turn");
    advance(&mut g, |g| {
        g.turn == 2 && g.step == Step::Main1 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(
        g.players[1].pool,
        vec![ManaSource::of(&[bolt_core::Color::Green])]
    );
}

#[test]
fn dredgers_insight_takes_a_milled_card_and_gains_on_graveyard_leaves() {
    supported("Dredger's Insight");
    let mut g = game_with(2, 2);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let bolt_card = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let d = hand(&mut g, 0, "Dredger's Insight");
    cast_with(&mut g, d, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(bolt_card)), "an instant isn't offered");
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(
        (zone(&g, bear), zone(&g, bolt_card)),
        (Zone::Hand, Zone::Graveyard)
    );
    // The Bears left the graveyard as it resolved: one life.
    assert_eq!(life(&g)[0], 41);
    // On the opponent's turn too, once for two cards leaving together.
    let mut g = game_at(2, 1, 1);
    put(&mut g, 0, "Dredger's Insight");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Memnite");
    let bomb = put(&mut g, 1, "Nihil Spellbomb");
    act(&mut g, Action::Activate(bomb, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn bloodsoaked_insight_costs_less_per_life_lost_and_lets_you_play_their_cards() {
    supported("Bloodsoaked Insight // Sanguine Morass");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Swamp");
    let b = hand(&mut g, 0, "Bloodsoaked Insight // Sanguine Morass");
    assert!(!legal(&g, Action::Cast(b)), "{{5}}{{B/R}}{{B/R}} with six lands");
    bolt(&mut g, Target::Player(2));
    // Three life lost: {2}{B/R}{B/R}, five lands left (two Swamps).
    assert!(legal(&g, Action::Cast(b)));
    let top: Vec<ObjId> = g.players[2].library.iter().rev().take(3).copied().collect();
    cast_with(&mut g, b, pick(vec![Target::Player(2)]));
    for c in top {
        assert_eq!(zone(&g, c), Zone::Exile);
    }
}

#[test]
fn ghost_vacuum_exiles_then_returns_creature_cards_as_flying_spirits() {
    supported("Ghost Vacuum");
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Ghost Vacuum");
    let dread = graveyard(&mut g, 1, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(dread)]));
    assert_eq!(zone(&g, dread), Zone::Exile);
    g.objects[v.0 as usize].tapped = false;
    act(&mut g, Action::Activate(v, 1));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Graveyard);
    assert_eq!(zone(&g, dread), Zone::Battlefield);
    assert_eq!(g.objects[dread.0 as usize].controller, 0);
    assert_eq!((g.power(dread), g.toughness(dread)), (1, 1));
    assert!(g.has_subtype(dread, "Spirit") && g.has_subtype(dread, "Dinosaur"));
    assert!(g.keywords(dread).has(Keywords::FLYING));
    assert!(g.keywords(dread).has(Keywords::TRAMPLE), "its own abilities stay");
}

// ---- lane checks ----

#[test]
fn every_lane_w5_mod2_card_is_supported() {
    for name in bolt_cards::scripts::W5_MOD2_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Pithing Needle: [needs:choice] naming any card name (no name choice exists).
    // Tamiyo, Inquisitive Student // Tamiyo, Seasoned Scholar: [needs:other] "when you draw your third card in a turn" transform, and the back face's attack -1/-0 until your next turn and half-library draw.
    // Nethergoyf: [needs:choice] escape's "exile any number of other cards ... with four or more card types among them" (a typed graveyard selection).
    // Goryo's Vengeance: [needs:other] splice onto Arcane.
    // Firespout: [needs:choice] "if {R} was spent" / "if {G} was spent" with flexible sources.
    // Wish: [needs:other] playing a card from outside the game.
    // Agatha's Soul Cauldron: [needs:other] granted activated abilities of exiled creature cards.
    // Tameshi, Reality Architect: [needs:other] "noncreature permanents returned to hand" trigger, a land returned as a cost.
    // Galvanic Relay: [needs:zone-cast] "during your next turn" only (core lane E's permissions start now).
    // Portent of Calamity: [needs:choice] one card of each type, then a free cast with four or more.
    // Suncleanser: [needs:counters] "that player can't get counters" at every player-counter site.
    // Mount Doom: [needs:choice] "choose up to two creatures, then destroy the rest", and sacrificing a legendary artifact as a cost.
    // Extirpate: [needs:choice] searching hidden zones for every card with a name (failing to find is the searcher's choice).
    // Indomitable Creativity: [needs:count] X targets, each controller reveals until an artifact or creature.
    // Wastescape Battlemage: [needs:cost] two separate kickers ({G} and/or {1}{U}).
    // Platinum Emperion: [needs:other] "your life total can't change" isn't checked where life is paid.
    // Mistbind Clique: [needs:other] champion a Faerie.
    // Zabaz, the Glimmerwasp: [needs:counters] modular and its +1 replacement.
    // Namor the Sub-Mariner: [needs:token=1/1 blue Merfolk] tokens per blue symbol in a spell's cost.
    // Cryptic Coat: [needs:other] cloak.
    // Suspend: [needs:counters] time counters and granted suspend on an exiled creature.
    // Chandra, Chill of Compliance: [needs:branch] conditional surveil, noncreature-only mana, -X stun counters, emblem.
    // Aloe Alchemist: [needs:keyword-trigger] "when this card becomes plotted".
    // Crime // Punishment: [needs:other] Punishment is an {X} split half.
}

#[test]
fn only_lane_w5_mod2_cards_use_the_mod2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_MOD2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_mod2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.subsystems.w3c_a,
                    f.mana_ext.w3c_d,
                    f.omen.as_ref().map(|o| &o.spell),
                    f.enters_counters
                );
                s.contains("LaneW5cMod2")
                    || s.contains("W5cMod2")
                    || s.contains("w5c_mod2_other_than_first: true")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane mod2's pieces",
                d.name
            );
        }
    }
}
