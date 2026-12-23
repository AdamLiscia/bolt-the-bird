//! Cards push 3, Standard lane S19. Scripts in src/scripts/w3_s19.rs. Helpers copied from tests/w2_l8.rs.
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

#[test]
fn every_lane_w3_s19_card_is_supported() {
    // Parked, one line per card:
    // Diamond Weapon: [needs:count][needs:other] {1} less for each permanent card in your graveyard; prevent all combat damage dealt to itself
    // Cid, Timeless Artificer: [needs:count] +1/+1 for each Artificer you control and each Artificer card in your graveyard, on artifact creatures and Heroes
    // Ignis Scientia: [needs:branch] create a Food token if a creature card was exiled this way
    // Namazu Trader: [needs:choice] needs surveil order choice
    // Commune with Beavers: [needs:other] no pick of "an artifact, creature, or land card" from looked-at cards
    // Blitzball: [needs:other] activate only if an opponent was dealt combat damage by a legendary creature this turn
    // Chandra, Spark Hunter: [needs:branch][needs:other][needs:token=3/2 colorless Vehicle artifact with crew 1] animate a target Vehicle until end of turn; sacrifice an artifact or discard a card as it resolves, "if you do"
    // Oildeep Gearhulk: [needs:branch][needs:choice] look at target player's hand, may choose any card; "if you do", they discard it, then draw
    // Perilous Snare: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Vnwxt, Verbose Host: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Burnout Bashtronaut: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Mendicant Core, Guidelight: [needs:keyword-trigger][needs:copy] start your engines! / max speed (no speed in the engine)
    // Alacrian Armory: [needs:keyword-trigger][needs:other] a target Mount becomes saddled, a target Vehicle becomes an artifact creature until end of turn
    // Pride of the Road: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Rangers' Refueler: [needs:keyword-trigger][needs:other] "whenever you activate an exhaust ability"; the source becomes an artifact creature for good
    // Risen Necroregent: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Haunt the Network: [needs:count] target opponent loses X life and you gain X life, X the artifacts you control
    // Marshals' Pathcruiser: [needs:other] the source becomes an artifact creature for good
    // Leonin Surveyor: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Midnight Mangler: [needs:other] an artifact creature during turns other than yours
    // Endrider Catalyzer: [needs:keyword-trigger] start your engines! / max speed (no speed in the engine)
    // Alacrian Jaguar: [needs:keyword-trigger] "attacks while saddled"
    // Run Over: [needs:cost] {1} less if it targets a Mount or Vehicle you control
    // Wilt-Leaf Liege: [needs:other] onto the battlefield if an opponent's spell or ability makes you discard it; "other [color] creatures you control"
    // Ingenious Leonin: [needs:branch] first strike only if the target is a Cat
    // Knight of Malice: [needs:other] hexproof from white; +1/+0 while any player controls a white permanent
    // Mold Adder: [needs:other] "whenever an opponent casts a blue or black spell"
    // Cemetery Recruitment: [needs:branch] draw a card if the returned card is a Zombie card
    // Tyrox, Saurid Tyrant: no script needed (no rules text); checked below
    supported("Tyrox, Saurid Tyrant");
    for name in bolt_cards::scripts::W3_S19_SCRIPTED {
        supported(name);
    }
}

// ---- behaviour, card by card ----

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

/// Takes the first wanted action that's legal now (else the first legal action).
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn plus(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn untap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = false;
}

/// Untaps everything `p` controls.
fn refresh(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        untap(g, x);
    }
}

/// Attacks with `who` (one opponent) and stops with the attack triggers waiting.
fn attack(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

/// Which of WUBRG and colorless `l` taps for by hand now.
fn taps_for(g: &mut Game, l: ObjId) -> Vec<u8> {
    g.manual_mana[0] = true;
    let v = (0..6).filter(|&c| can(g, Action::TapForMana(l, c))).collect();
    g.manual_mana[0] = false;
    v
}

/// Taps every land of `p` but `keep` of them.
fn leave_lands(g: &mut Game, p: usize, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for &l in &lands[keep..] {
        g.objects[l.0 as usize].tapped = true;
    }
}

#[test]
fn tidus_grows_with_your_artifacts_and_taps_as_he_attacks() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tidus, Blitzball Star");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(plus(&g, t), 0, "not an artifact");
    let c = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, c, first);
    assert_eq!((plus(&g, t), pt(&g, t)), (1, (3, 2)));
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    attack(&mut g, &[t]);
    run(&mut g, |g| {
        let mut l = object_targets(g);
        l.sort_by_key(|x| x.0);
        assert_eq!(l, vec![a, b], "only the opponent's creatures");
        at(b)
    });
    assert!(g.obj(b).tapped && !g.obj(a).tapped);
}

