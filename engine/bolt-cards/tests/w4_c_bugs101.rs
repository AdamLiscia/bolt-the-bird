//! Cards push 4, core lane bugs101: a token whose size its creating effect gives it has that size as it
//! enters (engine/bolt-core/src/game/w4c_bugs101.rs). Helpers copied from tests/w4_c_bugs71.rs.
//!
//! CR 111.3: "The spell or ability that creates a token may define the values of any number of
//! characteristics for the token." CR 603.6a: enters triggers are checked against the permanents on the
//! battlefield, the newcomers included.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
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

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// A card from the library or among the choices, else yes, else the first legal action.
fn pick_or_yes(g: &Game) -> Action {
    let l = g.legal_actions();
    let picked = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    picked.unwrap_or_else(|| yes_or_first(g))
}

/// The cards `Pick` offers now.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions();
    l.iter()
        .filter_map(|a| if let Action::Pick(c) = a { Some(*c) } else { None })
        .collect()
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        act(g, Action::PassPriority);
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

/// A game where seat `p` has everything that looks at the power a creature enters with: Garruk's
/// Uprising (4 or greater), Elemental Bond (3 or greater) and Welcoming Vampire (2 or less, once a turn).
fn watching(n: usize, p: usize) -> Game {
    let mut g = multi(n);
    for name in ["Garruk's Uprising", "Elemental Bond", "Welcoming Vampire"] {
        put(&mut g, p, name);
    }
    g
}

/// How many cards the three draw for one creature that enters with power `x`.
fn draws(x: i32) -> usize {
    match x {
        ..=2 => 1,
        3 => 1,
        _ => 2,
    }
}

