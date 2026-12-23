//! Push 4 core, lane want7: fourteen cards, each at two and four seats. Scripts in
//! src/scripts/w4_c_want7.rs, engine in bolt-core/src/game/w4c_want7.rs. Helpers copied from
//! w4_c_gaps3.rs.
#![allow(dead_code, clippy::nonminimal_bool)]

mod common;

use bolt_cards::set;
use bolt_core::game::s16::ObjectsCost;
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

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    can(g, Action::Cast(c))
}

fn tapped(g: &Game, c: ObjId) -> bool {
    g.obj(c).tapped
}

fn has(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn set_charge(g: &mut Game, c: ObjId, n: i32) {
    g.objects[c.0 as usize].kind_counters = n;
}

/// Taps every land but `but`, so only what's left can pay.
fn tap_lands(g: &mut Game, p: usize, but: &[ObjId]) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.def_of(x).types.land && !but.contains(&x) {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// The colors (WUBRG) and {C} that `land` can make for seat 0 now.
fn makes(g: &Game, land: ObjId) -> ([bool; 5], bool) {
    let mut out = ([false; 5], false);
    for (_, m) in g.mana_sources(0).into_iter().filter(|s| s.0 == land) {
        for (c, has) in out.0.iter_mut().zip(m.colors) {
            *c |= has;
        }
        out.1 |= m.colorless;
    }
    out
}

/// The Xs offered for ability `n` of `id`.
fn xs(g: &Game, id: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id: i, n: k, x, .. } if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// The objects ability `n` of `id` can be activated with.
fn withs(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, k, c) if (i, k) == (id, n) => Some(c),
            _ => None,
        })
        .collect()
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort();
    v
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_WANT7_SCRIPTED {
        supported(name);
    }
}

// ----- Adagia, Windswept Bastion -----

#[test]
fn adagia_enters_tapped_and_is_stationed_by_another_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let adagia = hand(&mut g, 0, "Adagia, Windswept Bastion");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Colossal Dreadmaw");
        act(&mut g, Action::PlayLand(adagia));
        assert!(tapped(&g, adagia), "{n} seats");
        assert_eq!(withs(&g, adagia, 0), vec![bears], "not {theirs:?}");
        act(&mut g, Action::ActivateWith(adagia, 0, bears));
        assert!(tapped(&g, bears));
        settle(&mut g);
        assert_eq!(g.obj(adagia).kind_counters, 2, "its power");
        assert!(!g.types_of(adagia).creature);
    }
}

#[test]
fn adagia_copies_your_artifact_or_enchantment_as_a_legend_at_twelve() {
    for n in [2, 4] {
        let mut g = multi(n);
        let adagia = put(&mut g, 0, "Adagia, Windswept Bastion");
        let stone = put(&mut g, 0, "Mind Stone");
        let anthem = put(&mut g, 0, "Glorious Anthem");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Mind Stone");
        set_charge(&mut g, adagia, 11);
        assert!(!can(&g, Action::Activate(adagia, 1)), "eleven counters");
        set_charge(&mut g, adagia, 12);
        act(&mut g, Action::Activate(adagia, 1));
        assert_eq!(
            sorted(object_targets(&g)),
            sorted(vec![stone, anthem]),
            "{n} seats"
        );
        act(&mut g, Action::Target(obj(stone)));
        settle(&mut g);
        let made = tokens(&g, 0, "Mind Stone");
        assert_eq!(made.len(), 1);
        assert!(g.types_of(made[0]).legendary && g.types_of(made[0]).artifact);
        assert!(!g.types_of(stone).legendary, "only the copy");
        assert_eq!(zone(&g, stone), Zone::Battlefield);
        assert!(tapped(&g, adagia));
    }
}

/// Adagia at twelve counters copies `aura`; the stack resolves up to the first question.
fn adagia_copies(g: &mut Game, aura: ObjId) {
    let adagia = put(g, 0, "Adagia, Windswept Bastion");
    set_charge(g, adagia, 12);
    act(g, Action::Activate(adagia, 1));
    act(g, Action::Target(obj(aura)));
    while !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn adagias_copy_of_an_aura_enchants_what_you_choose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Hydra's Growth");
        cast_with(&mut g, growth, pick(vec![obj(bears)]));
        adagia_copies(&mut g, growth);
        assert_eq!(g.pending, Pending::Decide(0), "{n} seats");
        assert_eq!(sorted(picks(&g)), sorted(vec![bears, theirs]));
        assert_eq!(g.legal_actions().len(), 2, "creatures only, and one of them");
        act(&mut g, Action::Pick(theirs));
        settle(&mut g);
        let copy = tokens(&g, 0, "Hydra's Growth")[0];
        assert_eq!(g.obj(copy).attached_to.map(|a| a.0), Some(theirs));
        assert_eq!(g.obj(growth).attached_to.map(|a| a.0), Some(bears));
        assert_eq!(g.obj(theirs).counters, 1, "its own enters trigger");
        assert_eq!(g.obj(bears).counters, 1);
    }
}