#[test]
fn tidus_ignores_an_opponents_artifact() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tidus, Blitzball Star");
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Sol Ring");
    cast_with(&mut g, c, first);
    assert_eq!(plus(&g, t), 0);
}

#[test]
fn capital_city_makes_mana_and_cycles() {
    let mut g = game_with(2, 0);
    let l = put(&mut g, 0, "Capital City");
    assert_eq!(taps_for(&mut g, l), vec![5]);
    let c = hand(&mut g, 0, "Shock");
    assert!(!can(&g, Action::Cast(c)), "colorless alone");
    put(&mut g, 0, "Plains");
    assert!(can(&g, Action::Cast(c)), "the {{1}} from the Plains");
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    assert!(g.obj(l).tapped);
    let mut g = game2();
    let l = hand(&mut g, 0, "Capital City");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!((zone(&g, l), hand_len(&g, 0)), (Zone::Graveyard, h));
}

#[test]
fn gaelicat_wants_two_artifacts() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gaelicat");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, c), (1, 3), "one of yours");
    put(&mut g, 0, "Ornithopter");
    assert_eq!(pt(&g, c), (3, 3));
    assert!(g.keywords(c).has(Keywords::FLYING) && g.keywords(c).has(Keywords::VIGILANCE));
}

#[test]
fn four_players_combat_tutorial() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let h = hands(&g);
    let c = hand(&mut g, 0, "Combat Tutorial");
    let mut offered = vec![];
    cast_with(&mut g, c, |g| {
        if can(g, face(2)) {
            assert!((0..4).all(|p| can(g, face(p))), "any player");
            return face(2);
        }
        offered = object_targets(g);
        at(b)
    });
    assert_eq!(offered, vec![b], "a creature you control");
    assert_eq!(hands(&g), vec![h[0], h[1], h[2] + 2, h[3]]);
    assert_eq!((plus(&g, b), plus(&g, theirs)), (1, 0));
}

#[test]
fn combat_tutorial_needs_no_creature() {
    let mut g = game2();
    let h = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Combat Tutorial");
    cast_with(&mut g, c, want(vec![face(0)]));
    assert_eq!(hand_len(&g, 0), h + 2);
}

#[test]
fn sahagin_wants_four_mana_on_a_noncreature_spell() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sahagin");
    for (name, n) in [("Divination", 0), ("Shivan Dragon", 0), ("Concentrate", 1)] {
        refresh(&mut g, 0);
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(plus(&g, s), n, "{name}");
        assert_eq!(g.keywords(s).has(Keywords::UNBLOCKABLE), n > 0, "{name}");
    }
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(s).has(Keywords::UNBLOCKABLE), "this turn only");
    let c = hand(&mut g, 1, "Concentrate");
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    cast_with(&mut g, c, first);
    assert_eq!(plus(&g, s), 1, "an opponent's spell");
}

#[test]
fn call_the_mountain_chocobo_finds_a_mountain_and_a_bird_twice() {
    let mut g = game2();
    let m = library(&mut g, 0, "Mountain");
    let dual = library(&mut g, 0, "Stomping Ground");
    let forest = library(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Call the Mountain Chocobo");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(m)) && l.contains(&Action::Pick(dual)));
        assert!(!l.contains(&Action::Pick(forest)));
        Action::Pick(dual)
    });
    assert_eq!((zone(&g, dual), zone(&g, m)), (Zone::Hand, Zone::Library));
    let b = tokens(&g, 0, "Bird");
    assert_eq!((b.len(), pt(&g, b[0])), (1, (2, 2)));
    assert_eq!(g.colors_of(b[0]), [false, false, false, false, true]);
    act(&mut g, Action::PlayLand(dual));
    settle(&mut g);
    assert_eq!(pt(&g, b[0]), (3, 2), "landfall");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, want(vec![Action::Pick(m)]));
    assert_eq!((zone(&g, m), zone(&g, c)), (Zone::Hand, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Bird").len(), 2);
}

#[test]
fn suplex_exiles_what_it_kills_or_an_artifact() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let a = put(&mut g, 1, "Serra Angel");
    let r = put(&mut g, 1, "Sol Ring");
    for (mode, target) in [(0, a), (0, b), (1, r)] {
        let c = hand(&mut g, 0, "Suplex");
        act(&mut g, Action::CastModal(c, mode));
        run(&mut g, |g| {
            assert_eq!(object_targets(g).contains(&r), mode == 1);
            at(target)
        });
    }
    assert_eq!(zone(&g, a), Zone::Battlefield, "3 damage isn't enough");
    assert_eq!((zone(&g, b), zone(&g, r)), (Zone::Exile, Zone::Exile));
    let c = hand(&mut g, 0, "Shock");
    cast_with(&mut g, c, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Exile, "dies later this turn");
}

