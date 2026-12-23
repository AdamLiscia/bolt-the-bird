//! Push 4 core, lane freecast: which halves and faces an effect that casts a card without paying offers.
//! Engine in bolt-core/src/game/w4c_freecast.rs. Helpers copied from w4_c_permit.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 716.3a "When casting an adventurer card as an Adventure, only the alternative characteristics are
//!   evaluated to see if it can be cast." (721.3a says the same of an Omen, 709.3a of a split card's half.)
//! - 716.3d "Instead of putting a spell that was cast as an Adventure into its owner's graveyard as it
//!   resolves, its controller exiles it. For as long as that card remains exiled, that player may play it."
//! - 712.8 "A double-faced spell is cast with its front face up by default."
//! - 712.8b "A player casting a modal double-faced card or a copy of a modal double-faced card as a spell
//!   chooses which face they are casting before putting it onto the stack."
//! - 712.8c "Only the face that will be face up on the stack is evaluated to determine if it can be cast."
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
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
    // No opening hands or draw: each test deals its own.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// Passes until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B}, {2}{B} instant
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R} artifact

/// `p`'s cards in the open window, sorted.
fn offered(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| *a != Action::PassPriority);
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

fn sorted(mut v: Vec<Action>) -> Vec<Action> {
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

/// Casts `name` (no targets) from seat 0's hand, up to the free-cast window it opens.
fn window_of(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    until_asked(g);
    assert_eq!(g.pending, Pending::FreeCast(0), "{name}");
}

fn tap_out(g: &mut Game, p: usize) {
    for x in g.battlefield.clone() {
        if g.obj(x).controller == p && g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// Rule 1: "You may cast a spell with mana value 3 or less from your hand".
#[test]
fn an_adventure_is_cast_free_and_leaves_its_creature_to_cast_later() {
    for n in [2, 4] {
        let mut g = multi(n);
        let knight = hand(&mut g, 0, KNIGHT);
        window_of(&mut g, "Sram's Expertise");
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        );
        let (lands, cards, before) = (tapped_lands(&g, 0), hand_len(&g, 0), life(&g));
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!(tapped_lands(&g, 0), lands, "nothing paid");
        assert_eq!(hand_len(&g, 0), cards, "cast one, drew one");
        assert_eq!(life(&g)[0], before[0] - 1);
        assert_eq!(zone(&g, knight), Zone::Exile);
        // On an adventure: the creature, for its cost, and not the Adventure again.
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        act(&mut g, Action::Cast(knight));
        assert_eq!(tapped_lands(&g, 0), lands + 1);
        settle(&mut g);
        assert_eq!(zone(&g, knight), Zone::Battlefield);
    }
}

/// Rules 2 and 4: each face against the cap by itself.
#[test]
fn a_mana_value_cap_checks_the_half_or_face_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, n - 1, "Sol Ring");
        let birgi = hand(&mut g, 0, BIRGI);
        let giant = hand(&mut g, 0, "Realm-Cloaked Giant // Cast Off"); // 7, 5
        let mut five = g.clone();
        window_of(&mut g, "Sram's Expertise"); // 3 or less
        assert_eq!(offered(&g), vec![Action::Cast(birgi)]);
        window_of(&mut five, "Rishkar's Expertise"); // 5 or less
        assert_eq!(
            offered(&five),
            sorted(vec![
                Action::Cast(birgi),
                Action::CastModal(birgi, 1),
                Action::CastOmen(giant)
            ])
        );
        let lands = tapped_lands(&five, 0);
        act(&mut five, Action::CastModal(birgi, 1));
        settle(&mut five);
        assert_eq!(
            (zone(&five, birgi), tapped_lands(&five, 0)),
            (Zone::Battlefield, lands)
        );
        assert!(five.types_of(birgi).artifact && !five.types_of(birgi).creature);
        assert_eq!(zone(&five, giant), Zone::Hand, "one spell");
    }
}