#[test]
fn adagias_two_copies_of_an_aura_are_attached_one_by_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Anointed Procession");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Hydra's Growth");
        cast_with(&mut g, growth, pick(vec![obj(bears)]));
        adagia_copies(&mut g, growth);
        act(&mut g, Action::Pick(theirs));
        assert_eq!(g.pending, Pending::Decide(0), "{n} seats: the second one");
        act(&mut g, Action::Pick(bears));
        // Both are legendary with one name: one of them stays (CR 704.5j).
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Hydra's Growth").len(), 1);
        let counters = g.obj(theirs).counters + g.obj(bears).counters;
        assert_eq!(counters, 3, "all three entered, one is gone since");
    }
}

#[test]
fn an_aura_with_nothing_to_enchant_isnt_copied() {
    for n in [2, 4] {
        let mut g = multi(n);
        // Its own host is gone, as if by an effect that hasn't let it go to the graveyard yet.
        let growth = put(&mut g, 0, "Hydra's Growth");
        adagia_copies(&mut g, growth);
        settle(&mut g);
        assert!(tokens(&g, 0, "Hydra's Growth").is_empty(), "{n} seats: CR 303.4g");
    }
}

#[test]
fn adagias_copy_of_a_curse_enchants_a_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        let hex = hand(&mut g, 0, "Maddening Hex");
        cast_with(&mut g, hex, pick(vec![Target::Player(1)]));
        assert_eq!(g.obj(hex).enchanted_player, Some(1));
        adagia_copies(&mut g, hex);
        let all: Vec<Action> = (0..n).map(Action::ChoosePlayer).collect();
        assert_eq!(g.legal_actions(), all, "{n} seats");
        act(&mut g, Action::ChoosePlayer(n - 1));
        settle(&mut g);
        let copy = tokens(&g, 0, "Maddening Hex")[0];
        assert_eq!(g.obj(copy).enchanted_player, Some(n - 1));
    }
}

#[test]
fn adagia_copies_only_as_a_sorcery() {
    let mut g = multi(4);
    let adagia = put(&mut g, 0, "Adagia, Windswept Bastion");
    put(&mut g, 0, "Mind Stone");
    set_charge(&mut g, adagia, 12);
    assert!(can(&g, Action::Activate(adagia, 1)));
    advance(&mut g, |g| {
        g.step == Step::Upkeep && g.active == 1 && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::Activate(adagia, 1)), "another player's turn");
}

// ----- Adaptive Automaton -----

#[test]
fn adaptive_automaton_is_the_chosen_type_and_leads_the_others() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Llanowar Elves");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Llanowar Elves");
        let automaton = hand(&mut g, 0, "Adaptive Automaton");
        let mut asked = false;
        cast_with(&mut g, automaton, |g| match &g.decision {
            Some(Decision::ChooseCreatureType { options, .. }) => {
                asked = true;
                let i = options.iter().position(|o| o == "Elf").expect("Elf is offered");
                Action::Mode(i as u8)
            }
            _ => first(g),
        });
        assert!(asked, "{n} seats");
        assert!(g.has_subtype(automaton, "Elf") && g.has_subtype(automaton, "Construct"));
        assert_eq!(
            (g.power(automaton), g.toughness(automaton)),
            (2, 2),
            "others only"
        );
        assert_eq!((g.power(mine), g.toughness(mine)), (2, 2));
        assert_eq!(g.power(bears), 2, "not an Elf");
        assert_eq!(g.power(theirs), 1, "not yours");
    }
}

#[test]
fn two_adaptive_automatons_of_one_type_lead_each_other() {
    let mut g = game2();
    let a = put(&mut g, 0, "Adaptive Automaton");
    let b = put(&mut g, 0, "Adaptive Automaton");
    for x in [a, b] {
        g.objects[x.0 as usize].chosen_type = Some("Elf".to_string());
    }
    assert_eq!((g.power(a), g.power(b)), (3, 3));
}

// ----- Dark Fortress -----

const C_ONLY: ([bool; 5], bool) = ([false; 5], true);
const C_B_R: ([bool; 5], bool) = ([false, false, true, true, false], true);

#[test]
fn dark_fortress_makes_colors_the_turn_it_enters_or_beside_a_basic() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 1, "Plains");
        let there = put(&mut g, 0, "Dark Fortress");
        assert_eq!(
            makes(&g, there),
            C_ONLY,
            "{n} seats: only an opponent has a basic land"
        );
        let new = hand(&mut g, 0, "Dark Fortress");
        act(&mut g, Action::PlayLand(new));
        assert_eq!(makes(&g, new), C_B_R, "it entered this turn");
        assert_eq!(makes(&g, there), C_ONLY, "the other didn't");
        put(&mut g, 0, "Darksteel Citadel");
        assert_eq!(makes(&g, there), C_ONLY, "a nonbasic land");
        put(&mut g, 0, "Plains");
        assert_eq!(makes(&g, there), C_B_R);
    }
}