/// The cards seat `p` draws while `f` runs.
fn drawn(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> usize {
    let before = g.players[p].library.len();
    f(g);
    before - g.players[p].library.len()
}

/// Seat `p` has `k` tokens `name`, each `x`/`x`.
fn sized(g: &Game, p: usize, name: &str, k: usize, x: i32) {
    let made = tokens(g, p, name);
    assert_eq!(made.len(), k, "{name}");
    for t in made {
        assert_eq!((g.power(t), g.toughness(t)), (x, x), "{name}");
    }
}

fn at_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

#[test]
fn the_cards_are_supported() {
    for name in [
        "Shark Typhoon",
        "Metallurgic Summonings",
        "Hydra Broodmaster",
        "Phyrexian Rebirth",
        "Wurmquake",
        "Spoils of Blood",
        "Skyclave Apparition",
        "Nissa, Ascended Animist",
        "The Skullspore Nexus",
        "Fanatic of Rhonas",
        "The Scarab God",
        "Garruk's Uprising",
        "Elemental Bond",
        "Welcoming Vampire",
    ] {
        supported(name);
    }
}

// ---- Each effect ----

/// `Effect::CreateTokenXxAmount`.
#[test]
fn shark_typhoons_shark_enters_with_the_spells_mana_value() {
    for n in [2, 4] {
        for (spell, x) in [("Lightning Bolt", 1), ("Worn Powerstone", 3), ("Thran Dynamo", 4)] {
            let mut g = watching(n, 0);
            put(&mut g, 0, "Shark Typhoon");
            let got = drawn(&mut g, 0, |g| {
                cast(g, spell, at_player(far(n)));
            });
            sized(&g, 0, "Shark", 1, x);
            assert_eq!(got, draws(x), "{spell}");
        }
    }
}

/// `LpPaEffect::CreateTokenXxX`.
#[test]
fn shark_typhoons_cycled_shark_enters_with_x() {
    for n in [2, 4] {
        for x in [1, 3, 5] {
            let mut g = watching(n, 0);
            let id = hand(&mut g, 0, "Shark Typhoon");
            let got = drawn(&mut g, 0, |g| {
                act(
                    g,
                    Action::ActivateX {
                        id,
                        n: 0,
                        victim: None,
                        x,
                    },
                );
                settle(g);
            });
            sized(&g, 0, "Shark", 1, i32::from(x));
            assert_eq!(got, 1 + draws(i32::from(x)), "and one for cycling");
        }
    }
}

/// `Effect::CreateTokenXxTriggeringSpellManaValue`.
#[test]
fn metallurgic_summonings_construct_enters_with_the_mana_value() {
    for n in [2, 4] {
        for (spell, x) in [("Lightning Bolt", 1), ("Time Warp", 5)] {
            let mut g = watching(n, 0);
            put(&mut g, 0, "Metallurgic Summonings");
            let got = drawn(&mut g, 0, |g| {
                cast(g, spell, at_player(far(n)));
            });
            sized(&g, 0, "Construct", 1, x);
            assert_eq!(got, draws(x), "{spell}");
        }
    }
}

/// `LpHEffect::CreateXxTokensAmount`.
#[test]
fn hydra_broodmasters_hydras_enter_with_x() {
    for n in [2, 4] {
        // Welcoming Vampire triggers once for the two 2/2s.
        for (x, want) in [(2, 1), (3, 3), (4, 8)] {
            let mut g = watching(n, 0);
            let id = put(&mut g, 0, "Hydra Broodmaster");
            let got = drawn(&mut g, 0, |g| {
                act(
                    g,
                    Action::ActivateX {
                        id,
                        n: 0,
                        victim: None,
                        x,
                    },
                );
                settle(g);
            });
            sized(&g, 0, "Hydra", usize::from(x), i32::from(x));
            assert_eq!(got, want, "X = {x}");
        }
    }
}

/// `LpPaEffect::DestroyAllCreaturesThenTokenXxX`; Welcoming Vampire is one of those destroyed.
#[test]
fn phyrexian_rebirths_horror_enters_with_the_number_destroyed() {
    for n in [2, 4] {
        for (bears, want) in [(1, 0), (2, 1), (3, 2)] {
            let mut g = watching(n, 0);
            for _ in 0..bears {
                put(&mut g, far(n), "Grizzly Bears");
            }
            let got = drawn(&mut g, 0, |g| {
                cast(g, "Phyrexian Rebirth", first);
            });
            sized(&g, 0, "Phyrexian Horror", 1, bears + 1);
            assert_eq!(got, want);
        }
    }
}

/// `LpPaEffect::TokensManaSpentXxXPerPoisonedOpponent`.
#[test]
fn wurmquakes_wurms_enter_with_the_mana_spent() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        g.players[far(n)].poison = 3;
        let got = drawn(&mut g, 0, |g| {
            cast(g, "Wurmquake", first);
        });
        let wurms: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(wurms.len(), 2);
        assert!(wurms.iter().all(|&w| (g.power(w), g.toughness(w)) == (6, 6)));
        assert_eq!(got, 4, "two for each");
    }
}

/// `W3cADo::TokenXx`.
#[test]
fn spoils_of_bloods_horror_enters_with_the_number_that_died() {
    for n in [2, 4] {
        for x in [2, 3, 4] {
            let mut g = watching(n, 0);
            for _ in 0..x {
                let bears = put(&mut g, far(n), "Grizzly Bears");
                zap(&mut g, "Lightning Bolt", bears, first);
            }
            let got = drawn(&mut g, 0, |g| {
                cast(g, "Spoils of Blood", first);
            });
            sized(&g, 0, "Horror", 1, x);
            assert_eq!(got, draws(x));
        }
    }
}

/// `Effect::LinkedOwnerCreatesXx`: another player's token.
#[test]
fn skyclave_apparitions_illusion_enters_with_the_cards_mana_value() {
    for n in [2, 4] {
        let q = far(n);
        for (name, x) in [("Grizzly Bears", 2), ("Solemn Simulacrum", 4)] {
            let mut g = watching(n, q);
            let card = put(&mut g, q, name);
            let a = cast(&mut g, "Skyclave Apparition", pick(vec![obj(card)]));
            assert_eq!(zone(&g, card), Zone::Exile);
            let got = drawn(&mut g, q, |g| zap(g, "Murder", a, first));
            sized(&g, q, "Illusion", 1, x);
            assert_eq!(got, draws(x), "{name}");
        }
    }
}