#[test]
fn baron_and_treno_enter_tapped() {
    for (name, colors) in [
        ("Baron, Airship Kingdom", vec![1, 3]),
        ("Treno, Dark City", vec![1, 2]),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        assert!(g.obj(l).tapped);
        untap(&mut g, l);
        assert_eq!(taps_for(&mut g, l), colors);
    }
}

#[test]
fn webstrike_elite_cycles_for_x() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let stone = put(&mut g, 1, "Mind Stone");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let cycle = |id, x| Action::ActivateX {
        id,
        n: 0,
        victim: None,
        x,
    };
    let c = hand(&mut g, 0, "Webstrike Elite");
    let h = hand_len(&g, 0);
    act(&mut g, cycle(c, 2));
    let mut offered = vec![];
    run(&mut g, |g| {
        offered = object_targets(g);
        at(stone)
    });
    assert_eq!(offered, vec![stone], "mana value 2, not a creature");
    assert_eq!((zone(&g, stone), zone(&g, c)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), h, "discarded one, drew one");
    let c = hand(&mut g, 0, "Webstrike Elite");
    act(&mut g, cycle(c, 3));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, anthem), Zone::Battlefield, "up to one");
    let c = hand(&mut g, 0, "Webstrike Elite");
    refresh(&mut g, 0);
    act(&mut g, cycle(c, 0));
    run(&mut g, |g| {
        assert_eq!(g.legal_actions(), vec![Action::No], "nothing has mana value 0");
        Action::No
    });
    assert_eq!(
        (zone(&g, ring), zone(&g, bears)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

/// A 1/1 colorless Pilot that crews Ribskiff (crew 3) alone.
fn check_pilot(g: &mut Game) {
    let p = tokens(g, 0, "Pilot");
    assert_eq!((p.len(), pt(g, p[0])), (1, (1, 1)));
    assert_eq!(g.colors_of(p[0]), [false; 5]);
    let v = put(g, 0, "Ribskiff");
    act(g, Action::ActivateWith(v, 0, p[0]));
    settle(g);
    assert!(g.types_of(v).creature && g.obj(p[0]).tapped);
}

#[test]
fn back_on_track_returns_a_creature_or_vehicle() {
    for vehicle in [true, false] {
        let mut g = game2();
        let v = graveyard(&mut g, 0, "Smuggler's Copter");
        let b = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Sol Ring");
        graveyard(&mut g, 1, "Grizzly Bears");
        let back = if vehicle { v } else { b };
        let c = hand(&mut g, 0, "Back on Track");
        cast_with(&mut g, c, |g| {
            let mut l = object_targets(g);
            l.sort_by_key(|x| x.0);
            assert_eq!(l, vec![v, b]);
            at(back)
        });
        assert_eq!(zone(&g, back), Zone::Battlefield);
        check_pilot(&mut g);
    }
}

#[test]
fn greasewrench_goblin_rummages_once() {
    let mut g = game2();
    let c = put(&mut g, 0, "Greasewrench Goblin");
    let a = hand(&mut g, 0, "Shock");
    let b = hand(&mut g, 0, "Sol Ring");
    let keep = hand(&mut g, 0, "Murder");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        assert!(
            can(g, Action::No) || can(g, Action::Yes),
            "up to two: {:?}",
            g.legal_actions()
        );
        want(vec![
            Action::Discard(a),
            Action::Discard(b),
            Action::Pick(a),
            Action::Pick(b),
        ])(g)
    });
    assert_eq!(asked, 2);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, keep)),
        (Zone::Graveyard, Zone::Graveyard, Zone::Hand)
    );
    assert_eq!((hand_len(&g, 0), plus(&g, c)), (h, 1));
    assert!(!can(&g, Action::Activate(c, 0)), "exhausted");
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Activate(c, 0)), "for good");
    // Discarding none still puts the counter.
    let d = put(&mut g, 0, "Greasewrench Goblin");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, no_or_first);
    assert_eq!((hand_len(&g, 0), plus(&g, d)), (h, 1));
}