#[test]
fn dark_fortress_loses_its_colors_after_the_turn_it_entered() {
    let mut g = game_with(2, 0);
    let new = hand(&mut g, 0, "Dark Fortress");
    act(&mut g, Action::PlayLand(new));
    turn_of(&mut g, 5, 0);
    assert_eq!(makes(&g, new), C_ONLY);
}

#[test]
fn dark_fortress_keeps_the_mana_other_cards_give_it() {
    for n in [2, 4] {
        for (card, colors) in [
            ("Urborg, Tomb of Yawgmoth", [false, false, true, false, false]),
            ("Yavimaya, Cradle of Growth", [false, false, false, false, true]),
            ("Prismatic Omen", [true; 5]),
            ("Dryad of the Ilysian Grove", [true; 5]),
            ("Chromatic Lantern", [true; 5]),
        ] {
            let mut g = game_with(n, 0);
            let there = put(&mut g, 0, "Dark Fortress");
            assert_eq!(makes(&g, there), C_ONLY);
            put(&mut g, 0, card);
            assert_eq!(makes(&g, there), (colors, true), "{card}, {n} seats");
        }
        // With its own colors as well.
        let mut g = game_with(n, 0);
        let there = put(&mut g, 0, "Dark Fortress");
        put(&mut g, 0, "Yavimaya, Cradle of Growth");
        put(&mut g, 0, "Plains");
        assert_eq!(makes(&g, there), ([false, false, true, true, true], true));
    }
}

#[test]
fn a_land_could_produce_dark_fortresss_colors_at_any_time() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Dark Fortress");
    let pool = put(&mut g, 0, "Reflecting Pool");
    assert_eq!(makes(&g, pool), C_B_R, "CR 106.7");
}

// ----- Fomori Vault -----

#[test]
fn fomori_vault_takes_one_of_the_top_x_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vault = put(&mut g, 0, "Fomori Vault");
        for _ in 0..3 {
            put(&mut g, 0, "Ornithopter");
        }
        put(&mut g, 1, "Ornithopter");
        assert!(withs(&g, vault, 0).is_empty(), "no card to discard");
        let (rest, chaff) = (hand(&mut g, 0, "Opt"), hand(&mut g, 0, "Shock"));
        let fourth = library(&mut g, 0, "Murder");
        let top: Vec<ObjId> = ["Opt", "Divination", "Shock"]
            .map(|c| library(&mut g, 0, c))
            .to_vec();
        assert_eq!(
            sorted(withs(&g, vault, 0)),
            sorted(vec![rest, chaff]),
            "you choose"
        );
        act(&mut g, Action::ActivateWith(vault, 0, chaff));
        assert_eq!(zone(&g, chaff), Zone::Graveyard, "a cost");
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.pending, Pending::Decide(0), "{n} seats");
        assert_eq!(sorted(picks(&g)), sorted(top.clone()));
        assert!(!can(&g, Action::No), "one of them is taken");
        act(&mut g, Action::Pick(top[1]));
        settle(&mut g);
        assert_eq!(zone(&g, top[1]), Zone::Hand);
        assert_eq!(g.players[0].library.last(), Some(&fourth));
        let bottom = g.players[0].library[..2].to_vec();
        assert_eq!(sorted(bottom), sorted(vec![top[0], top[2]]));
    }
}

#[test]
fn fomori_vault_looks_at_nothing_without_artifacts() {
    let mut g = game2();
    let vault = put(&mut g, 0, "Fomori Vault");
    let chaff = hand(&mut g, 0, "Shock");
    let size = g.players[0].library.len();
    act(&mut g, Action::ActivateWith(vault, 0, chaff));
    settle(&mut g);
    assert_eq!((g.players[0].library.len(), hand_len(&g, 0)), (size, 0));
}

// ----- Hydra's Growth -----

#[test]
fn hydras_growth_adds_a_counter_and_doubles_them_in_your_upkeep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Hydra's Growth");
        cast_with(&mut g, growth, pick(vec![obj(bears)]));
        assert_eq!(g.obj(bears).counters, 1, "{n} seats");
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(bears).counters, 1, "not its controller's upkeep");
        g.objects[bears.0 as usize].counters = 3;
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.obj(bears).counters, 6);
        assert_eq!(g.obj(mine).counters, 0);
    }
}

#[test]
fn hydras_growth_still_works_once_its_gone() {
    for n in [2, 4] {
        // It leaves with its enters trigger on the stack.
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Hydra's Growth");
        act(&mut g, Action::Cast(growth));
        act(&mut g, Action::Target(obj(bears)));
        while zone(&g, growth) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "its trigger");
        let gone = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(gone));
        run(&mut g, pick(vec![obj(growth)]));
        assert_eq!(zone(&g, growth), Zone::Graveyard);
        assert_eq!(g.obj(bears).counters, 1, "{n} seats: CR 608.2h");

        // The same with its upkeep trigger, and with the creature gone too.
        for dies in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let growth = hand(&mut g, 0, "Hydra's Growth");
            cast_with(&mut g, growth, pick(vec![obj(bears)]));
            g.objects[bears.0 as usize].counters = 3;
            advance(&mut g, |g| {
                (g.active, g.step, g.pending) == (0, Step::Upkeep, Pending::Priority(0))
                    && !g.items.is_empty()
            });
            let (spell, at) = if dies {
                ("Murder", bears)
            } else {
                ("Disenchant", growth)
            };
            let c = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(c));
            run(&mut g, pick(vec![obj(at)]));
            assert_eq!(zone(&g, growth), Zone::Graveyard);
            assert_eq!(g.obj(bears).counters, if dies { 0 } else { 6 }, "{n} seats");
        }
    }
}