/// `Effect::CreateTokenXxSourceLoyalty`.
#[test]
fn nissas_horror_enters_with_her_loyalty() {
    for n in [2, 4] {
        for loyalty in [1, 7] {
            let mut g = watching(n, 0);
            let nissa = put(&mut g, 0, "Nissa, Ascended Animist");
            g.objects[nissa.0 as usize].loyalty = loyalty;
            let got = drawn(&mut g, 0, |g| {
                act(g, Action::Loyalty(nissa, 0));
                settle(g);
            });
            sized(&g, 0, "Phyrexian Horror", 1, loyalty + 1);
            assert_eq!(got, draws(loyalty + 1));
        }
    }
}

#[test]
fn the_skullspore_nexus_dinosaur_enters_with_the_total_power() {
    for n in [2, 4] {
        for (name, x) in [("Grizzly Bears", 2), ("Fire Elemental", 5)] {
            let mut g = watching(n, 0);
            put(&mut g, 0, "The Skullspore Nexus");
            let c = put(&mut g, 0, name);
            let got = drawn(&mut g, 0, |g| zap(g, "Murder", c, first));
            sized(&g, 0, "Fungus Dinosaur", 1, x);
            assert_eq!(got, draws(x), "{name}");
        }
    }
}

// ---- Copies that are 4/4 ----

/// `Effect::EternalizeSelf`: Fanatic of Rhonas is a 1/4.
#[test]
fn an_eternalized_creature_enters_as_a_four_four() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        let card = graveyard(&mut g, 0, "Fanatic of Rhonas");
        let got = drawn(&mut g, 0, |g| activate(g, card, 0, first));
        sized(&g, 0, "Fanatic of Rhonas", 1, 4);
        let t = tokens(&g, 0, "Fanatic of Rhonas")[0];
        assert_eq!(got, 2);
        assert_eq!(g.colors_of(t), [false, false, true, false, false], "black");
        assert!(g.has_subtype(t, "Zombie") && g.has_subtype(t, "Druid"));
    }
}

#[test]
fn the_scarab_gods_copy_enters_as_a_four_four_zombie() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        let god = put(&mut g, 0, "The Scarab God");
        let card = graveyard(&mut g, far(n), "Grizzly Bears");
        let got = drawn(&mut g, 0, |g| activate(g, god, 0, pick(vec![obj(card)])));
        sized(&g, 0, "Grizzly Bears", 1, 4);
        let t = tokens(&g, 0, "Grizzly Bears")[0];
        assert_eq!(got, 2);
        assert_eq!(g.colors_of(t), [false, false, true, false, false], "black");
        assert!(g.has_subtype(t, "Zombie") && !g.has_subtype(t, "Bear"));
    }
}

/// Not a token, but its size was written after it had entered as well.
#[test]
fn a_crafted_bonemass_enters_with_the_exiled_cards_power() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        let altar = put(&mut g, 0, "Altar of the Wretched // Wretched Bonemass");
        let card = graveyard(&mut g, 0, "Fire Elemental");
        let got = drawn(&mut g, 0, |g| {
            act(g, Action::ActivateWith(altar, 0, card));
            while can(g, Action::Yes) {
                act(g, Action::Yes);
            }
            settle(g);
        });
        assert_eq!((g.power(altar), g.toughness(altar)), (5, 5));
        assert_eq!(got, 2);
    }
}

// ---- With what replaces or adds tokens ----

#[test]
fn doubled_tokens_all_enter_with_the_size() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        put(&mut g, 0, "Doubling Season");
        put(&mut g, 0, "Shark Typhoon");
        let got = drawn(&mut g, 0, |g| {
            cast(g, "Thran Dynamo", first);
        });
        sized(&g, 0, "Shark", 2, 4);
        assert_eq!(got, 4);
    }
}