#[test]
fn molt_tender_mills_and_eats_the_graveyard_for_mana() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Molt Tender");
    let top = library(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Island");
    assert!(
        !can(&g, Action::ActivateWith(m, 1, theirs)),
        "your graveyard is empty"
    );
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(zone(&g, top), Zone::Graveyard);
    let keep = graveyard(&mut g, 0, "Island");
    assert!(!can(&g, Action::ActivateWith(m, 1, top)), "tapped");
    untap(&mut g, m);
    let c = hand(&mut g, 0, "Shock");
    assert!(!can(&g, Action::ActivateWith(m, 1, theirs)));
    act(&mut g, Action::ActivateWith(m, 1, top));
    assert_eq!(
        (0..5).filter(|&k| can(&g, Action::Mode(k))).count(),
        5,
        "any color"
    );
    act(&mut g, Action::Mode(3));
    assert!(g.items.is_empty(), "a mana ability");
    assert_eq!((zone(&g, top), zone(&g, keep)), (Zone::Exile, Zone::Graveyard));
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn broadside_barrage_burns_and_loots() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let j = put(&mut g, 1, "Jace Beleren");
    let x = hand(&mut g, 0, "Murder");
    let h = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Broadside Barrage");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if can(g, at(a)) {
            assert!(can(g, at(j)) && !can(g, face(1)));
            return at(a);
        }
        want(vec![Action::Discard(x), Action::Pick(x)])(g)
    });
    assert_eq!((zone(&g, a), zone(&g, x)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn rocky_roads_wants_a_mount_or_vehicle() {
    for (name, seat, tapped) in [
        ("Smuggler's Copter", 0, false),
        ("The Gitrog, Ravenous Ride", 0, false),
        ("Smuggler's Copter", 1, true),
        ("Grizzly Bears", 0, true),
    ] {
        let mut g = game2();
        put(&mut g, seat, name);
        let l = hand(&mut g, 0, "Rocky Roads");
        act(&mut g, Action::PlayLand(l));
        assert_eq!(g.obj(l).tapped, tapped, "{name} {seat}");
        untap(&mut g, l);
        assert_eq!(taps_for(&mut g, l), vec![3]);
    }
}

#[test]
fn rocky_roads_becomes_a_pilot_at_sorcery_speed() {
    let mut g = game2();
    let l = put(&mut g, 0, "Rocky Roads");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, face(1));
    assert!(!can(&g, Action::Activate(l, 0)), "only as a sorcery");
    settle(&mut g);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(zone(&g, l), Zone::Graveyard);
    check_pilot(&mut g);
}

/// Casts `name` with a creature, a Vehicle and another artifact around, at the uncrewed Vehicle or
/// the creature; returns where the target went.
fn hits_creature_or_vehicle(name: &str, vehicle: bool) -> Zone {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let v = put(&mut g, 1, "Smuggler's Copter");
    put(&mut g, 1, "Sol Ring");
    let target = if vehicle { v } else { b };
    let c = hand(&mut g, 0, name);
    cast_with(&mut g, c, |g| {
        let mut l = object_targets(g);
        l.sort_by_key(|x| x.0);
        assert_eq!(l, vec![b, v], "no plain artifact");
        at(target)
    });
    assert!(g.obj(target).owner == 1);
    zone(&g, target)
}

#[test]
fn bounce_off_returns_a_creature_or_vehicle() {
    assert_eq!(hits_creature_or_vehicle("Bounce Off", true), Zone::Hand);
    assert_eq!(hits_creature_or_vehicle("Bounce Off", false), Zone::Hand);
}

#[test]
fn spin_out_destroys_a_creature_or_vehicle() {
    assert_eq!(hits_creature_or_vehicle("Spin Out", true), Zone::Graveyard);
    assert_eq!(hits_creature_or_vehicle("Spin Out", false), Zone::Graveyard);
}

#[test]
fn four_players_engine_rat() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Engine Rat");
    assert!(g.keywords(r).has(Keywords::DEATHTOUCH));
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 36, 36, 36], "no {{T}} in the cost");
}