// ----- Iron Spider, Stark Upgrade -----

#[test]
fn iron_spider_grows_artifact_creatures_and_vehicles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let spider = put(&mut g, 0, "Iron Spider, Stark Upgrade");
        let copter = put(&mut g, 0, "Smuggler's Copter");
        let orni = put(&mut g, 0, "Ornithopter");
        let others = [
            put(&mut g, 0, "Mind Stone"),
            put(&mut g, 0, "Grizzly Bears"),
            put(&mut g, 1, "Ornithopter"),
        ];
        act(&mut g, Action::Activate(spider, 0));
        settle(&mut g);
        for x in [spider, copter, orni] {
            assert_eq!(g.obj(x).counters, 1, "{n} seats: {}", g.def_of(x).name);
        }
        for x in others {
            assert_eq!(g.obj(x).counters, 0, "{}", g.def_of(x).name);
        }
    }
}

#[test]
fn iron_spider_takes_the_counters_you_pick() {
    for n in [2, 4] {
        let mut g = multi(n);
        let spider = put(&mut g, 0, "Iron Spider, Stark Upgrade");
        let copter = put(&mut g, 0, "Smuggler's Copter");
        let orni = put(&mut g, 0, "Ornithopter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Ornithopter");
        for x in [bears, theirs] {
            g.objects[x.0 as usize].counters = 4; // not an artifact; not yours
        }
        g.objects[copter.0 as usize].counters = 1;
        assert!(withs(&g, spider, 1).is_empty(), "one counter isn't two");
        g.objects[orni.0 as usize].counters = 2;
        assert_eq!(
            sorted(withs(&g, spider, 1)),
            sorted(vec![copter, orni]),
            "{n} seats"
        );
        // Not paid after all: nothing happened.
        act(&mut g, Action::ActivateWith(spider, 1, orni));
        assert_eq!(
            sorted(picks(&g)),
            sorted(vec![copter, orni]),
            "it has a second one"
        );
        act(&mut g, Action::No);
        assert_eq!((g.obj(copter).counters, g.obj(orni).counters), (1, 2));
        assert_eq!(tapped_lands(&g, 0), 0);
        // One off each.
        act(&mut g, Action::ActivateWith(spider, 1, copter));
        assert_eq!(picks(&g), vec![orni], "the Copter's only one is taken");
        act(&mut g, Action::Pick(orni));
        assert_eq!((g.obj(copter).counters, g.obj(orni).counters), (0, 1));
        assert_eq!((g.obj(bears).counters, g.obj(theirs).counters), (4, 4));
        assert_eq!(tapped_lands(&g, 0), 2);
        assert_eq!(zone(&g, copter), Zone::Battlefield);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), 1);
    }
}

#[test]
fn iron_spider_takes_both_counters_from_one_artifact() {
    let mut g = game2();
    let spider = put(&mut g, 0, "Iron Spider, Stark Upgrade");
    g.objects[spider.0 as usize].counters = 2;
    act(&mut g, Action::ActivateWith(spider, 1, spider));
    act(&mut g, Action::Pick(spider));
    settle(&mut g);
    assert_eq!((g.obj(spider).counters, hand_len(&g, 0)), (0, 1));
    assert!(!tapped(&g, spider));
}

// ----- Kid Loki -----

#[test]
fn kid_loki_grows_with_the_second_card_and_has_hexproof_that_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let loki = put(&mut g, 0, "Kid Loki");
        assert!(!has(&g, loki, Keywords::HEXPROOF));
        let cards = hand(&mut g, 0, "Divination"); // the second and third of the turn
        cast_with(&mut g, cards, first);
        assert_eq!(g.obj(loki).counters, 1, "{n} seats");
        assert!(has(&g, loki, Keywords::HEXPROOF));
        turn_of(&mut g, 4, 1);
        assert!(!has(&g, loki, Keywords::HEXPROOF), "another turn");
    }
}

#[test]
fn kid_loki_covers_only_the_creatures_you_control() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kid Loki");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let man = hand(&mut g, 0, "Mutagen Man, Living Ooze");
        act(&mut g, Action::CastX(man, 2));
        settle(&mut g);
        let made = tokens(&g, 0, "Mutagen");
        assert_eq!(made.len(), 2);
        for (t, on) in made.into_iter().zip([mine, theirs]) {
            act(&mut g, Action::Activate(t, 0));
            act(&mut g, Action::Target(obj(on)));
            settle(&mut g);
            assert_eq!(g.obj(on).counters, 1);
        }
        assert!(has(&g, mine, Keywords::HEXPROOF), "{n} seats");
        assert!(
            !has(&g, theirs, Keywords::HEXPROOF),
            "you put it, but it isn't yours"
        );
        assert!(!has(&g, man, Keywords::HEXPROOF), "no counter");
    }
}