/// Another token instead has its own size: X was the Construct's.
#[test]
fn draconic_visitors_dragon_is_a_five_five() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        put(&mut g, 0, "Metallurgic Summonings");
        put(&mut g, 0, "Draconic Visitor");
        let got = drawn(&mut g, 0, |g| {
            cast(g, "Lightning Bolt", at_player(far(n)));
        });
        sized(&g, 0, "Dragon", 1, 5);
        assert!(tokens(&g, 0, "Construct").is_empty());
        assert_eq!(got, 2);
    }
}

#[test]
fn tokens_added_to_a_sized_one_keep_their_own_size() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        put(&mut g, 0, "Chatterfang, Squirrel General");
        put(&mut g, 0, "Shark Typhoon");
        let got = drawn(&mut g, 0, |g| {
            cast(g, "Thran Dynamo", first);
        });
        sized(&g, 0, "Shark", 1, 4);
        sized(&g, 0, "Squirrel", 1, 1);
        assert_eq!(got, 3, "two for the Shark, one for the Squirrel");
    }
}

/// The size is only for the tokens of that effect.
#[test]
fn a_later_token_has_its_own_size() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        let typhoon = put(&mut g, 0, "Shark Typhoon");
        cast(&mut g, "Thran Dynamo", first);
        g.objects[typhoon.0 as usize].tapped = false;
        untap_basics(&mut g);
        let c = hand(&mut g, 0, "Secure the Wastes");
        act(&mut g, Action::CastX(c, 2));
        settle(&mut g);
        sized(&g, 0, "Warrior", 2, 1);
        let mut sharks: Vec<i32> = tokens(&g, 0, "Shark").iter().map(|&t| g.power(t)).collect();
        sharks.sort_unstable();
        assert_eq!(sharks, [3, 4]);
    }
}

/// Jinnie Fay's Cat instead is a green 2/2 Cat, whatever the other token would have been.
#[test]
fn jinnie_fays_cat_has_its_own_values() {
    for n in [2, 4] {
        for cat in [true, false] {
            let mode = Action::Mode(u8::from(cat));
            let answer = move |g: &Game| if can(g, mode) { mode } else { first(g) };
            // An X/X token.
            let mut g = watching(n, 0);
            put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
            put(&mut g, 0, "Shark Typhoon");
            let got = drawn(&mut g, 0, |g| {
                cast(g, "Thran Dynamo", answer);
            });
            let (name, x) = if cat { ("Cat", 2) } else { ("Shark", 4) };
            sized(&g, 0, name, 1, x);
            assert_eq!(got, draws(x), "{name}");
            // An eternalized one.
            let mut g = watching(n, 0);
            put(&mut g, 0, "Jinnie Fay, Jetmir's Second");
            let card = graveyard(&mut g, 0, "Fanatic of Rhonas");
            let got = drawn(&mut g, 0, |g| activate(g, card, 0, answer));
            let (name, x) = if cat { ("Cat", 2) } else { ("Fanatic of Rhonas", 4) };
            sized(&g, 0, name, 1, x);
            assert_eq!(got, draws(x), "{name}");
            let t = tokens(&g, 0, name)[0];
            assert_eq!(g.has_subtype(t, "Zombie"), !cat);
            let color = if cat { 4 } else { 2 };
            assert!((0..5).all(|c| g.colors_of(t)[c] == (c == color)), "{name}");
        }
    }
}

// ---- As before ----

#[test]
fn tokens_with_a_printed_size_enter_as_before() {
    for n in [2, 4] {
        let mut g = watching(n, 0);
        let c = hand(&mut g, 0, "Secure the Wastes");
        let got = drawn(&mut g, 0, |g| {
            act(g, Action::CastX(c, 3));
            settle(g);
        });
        sized(&g, 0, "Warrior", 3, 1);
        assert_eq!(got, 1, "Welcoming Vampire, once");
        assert!(tokens(&g, 0, "Warrior")
            .iter()
            .all(|&t| g.obj(t).copy_base_pt.is_none()));
    }
}