/// CR 702.85a: "You may cast that card without paying its mana cost if the resulting spell's mana value is
/// less than this spell's mana value."
#[test]
fn cascade_checks_the_resulting_spell() {
    for n in [2, 4] {
        for (name, want) in [
            (BIRGI, vec![Action::Cast as fn(ObjId) -> Action]),
            (KNIGHT, vec![Action::Cast, Action::CastOmen]),
        ] {
            let mut g = multi(n);
            let hit = library(&mut g, 0, name);
            let too_much = library(&mut g, 0, "Stormkeld Vanguard // Bear Down"); // the card is 6
            window_of(&mut g, "Bloodbraid Elf");
            let want: Vec<Action> = want.into_iter().map(|f| f(hit)).collect();
            assert_eq!(offered(&g), sorted(want), "{name}");
            assert_ne!(zone(&g, too_much), Zone::Hand);
            act(&mut g, Action::PassPriority);
            settle(&mut g);
            assert_eq!(zone(&g, hit), Zone::Library, "not cast: to the bottom");
        }
    }
}

/// Rule 4: "You may cast instant and sorcery spells with mana value X or less from among them".
#[test]
fn an_instant_or_sorcery_spell_means_the_half_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        let birgi = library(&mut g, 0, BIRGI);
        let divination = library(&mut g, 0, "Divination");
        let knight = library(&mut g, 0, KNIGHT);
        let epic = hand(&mut g, 0, "Epic Experiment");
        let mut two = g.clone();
        act(&mut g, Action::CastX(epic, 3));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(divination), Action::CastOmen(knight)])
        );
        act(&mut g, Action::CastOmen(knight));
        assert_eq!(g.pending, Pending::FreeCast(0), "any number");
        assert_eq!(offered(&g), vec![Action::Cast(divination)]);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(
            [zone(&g, knight), zone(&g, divination), zone(&g, birgi)],
            [Zone::Exile, Zone::Graveyard, Zone::Graveyard]
        );
        // Profane Insight has mana value 3.
        act(&mut two, Action::CastX(epic, 2));
        until_asked(&mut two);
        assert!(matches!(two.pending, Pending::Priority(_)));
        assert_eq!(zone(&two, knight), Zone::Graveyard);
    }
}

/// An "instant or sorcery card" is one in that zone, where an adventurer card has only its normal
/// characteristics (CR 716.4).
#[test]
fn an_instant_or_sorcery_card_is_not_an_adventurer_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let knight = graveyard(&mut g, n - 1, KNIGHT);
        let split = graveyard(&mut g, n - 1, "Fire // Ice");
        let plunder = hand(&mut g, 0, "Memory Plunder");
        act(&mut g, Action::Cast(plunder));
        assert_eq!(object_targets(&g), vec![split]);
        act(&mut g, Action::Target(Target::Object(split)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)]),
            "either half (CR 709.3)"
        );
        assert_eq!(zone(&g, knight), Zone::Graveyard);
    }
}

/// Rule 3. CR 712.8: "A double-faced spell is cast with its front face up by default." Only a modal
/// double-faced card gives the choice (712.8b). And CR 716.3d: whoever cast the Adventure may play the card.
#[test]
fn a_transforming_card_is_cast_front_face_up_and_a_stolen_adventure_is_the_casters() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let keeper = library(&mut g, 0, "Bloodline Keeper // Lord of Lineage");
        for p in 1..q {
            library(&mut g, p, "Mind Stone");
        }
        let knight = library(&mut g, q, KNIGHT);
        window_of(&mut g, "Etali, Primal Conqueror // Etali, Primal Sickness");
        assert!(can(&g, Action::Cast(keeper)) && !can(&g, Action::CastModal(keeper, 1)));
        assert!(can(&g, Action::Cast(knight)) && can(&g, Action::CastOmen(knight)));
        act(&mut g, Action::CastOmen(knight));
        act(&mut g, Action::Cast(keeper));
        settle(&mut g);
        assert!(!g.obj(keeper).transformed && zone(&g, keeper) == Zone::Battlefield);
        assert_eq!(zone(&g, knight), Zone::Exile);
        let owner_may = |g: &Game| {
            let mut h = g.clone();
            advance(&mut h, |g| {
                g.active == q && g.step == Step::Main1 && g.pending == Pending::Priority(q)
            });
            can(&h, Action::Cast(knight))
        };
        assert!(!owner_may(&g), "not its owner");
        act(&mut g, Action::Cast(knight));
        settle(&mut g);
        assert_eq!(
            (zone(&g, knight), g.obj(knight).controller),
            (Zone::Battlefield, 0)
        );
    }
}