#[test]
fn kid_loki_sees_counters_put_before_it_came() {
    for n in [2, 4] {
        let mut g = multi(n);
        let loki = hand(&mut g, 0, "Kid Loki");
        put(&mut g, 1, "Kid Loki"); // for its controller's creatures only
        let mine = put(&mut g, 0, "Ornithopter");
        let plain = put(&mut g, 0, "Llanowar Elves");
        let spider = put(&mut g, 0, "Iron Spider, Stark Upgrade");
        act(&mut g, Action::Activate(spider, 0));
        settle(&mut g);
        assert!(!has(&g, mine, Keywords::HEXPROOF));
        cast_with(&mut g, loki, first);
        assert!(has(&g, mine, Keywords::HEXPROOF), "{n} seats");
        assert!(has(&g, spider, Keywords::HEXPROOF));
        assert!(!has(&g, plain, Keywords::HEXPROOF), "no counter");
        assert!(!has(&g, loki, Keywords::HEXPROOF));
    }
}

#[test]
fn counters_an_opponent_put_on_it_dont_count_for_kid_loki() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kid Loki");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let man = hand(&mut g, 1, "Mutagen Man, Living Ooze");
        turn_of(&mut g, 4, 1);
        act(&mut g, Action::CastX(man, 1));
        settle(&mut g);
        let token = tokens(&g, 1, "Mutagen")[0];
        act(&mut g, Action::Activate(token, 0));
        act(&mut g, Action::Target(obj(mine)));
        settle(&mut g);
        assert_eq!(g.obj(mine).counters, 1, "{n} seats");
        assert!(!has(&g, mine, Keywords::HEXPROOF));
    }
}

// ----- Mutagen Man, Living Ooze -----

#[test]
fn mutagen_man_makes_x_tokens_whose_abilities_cost_one_less() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let stone = put(&mut g, 0, "Mind Stone");
        let man = hand(&mut g, 0, "Mutagen Man, Living Ooze");
        act(&mut g, Action::CastX(man, 3));
        settle(&mut g);
        let made = tokens(&g, 0, "Mutagen");
        assert_eq!(made.len(), 3, "{n} seats");
        tap_lands(&mut g, 0, &[]);
        assert!(!can(&g, Action::Activate(stone, 0)), "not a token");
        g.objects[stone.0 as usize].tapped = true;
        assert!(can(&g, Action::Activate(made[0], 0)), "{{1}} less");
        act(&mut g, Action::Activate(made[0], 0));
        act(&mut g, Action::Target(obj(bears)));
        settle(&mut g);
        assert_eq!(g.obj(bears).counters, 1);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 2, "sacrificed");
        murder_from(&mut g, man);
        assert!(
            !can(&g, Action::Activate(made[1], 0)),
            "without it they cost {{1}}"
        );
    }
}

/// `c` leaves the battlefield by a Murder paid for with fresh lands, all tapped again.
fn murder_from(g: &mut Game, c: ObjId) {
    let lands: Vec<ObjId> = (0..3).map(|_| put(g, 0, "Swamp")).collect();
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(vec![obj(c)]));
    assert_eq!(zone(g, c), Zone::Graveyard);
    assert!(lands.iter().all(|&l| tapped(g, l)));
}

#[test]
fn mutagen_man_remembers_x_once_its_gone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let man = hand(&mut g, 0, "Mutagen Man, Living Ooze");
        act(&mut g, Action::CastX(man, 2));
        while zone(&g, man) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1, "its trigger");
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        run(&mut g, pick(vec![obj(man)]));
        assert_eq!(zone(&g, man), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 2, "{n} seats");
    }
}

/// Casts `card` with X = `x` and copies the spell with Lithoform Engine, then resolves everything.
fn cast_and_copy(g: &mut Game, card: ObjId, x: u8) {
    let engine = put(g, 0, "Lithoform Engine");
    act(g, Action::CastX(card, x));
    act(g, Action::Activate(engine, 2));
    act(g, Action::Target(obj(card)));
    settle(g);
}

#[test]
fn a_copy_of_mutagen_mans_spell_has_its_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let man = hand(&mut g, 0, "Mutagen Man, Living Ooze");
        cast_and_copy(&mut g, man, 2);
        // Two for the copy, two for the card; one of the legends is gone (CR 704.5j).
        assert_eq!(tokens(&g, 0, "Mutagen").len(), 4, "{n} seats");
        assert_eq!(named(&g, 0, "Mutagen Man, Living Ooze").len(), 1);
    }
}