#[test]
fn scrap_compactor_shoots_or_crushes() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let a = put(&mut g, 1, "Serra Angel");
    let v = put(&mut g, 1, "Smuggler's Copter");
    let s = put(&mut g, 0, "Scrap Compactor");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g| {
        assert!(!can(g, at(v)), "a creature only");
        at(b)
    });
    assert_eq!((zone(&g, b), zone(&g, s)), (Zone::Graveyard, Zone::Graveyard));
    let s = put(&mut g, 0, "Scrap Compactor");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Battlefield, "3 damage");
    let s = put(&mut g, 0, "Scrap Compactor");
    act(&mut g, Action::Activate(s, 1));
    run(&mut g, |g| {
        assert!(can(g, at(a)));
        at(v)
    });
    assert_eq!((zone(&g, v), zone(&g, s)), (Zone::Graveyard, Zone::Graveyard));
}

/// Seat 0's upkeep on `turn`: picks `mode`, answers the rest with `list`; returns the modes offered.
fn pact_upkeep(g: &mut Game, turn: u32, mode: u8, list: Vec<Action>) -> Vec<u8> {
    g.start_turn(turn, 0);
    let mut offered = vec![];
    let mut guard = 0;
    while !g.players[0].lost && g.step != Step::Draw {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if l.iter().any(|a| matches!(a, Action::Mode(_))) {
            offered = (0..4).filter(|&m| l.contains(&Action::Mode(m))).collect();
            Action::Mode(mode)
        } else if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            want(list.clone())(g)
        };
        act(g, a);
    }
    offered
}

#[test]
fn four_players_demonic_pact() {
    let mut g = multi(4);
    put(&mut g, 0, "Demonic Pact");
    for p in 1..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Shock");
        }
    }
    let h = hands(&g);
    assert_eq!(pact_upkeep(&mut g, 7, 0, vec![face(2)]), vec![0, 1, 2, 3]);
    assert_eq!(life(&g), vec![44, 40, 36, 40]);
    assert_eq!(pact_upkeep(&mut g, 11, 1, vec![face(2)]), vec![1, 2, 3]);
    // Each call ends in the draw step, after seat 0's card for the turn.
    assert_eq!(hands(&g), vec![h[0] + 2, h[1], h[2] - 2, h[3]]);
    assert_eq!(pact_upkeep(&mut g, 15, 2, vec![]), vec![2, 3]);
    assert_eq!(hands(&g), vec![h[0] + 3 + 2, h[1], h[2] - 2, h[3]]);
    assert!((0..4).all(|p| !g.players[p].lost));
    pact_upkeep(&mut g, 19, 3, vec![]);
    assert_eq!(
        (0..4).map(|p| g.players[p].lost).collect::<Vec<_>>(),
        vec![true, false, false, false]
    );
}

#[test]
fn demonic_pact_counts_modes_per_object() {
    let mut g = game2();
    let d = put(&mut g, 0, "Demonic Pact");
    let h = hand_len(&g, 0);
    pact_upkeep(&mut g, 5, 2, vec![]);
    assert_eq!(hand_len(&g, 0), h + 2 + 1, "and the turn's draw");
    g.start_turn(6, 1);
    let modes = |g: &Game| g.legal_actions().iter().any(|a| matches!(a, Action::Mode(_)));
    while g.step != Step::Draw {
        assert!(!modes(&g), "not on an opponent's upkeep");
        act(&mut g, Action::PassPriority);
    }
    let c = hand(&mut g, 0, "Disenchant");
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    cast_with(&mut g, c, want(vec![at(d)]));
    assert_eq!(zone(&g, d), Zone::Graveyard);
    put(&mut g, 0, "Demonic Pact");
    assert_eq!(pact_upkeep(&mut g, 7, 2, vec![]), vec![0, 1, 2, 3]);
}