/// CR 107.3b: cast without paying its mana cost, the only choice for X is 0.
#[test]
fn a_half_with_x_is_cast_with_x_0() {
    for n in [2, 4] {
        let mut g = multi(n);
        let split = hand(&mut g, 0, "Expansion // Explosion"); // {X}{U}{U}{R}{R}
        window_of(&mut g, "Rishkar's Expertise");
        assert_eq!(
            offered(&g),
            vec![Action::CastOmen(split)],
            "no spell for Expansion to copy"
        );
        act(&mut g, Action::CastOmen(split));
        assert!(matches!(g.pending, Pending::ChooseTarget(0)), "X isn't asked");
        act(&mut g, Action::Target(Target::Player(n - 1)));
        act(&mut g, Action::Target(Target::Player(0)));
        let explosion = g.items.iter().find(|i| i.source == split).unwrap();
        assert_eq!(explosion.x, 0);
        let before = life(&g);
        settle(&mut g);
        assert_eq!(life(&g), before);
    }
}

#[test]
fn an_aftermath_half_is_cast_only_from_the_graveyard() {
    let mut g = multi(4);
    let commit = hand(&mut g, 0, "Commit // Memory"); // 4, 6
    let archangel = put(&mut g, 0, "Maelstrom Archangel"); // no cap
    attack(&mut g, archangel, 3);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    assert_eq!(offered(&g), vec![Action::Cast(commit)]);
}

/// A land with an Adventure (Midgar): the spell half is a spell, the land isn't.
#[test]
fn a_land_with_an_adventure_offers_its_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, n - 1, "Grizzly Bears");
        let archangel = put(&mut g, 0, "Maelstrom Archangel");
        let midgar = hand(&mut g, 0, "Midgar, City of Mako // Reactor Raid");
        attack(&mut g, archangel, n - 1);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::FreeCast(0)) || g.step == Step::Main2
        });
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(offered(&g), vec![Action::CastOmen(midgar)]);
    }
}

/// "Until end of turn, you may cast noncreature spells from among those cards without paying their mana
/// costs": Narset's permission lasts, so the halves are offered with priority, at their own timing.
#[test]
fn a_lasting_permission_offers_halves_and_faces_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let narset = put(&mut g, 0, "Narset, Enlightened Master");
        library(&mut g, 0, "Grizzly Bears");
        library(&mut g, 0, "Forest");
        let birgi = library(&mut g, 0, BIRGI);
        let knight = library(&mut g, 0, KNIGHT);
        attack(&mut g, narset, n - 1);
        advance(&mut g, |g| {
            zone(g, knight) == Zone::Exile && g.pending == Pending::Priority(0)
        });
        assert!(can(&g, Action::CastOmen(knight)), "an instant");
        assert!(!castable(&g, knight) && !can(&g, Action::CastModal(birgi, 1)));
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        tap_out(&mut g, 0);
        assert!(can(&g, Action::CastModal(birgi, 1)) && can(&g, Action::CastOmen(knight)));
        assert!(
            !can(&g, Action::Cast(birgi)) && !can(&g, Action::Cast(knight)),
            "creature spells"
        );
        let mut later = g.clone();
        advance(&mut later, |g| g.turn == 4);
        assert!(!can(&later, Action::CastOmen(knight)));
        act(&mut g, Action::CastModal(birgi, 1));
        settle(&mut g);
        assert!(zone(&g, birgi) == Zone::Battlefield && g.types_of(birgi).artifact);
    }
}