#[test]
fn a_copy_of_a_creature_spell_enters_with_its_x_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let one = hand(&mut g, 0, "Endless One");
        cast_and_copy(&mut g, one, 3);
        let copy = tokens(&g, 0, "Endless One");
        assert_eq!(copy.len(), 1, "{n} seats: it didn't die as a 0/0");
        assert_eq!((g.obj(copy[0]).counters, g.obj(one).counters), (3, 3));
    }
}

#[test]
fn reflections_of_littjaras_copy_has_the_spells_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mirror = put(&mut g, 0, "Reflections of Littjara");
        g.objects[mirror.0 as usize].chosen_type = Some("Eldrazi".to_string());
        let one = hand(&mut g, 0, "Endless One");
        act(&mut g, Action::CastX(one, 2));
        settle(&mut g);
        let copy = tokens(&g, 0, "Endless One");
        assert_eq!(copy.len(), 1, "{n} seats");
        assert_eq!((g.obj(copy[0]).counters, g.obj(one).counters), (2, 2));
    }
}

// ----- Power Depot -----

#[test]
fn power_depots_colors_pay_only_for_artifacts() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let depot = hand(&mut g, 0, "Power Depot");
        let opt = hand(&mut g, 0, "Opt");
        let sentinel = hand(&mut g, 0, "Esper Sentinel");
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::PlayLand(depot));
        assert!(tapped(&g, depot), "{n} seats");
        assert_eq!(g.obj(depot).counters, 1, "modular 1");
        assert!(g.types_of(depot).artifact && !g.types_of(depot).creature);
        g.objects[depot.0 as usize].tapped = false;
        assert!(!castable(&g, opt), "{{U}} for a nonartifact spell");
        assert!(castable(&g, ring) && castable(&g, sentinel));
        cast_with(&mut g, sentinel, first);
        assert_eq!(zone(&g, sentinel), Zone::Battlefield);
        assert!(tapped(&g, depot));
    }
}

#[test]
fn power_depots_colors_pay_for_abilities_of_artifacts() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Power Depot");
        let spitter = put(&mut g, 0, "Chitterspitter");
        let whelp = put(&mut g, 0, "Furnace Whelp");
        assert!(
            !can(&g, Action::Activate(whelp, 0)),
            "{n} seats: not an artifact's"
        );
        act(&mut g, Action::Activate(spitter, 0));
        settle(&mut g);
        assert_eq!(
            tokens(&g, 0, "Squirrel").len(),
            1,
            "{{G}} for an artifact's ability"
        );
        assert!(!can(&g, Action::Activate(whelp, 0)));
        put(&mut g, 0, "Mountain");
        assert!(can(&g, Action::Activate(whelp, 0)), "with real {{R}}");
    }
}

#[test]
fn power_depot_passes_its_counters_on() {
    for n in [2, 4] {
        for take in [true, false] {
            let mut g = multi(n);
            let depot = hand(&mut g, 0, "Power Depot");
            act(&mut g, Action::PlayLand(depot));
            g.objects[depot.0 as usize].counters = 3;
            let ravager = put(&mut g, 0, "Arcbound Ravager");
            let orni = put(&mut g, 1, "Ornithopter");
            put(&mut g, 0, "Grizzly Bears");
            let before = g.obj(ravager).counters;
            act(&mut g, Action::ActivateWith(ravager, 0, depot));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                if g.pending == Pending::ChooseTarget(0) {
                    offered = object_targets(g);
                    return Action::Target(obj(orni));
                }
                if take {
                    yes_or_first(g)
                } else {
                    no_or_first(g)
                }
            });
            assert_eq!(zone(&g, depot), Zone::Graveyard);
            assert_eq!(
                sorted(offered),
                sorted(vec![ravager, orni]),
                "{n} seats: artifact creatures"
            );
            assert_eq!(g.obj(orni).counters, if take { 3 } else { 0 });
            assert_eq!(g.obj(ravager).counters, before + 1);
        }
    }
}

// ----- PuPu UFO -----

#[test]
fn pupu_ufo_may_put_a_land_from_hand() {
    for n in [2, 4] {
        for take in [true, false] {
            let mut g = multi(n);
            let ufo = put(&mut g, 0, "PuPu UFO");
            let city = hand(&mut g, 0, "Capital City");
            hand(&mut g, 0, "Opt");
            act(&mut g, Action::Activate(ufo, 0));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                offered = g.legal_actions();
                if take {
                    Action::Pick(city)
                } else {
                    Action::No
                }
            });
            assert_eq!(offered.len(), 2, "the land, or no: {offered:?}");
            let there = zone(&g, city) == Zone::Battlefield;
            assert_eq!(there, take, "{n} seats");
        }
    }
}

#[test]
fn pupu_ufos_base_power_is_your_towns_until_end_of_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ufo = put(&mut g, 0, "PuPu UFO");
        for _ in 0..3 {
            put(&mut g, 0, "Capital City");
        }
        put(&mut g, 1, "Capital City");
        g.objects[ufo.0 as usize].counters = 1;
        act(&mut g, Action::Activate(ufo, 1));
        settle(&mut g);
        assert_eq!((g.power(ufo), g.toughness(ufo)), (4, 5), "{n} seats: base 3/4");
        put(&mut g, 0, "Capital City");
        assert_eq!(g.power(ufo), 4, "counted as it resolved (CR 608.2h)");
        turn_of(&mut g, 4, 1);
        assert_eq!((g.power(ufo), g.toughness(ufo)), (1, 5));
    }
}