#[test]
fn voracious_greatshark_counters_a_creature_or_artifact_spell() {
    for (name, hit) in [("Grizzly Bears", true), ("Sol Ring", true), ("Divination", false)] {
        let mut g = game2();
        turn_of(&mut g, 4, 1);
        let spell = hand(&mut g, 1, name);
        act(&mut g, Action::Cast(spell));
        let h = hand_len(&g, 1);
        act(&mut g, Action::PassPriority);
        let s = hand(&mut g, 0, "Voracious Greatshark");
        act(&mut g, Action::Cast(s));
        run(&mut g, |g| {
            assert!(hit, "{name} isn't a target");
            assert_eq!(object_targets(g), vec![spell]);
            at(spell)
        });
        assert_eq!(zone(&g, s), Zone::Battlefield);
        let there = named(&g, 1, name).len();
        assert_eq!((zone(&g, spell), there), (Zone::Graveyard, 0), "{name}");
        assert_eq!(
            hand_len(&g, 1),
            if hit { h } else { h + 2 },
            "Divination resolves"
        );
    }
}

#[test]
fn maalfeld_twins_leave_two_zombies() {
    let mut g = game2();
    let m = put(&mut g, 0, "Maalfeld Twins");
    let c = hand(&mut g, 0, "Murder");
    cast_with(&mut g, c, want(vec![at(m)]));
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2);
    for z in z {
        assert_eq!(pt(&g, z), (2, 2));
        assert_eq!(g.colors_of(z), [false, false, true, false, false]);
    }
}

#[test]
fn stasis_snare_holds_a_creature_at_instant_speed() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    let s = hand(&mut g, 0, "Stasis Snare");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![b]);
        at(b)
    });
    assert_eq!((zone(&g, b), zone(&g, mine)), (Zone::Exile, Zone::Battlefield));
    let c = hand(&mut g, 0, "Disenchant");
    if g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, c, want(vec![at(s)]));
    assert_eq!((zone(&g, s), zone(&g, b)), (Zone::Graveyard, Zone::Battlefield));
    assert_eq!(g.obj(b).controller, 1);
}

#[test]
fn make_a_stand_covers_your_creatures_this_turn() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Make a Stand");
    cast_with(&mut g, c, first);
    assert_eq!((pt(&g, a), pt(&g, b)), ((3, 2), (2, 2)));
    let c = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Graveyard));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(pt(&g, a), (2, 2));
    assert!(!g.keywords(a).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn adamant_will_saves_any_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Adamant Will");
    cast_with(&mut g, c, |g| {
        assert_eq!(object_targets(g).len(), 2);
        at(b)
    });
    assert_eq!((pt(&g, a), pt(&g, b)), ((2, 2), (4, 4)));
    let c = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Battlefield));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(pt(&g, b), (2, 2));
}

#[test]
fn four_players_vampire_spawn() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Vampire Spawn");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
}

#[test]
fn druid_of_the_cowl_taps_for_green() {
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Druid of the Cowl");
    assert_eq!(taps_for(&mut g, d), vec![4]);
    let c = hand(&mut g, 0, "Birds of Paradise");
    cast_with(&mut g, c, first);
    assert!(zone(&g, c) == Zone::Battlefield && g.obj(d).tapped);
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Druid of the Cowl");
    g.objects[d.0 as usize].since_turn = g.turn;
    let c = hand(&mut g, 0, "Birds of Paradise");
    assert!(!can(&g, Action::Cast(c)), "summoning sick");
}

#[test]
fn ballyrush_banneret_discounts_soldiers() {
    let mut g = game2();
    leave_lands(&mut g, 0, 1); // one Plains
    let soldier = hand(&mut g, 0, "Cathar Commando");
    let banneret = hand(&mut g, 0, "Ballyrush Banneret");
    let other = hand(&mut g, 0, "Mind Stone");
    let all = [soldier, banneret, other];
    assert!(all.iter().all(|&c| !can(&g, Action::Cast(c))));
    let b = put(&mut g, 0, "Ballyrush Banneret");
    assert!(can(&g, Action::Cast(soldier)) && can(&g, Action::Cast(banneret)));
    assert!(!can(&g, Action::Cast(other)), "neither type");
    cast_with(&mut g, soldier, first);
    assert_eq!(zone(&g, soldier), Zone::Battlefield);
    assert!(!can(&g, Action::Cast(banneret)), "the {{W}} was paid");
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn crusader_of_odric_counts_your_creatures() {
    let mut g = game2();
    put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 0, "Crusader of Odric");
    assert_eq!(pt(&g, c), (1, 1), "itself");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, c), (2, 2));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, want(vec![at(b)]));
    assert_eq!(pt(&g, c), (1, 1));
}