/// Omniscience: "You may cast spells from your hand without paying their mana costs."
#[test]
fn omniscience_casts_a_back_face_free() {
    for n in [2, 4] {
        let mut g = multi(n);
        let birgi = hand(&mut g, 0, BIRGI);
        let knight = hand(&mut g, 0, KNIGHT);
        tap_out(&mut g, 0);
        assert!(!can(&g, Action::CastModal(birgi, 1)) && !can(&g, Action::CastOmen(knight)));
        put(&mut g, 0, "Omniscience");
        assert!(can(&g, Action::CastModal(birgi, 1)) && can(&g, Action::CastOmen(knight)));
        act(&mut g, Action::CastModal(birgi, 1));
        settle(&mut g);
        assert!(zone(&g, birgi) == Zone::Battlefield && g.types_of(birgi).artifact);
    }
}

/// CR 709.3c: a copy of a split card has both halves.
#[test]
fn a_copy_of_a_card_offers_both_halves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let split = graveyard(&mut g, 0, "Fire // Ice");
        let mastery = hand(&mut g, 0, "Mizzix's Mastery");
        act(&mut g, Action::Cast(mastery));
        act(&mut g, Action::Target(Target::Object(split)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let v = offered(&g);
        let (Some(&Action::Cast(c)), Some(&Action::CastOmen(o)), 2) = (v.first(), v.last(), v.len()) else {
            panic!("{v:?}");
        };
        assert!(c == o && c != split);
    }
}

/// Wild Evocation: "Otherwise, the player casts it without paying its mana cost if able." They choose how.
#[test]
fn a_forced_cast_lets_the_player_choose_the_half() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Wild Evocation");
        let knight = hand(&mut g, 1, KNIGHT);
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(1)));
        assert_eq!(
            sorted(g.legal_actions()),
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)]),
            "no pass"
        );
    }
}

/// Ordinary cards are offered as before, and a land card isn't cast.
#[test]
fn a_window_of_ordinary_cards_stays_the_same() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Serra Angel");
        hand(&mut g, 0, "Forest");
        let divination = hand(&mut g, 0, "Divination");
        window_of(&mut g, "Sram's Expertise");
        assert_eq!(
            g.legal_actions(),
            vec![
                Action::PassPriority,
                Action::Cast(bears),
                Action::Cast(divination)
            ]
        );
    }
}

/// Maralen: "a spell with mana value less than or equal to the number of Elves and Faeries you control",
/// counted as it's cast. Afterwards the exiled Adventure is an ordinary one (CR 716.3d).
#[test]
fn maralen_counts_for_the_half_being_cast() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        library(&mut g, q, "Forest");
        let knight = library(&mut g, q, KNIGHT);
        let maralen = hand(&mut g, 0, "Maralen, Fae Ascendant");
        act(&mut g, Action::Cast(maralen));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, knight), Zone::Exile);
        assert!(can(&g, Action::Cast(knight)), "1, with one Elf Faerie");
        assert!(!can(&g, Action::CastOmen(knight)), "3");
        put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 0, "Llanowar Elves");
        assert!(can(&g, Action::Cast(knight)) && can(&g, Action::CastOmen(knight)));
        let lands = tapped_lands(&g, 0);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!((zone(&g, knight), tapped_lands(&g, 0)), (Zone::Exile, lands));
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        act(&mut g, Action::Cast(knight));
        assert_eq!(tapped_lands(&g, 0), lands + 1, "for its cost");
    }
}

/// Dazzling Sphinx: "until they exile an instant or sorcery card. You may cast *that card*".
#[test]
fn that_card_is_not_another_card_exiled_on_the_way() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let sphinx = put(&mut g, 0, "Dazzling Sphinx");
        let split = library(&mut g, q, "Fire // Ice");
        let knight = library(&mut g, q, KNIGHT); // on top: exiled first, not an instant card
        attack(&mut g, sphinx, q);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::FreeCast(0)) || g.step == Step::Main2
        });
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        );
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!([zone(&g, split), zone(&g, knight)], [Zone::Library; 2]);
    }
}