// ----- Resonating Lute -----

#[test]
fn resonating_lutes_lands_make_two_for_instants_and_sorceries() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Resonating Lute");
        let plains = put(&mut g, 0, "Plains");
        let growth = hand(&mut g, 0, "Giant Growth");
        let more = hand(&mut g, 0, "Giant Growth");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        assert!(!castable(&g, growth), "{{W}} only so far");
        act(&mut g, Action::Activate(plains, 0));
        assert_eq!(
            g.pending,
            Pending::Decide(0),
            "{n} seats: a mana ability, no stack"
        );
        assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
        act(&mut g, Action::Mode(4));
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(tapped(&g, plains) && g.items.is_empty());
        assert!(!castable(&g, elves), "a creature spell");
        cast_with(&mut g, growth, |g| {
            g.legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Target(_)))
                .unwrap_or_else(|| first(g))
        });
        assert_eq!(zone(&g, growth), Zone::Graveyard);
        assert!(castable(&g, more), "the second {{G}}");
    }
}

#[test]
fn an_opponents_lands_dont_have_your_lutes_ability() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Resonating Lute");
        let theirs = put(&mut g, 1, "Plains");
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1), "{n} seats");
        assert!(!can(&g, Action::Activate(theirs, 0)), "not yours");
        put(&mut g, 1, "Resonating Lute");
        assert!(can(&g, Action::Activate(theirs, 0)), "with their own Lute");
    }
}

#[test]
fn resonating_lutes_two_mana_are_one_color() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Resonating Lute");
    let plains = put(&mut g, 0, "Plains");
    put(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(plains, 0));
    act(&mut g, Action::Mode(3));
    assert!(castable(&g, bolt) && !castable(&g, growth), "{{R}}{{R}}");
}

#[test]
fn resonating_lute_draws_with_seven_cards_in_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lute = put(&mut g, 0, "Resonating Lute");
        for _ in 0..6 {
            hand(&mut g, 0, "Opt");
        }
        assert!(!can(&g, Action::Activate(lute, 0)), "six");
        hand(&mut g, 0, "Opt");
        act(&mut g, Action::Activate(lute, 0));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), 8, "{n} seats");
        assert!(tapped(&g, lute));
    }
}

#[test]
fn a_land_could_produce_the_lutes_colors() {
    let mut g = game_with(2, 0);
    put(&mut g, 1, "Resonating Lute");
    put(&mut g, 1, "Plains");
    let orchard = put(&mut g, 0, "Exotic Orchard");
    assert_eq!(makes(&g, orchard).0, [true; 5], "CR 106.7");
}

// ----- Season of Growth -----

#[test]
fn season_of_growth_scries_for_your_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Season of Growth");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let theirs = hand(&mut g, 1, "Grizzly Bears");
        let mut scries = 0;
        cast_with(&mut g, bears, |g| {
            scries += matches!(g.decision, Some(Decision::Scry { .. })) as u32;
            first(g)
        });
        assert_eq!(scries, 1, "{n} seats");
        turn_of(&mut g, 4, 1);
        cast_with(&mut g, theirs, |g| panic!("asked {:?}", g.decision));
        assert_eq!(zone(&g, theirs), Zone::Battlefield);
    }
}

#[test]
fn season_of_growth_draws_for_spells_on_your_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Season of Growth");
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let theirs = put(&mut g, 1, "Colossal Dreadmaw");
        for (spell, on, drawn) in [
            ("Giant Growth", mine, 1),
            ("Giant Growth", theirs, 0),
            ("Rancor", mine, 1),
            ("Lightning Bolt", mine, 1),
        ] {
            let before = hand_len(&g, 0);
            let c = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(c));
            act(&mut g, Action::Target(obj(on)));
            assert_eq!(g.items.len(), 1 + drawn, "{n} seats: {spell}, above the spell");
            settle(&mut g);
            assert_eq!(hand_len(&g, 0), before + drawn, "{spell}");
        }
        // An opponent's spell isn't yours.
        let growth = hand(&mut g, 1, "Giant Growth");
        let before = hand_len(&g, 0);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, growth, pick(vec![obj(mine)]));
        assert_eq!(hand_len(&g, 0), before);
    }
}

// ----- Secluded Starforge -----

#[test]
fn secluded_starforge_taps_the_artifacts_you_pick() {
    for n in [2, 4] {
        let mut g = multi(n);
        let forge = put(&mut g, 0, "Secluded Starforge");
        let a = put(&mut g, 0, "Ornithopter");
        let b = put(&mut g, 0, "Memnite");
        let c = put(&mut g, 0, "Smuggler's Copter");
        let used = put(&mut g, 0, "Ornithopter");
        g.objects[used.0 as usize].tapped = true;
        put(&mut g, 1, "Ornithopter");
        let bears = put(&mut g, 1, "Grizzly Bears");
        assert_eq!(xs(&g, forge, 0), vec![0, 1, 2, 3], "{n} seats");
        let two = Action::ActivateX {
            id: forge,
            n: 0,
            victim: None,
            x: 2,
        };
        // Not paid after all: nothing happened.
        act(&mut g, two);
        assert!(matches!(
            g.decision,
            Some(Decision::PayWithObjects {
                cost: ObjectsCost::W4cTapXArtifacts(0, 2),
                ..
            })
        ));
        assert_eq!(sorted(picks(&g)), sorted(vec![a, b, c]));
        act(&mut g, Action::Pick(a));
        act(&mut g, Action::No);
        assert!(!tapped(&g, a) && !tapped(&g, forge));
        act(&mut g, two);
        act(&mut g, Action::Pick(c));
        assert_eq!(sorted(picks(&g)), sorted(vec![a, b]));
        act(&mut g, Action::Pick(a));
        act(&mut g, Action::Target(obj(bears)));
        assert!(tapped(&g, a) && tapped(&g, c) && !tapped(&g, b) && tapped(&g, forge));
        assert_eq!(tapped_lands(&g, 0), 3, "{{2}}, and itself");
        settle(&mut g);
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 2));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.power(bears), 2, "until end of turn");
        assert!(xs(&g, forge, 0).is_empty());
    }
}

#[test]
fn secluded_starforge_keeps_the_artifact_its_mana_needs() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let forge = put(&mut g, 0, "Secluded Starforge");
        let ring = put(&mut g, 0, "Sol Ring");
        let orni = put(&mut g, 0, "Ornithopter");
        assert_eq!(xs(&g, forge, 0), vec![0, 1], "{n} seats: Sol Ring pays the {{2}}");
        act(
            &mut g,
            Action::ActivateX {
                id: forge,
                n: 0,
                victim: None,
                x: 1,
            },
        );
        assert_eq!(picks(&g), vec![orni]);
        act(&mut g, Action::Pick(orni));
        act(&mut g, Action::Target(obj(orni)));
        assert!(tapped(&g, ring) && tapped(&g, orni));
        settle(&mut g);
        assert_eq!(g.power(orni), 1);
    }
}

#[test]
fn secluded_starforge_makes_a_robot() {
    for n in [2, 4] {
        let mut g = multi(n);
        let forge = put(&mut g, 0, "Secluded Starforge");
        act(&mut g, Action::Activate(forge, 1));
        settle(&mut g);
        let made = tokens(&g, 0, "Robot");
        assert_eq!(made.len(), 1, "{n} seats");
        let t = g.types_of(made[0]);
        assert!(t.artifact && t.creature);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
    }
}

// ----- The Seriema -----

#[test]
fn the_seriema_finds_a_legendary_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let loki = library(&mut g, 0, "Kid Loki");
        let bears = library(&mut g, 0, "Grizzly Bears");
        library(&mut g, 0, "Opt");
        let seriema = hand(&mut g, 0, "The Seriema");
        let mut offered = Vec::new();
        cast_with(&mut g, seriema, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(loki)) {
                offered = l;
                return Action::Pick(loki);
            }
            first(g)
        });
        assert_eq!(zone(&g, loki), Zone::Hand, "{n} seats");
        assert!(!offered.contains(&Action::Pick(bears)));
        assert!(!g.types_of(seriema).creature);
    }
}

#[test]
fn the_seriema_flies_and_guards_tapped_legends_at_seven() {
    for n in [2, 4] {
        let mut g = multi(n);
        let seriema = put(&mut g, 0, "The Seriema");
        let loki = put(&mut g, 0, "Kid Loki");
        let spider = put(&mut g, 0, "Iron Spider, Stark Upgrade");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Kid Loki");
        for x in [loki, bears, theirs, seriema] {
            g.objects[x.0 as usize].tapped = true;
        }
        set_charge(&mut g, seriema, 5);
        assert!(!has(&g, loki, Keywords::INDESTRUCTIBLE), "{n} seats: five");
        assert_eq!(withs(&g, seriema, 0), vec![spider], "untapped creatures");
        act(&mut g, Action::ActivateWith(seriema, 0, spider));
        settle(&mut g);
        assert_eq!(g.obj(seriema).kind_counters, 7);
        assert!(g.types_of(seriema).creature && has(&g, seriema, Keywords::FLYING));
        assert_eq!((g.power(seriema), g.toughness(seriema)), (5, 5));
        for x in [loki, spider] {
            assert!(has(&g, x, Keywords::INDESTRUCTIBLE), "{}", g.def_of(x).name);
        }
        for x in [seriema, bears, theirs] {
            assert!(!has(&g, x, Keywords::INDESTRUCTIBLE), "{}", g.def_of(x).name);
        }
        g.objects[loki.0 as usize].tapped = false;
        assert!(!has(&g, loki, Keywords::INDESTRUCTIBLE), "untapped");
    }
}
