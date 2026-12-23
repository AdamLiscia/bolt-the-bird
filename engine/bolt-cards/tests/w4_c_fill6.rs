//! Cards push 4, core lane fill6: six deck cards on other lanes' pieces.
//! Scripts in src/scripts/w4_c_fill6.rs; the engine piece is bolt-core/src/game/w4c_fill6.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Outcome, MAX_SEATS};
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

fn ob(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

/// Gives these answers in order, each as soon as it's legal; the first legal one meanwhile.
fn seq(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want: std::collections::VecDeque<Action> = want.into();
    move |g: &Game| {
        let l = g.legal_actions();
        match want.front() {
            Some(a) if l.contains(a) => want.pop_front().unwrap(),
            _ => l[0],
        }
    }
}

/// Activates ability `n` of `id`, naming `first` if the cost has objects, answers, and resolves it.
fn use_ability(g: &mut Game, id: ObjId, n: usize, first: Option<ObjId>, answers: Vec<Action>) {
    act(
        g,
        match first {
            Some(x) => Action::ActivateWith(id, n, x),
            None => Action::Activate(id, n),
        },
    );
    run(g, seq(answers));
}

/// What's offered to pay the first part of ability `n` of `id`.
fn offered(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, k, x) if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn at(g: &Game, id: ObjId) -> Zone {
    ob(g, id).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Seat 0 attacks seat `q` with these creatures; stops with the attack triggers waiting.
fn attack(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        act(
            g,
            if g.n_players() > 2 {
                Action::AttackPlayer(a, q)
            } else {
                Action::Attack(a)
            },
        );
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0 with priority on someone else's turn.
fn others_turn(g: &mut Game) {
    advance(g, |g| g.active != 0 && g.pending == Pending::Priority(0));
}

/// The Xs ability `n` of `id` can be activated with now.
fn xs(g: &Game, id: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id: i, n: k, x, .. } if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// Activates ability `n` of `id` with this X; what the cost takes is asked next.
fn start_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let victim = None;
    act(g, Action::ActivateX { id, n, victim, x });
}

/// The objects offered by the question being asked.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_by_key(|x| x.0);
    v
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

const SEAT2: Action = Action::Target(Target::Player(2));

const SEATS: [usize; 2] = [2, 4];

/// The opponent furthest round the table: seat 2 of four.
fn far(n: usize) -> usize {
    n / 2
}

/// Leaves seat 0 exactly these lands untapped.
fn leave(g: &mut Game, want: &[(&str, usize)]) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).types.land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    for &(name, n) in want {
        let mut left = n;
        for &x in &lands {
            if left > 0 && g.def_of(x).name == name {
                g.objects[x.0 as usize].tapped = false;
                left -= 1;
            }
        }
        assert_eq!(left, 0, "{name}");
    }
}

fn lands_untapped(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.def_of(x).types.land && !ob(g, x).tapped)
        .count()
}

/// A token of this name on `p`'s battlefield, there since before this turn.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let defs = &set("CMD").unwrap().defs;
    let def = defs.iter().position(|d| d.token && d.name == name);
    let id = g.add_card(p, def.expect("a token"), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn tapped(g: &Game, id: ObjId) -> bool {
    ob(g, id).tapped
}

/// Picks the first object offered for as long as objects are asked for.
fn pick_all(g: &mut Game) -> usize {
    let mut n = 0;
    while matches!(g.pending, Pending::Decide(_)) {
        let Some(x) = picks(g).first().copied() else {
            break;
        };
        act(g, Action::Pick(x));
        n += 1;
        assert!(n < 100);
    }
    n
}

#[test]
fn every_lane_w4_c_fill6_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FILL6_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_FILL6_SCRIPTED.len(), 6);
}

// ---- Thopter Foundry ----

#[test]
fn thopter_foundry_sacrifices_a_nontoken_artifact_for_a_thopter_and_a_life() {
    for n in SEATS {
        let mut g = multi(n);
        let foundry = put(&mut g, 0, "Thopter Foundry");
        let chalice = put(&mut g, 0, "Everflowing Chalice");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let token = put_token(&mut g, 0, "Blood");
        let theirs = put(&mut g, far(n), "Sol Ring");
        let offer = offered(&g, foundry, 0);
        assert_eq!(
            sorted(offer.clone()),
            sorted(vec![foundry, chalice]),
            "itself too; {bears:?} {token:?} {theirs:?}"
        );
        let mut others = life(&g);
        use_ability(&mut g, foundry, 0, Some(chalice), vec![]);
        others[0] += 1;
        assert_eq!(life(&g), others);
        assert_eq!(at(&g, chalice), Zone::Graveyard);
        let made = tokens(&g, 0, "Thopter");
        assert_eq!(made.len(), 1);
        let t = made[0];
        assert_eq!(pt(&g, t), (1, 1));
        assert!(g.keywords(t).has(Keywords::FLYING));
        assert!(g.def_of(t).types.artifact && g.def_of(t).types.creature);
        assert_eq!(g.def_of(t).colors, [false, true, false, false, false], "blue");
        assert_eq!(offered(&g, foundry, 0), vec![foundry], "the Thopter is a token");
        // The Foundry pays for its own ability.
        use_ability(&mut g, foundry, 0, Some(foundry), vec![]);
        assert_eq!(tokens(&g, 0, "Thopter").len(), 2);
        assert_eq!(at(&g, foundry), Zone::Graveyard);
    }
}

#[test]
fn an_artifact_makes_the_mana_and_is_then_sacrificed_to_thopter_foundry() {
    let mut g = game2();
    let foundry = put(&mut g, 0, "Thopter Foundry");
    leave(&mut g, &[]);
    assert!(offered(&g, foundry, 0).is_empty(), "no {{1}}");
    let ring = put(&mut g, 0, "Sol Ring");
    assert_eq!(sorted(offered(&g, foundry, 0)), sorted(vec![foundry, ring]));
    use_ability(&mut g, foundry, 0, Some(ring), vec![]);
    assert_eq!(at(&g, ring), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
}

// ---- Halo Fountain ----

#[test]
fn halo_fountain_untaps_a_creature_for_a_citizen() {
    for n in SEATS {
        let mut g = multi(n);
        let halo = put(&mut g, 0, "Halo Fountain");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        tap(&mut g, theirs);
        assert!(offered(&g, halo, 0).is_empty(), "none of yours is tapped");
        tap(&mut g, bears);
        assert_eq!(offered(&g, halo, 0), vec![bears]);
        assert!(offered(&g, halo, 1).is_empty(), "two, for a card");
        let before = lands_untapped(&g);
        use_ability(&mut g, halo, 0, Some(bears), vec![]);
        assert_eq!(before - lands_untapped(&g), 1);
        assert!(!tapped(&g, bears) && tapped(&g, halo) && !tapped(&g, lions));
        let made = tokens(&g, 0, "Citizen");
        assert_eq!(made.len(), 1);
        assert_eq!(pt(&g, made[0]), (1, 1));
        assert_eq!(g.def_of(made[0]).colors, [true, false, false, false, true]);
    }
}

#[test]
fn halo_fountain_untaps_two_creatures_for_a_card() {
    for n in SEATS {
        let mut g = multi(n);
        let halo = put(&mut g, 0, "Halo Fountain");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let third = put(&mut g, 0, "Grizzly Bears");
        for x in [bears, lions, third] {
            tap(&mut g, x);
        }
        let cards = hand_len(&g, 0);
        act(&mut g, Action::ActivateWith(halo, 1, bears));
        assert_eq!(sorted(picks(&g)), sorted(vec![lions, third]), "another one");
        act(&mut g, Action::Pick(third));
        assert!(!tapped(&g, bears) && !tapped(&g, third) && tapped(&g, lions));
        assert_eq!(hand_len(&g, 0), cards, "on the stack");
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 1);
    }
}

#[test]
fn halo_fountain_wins_with_fifteen_tapped_creatures() {
    for n in SEATS {
        let mut g = multi(n);
        let halo = put(&mut g, 0, "Halo Fountain");
        let mut creatures = Vec::new();
        for _ in 0..14 {
            let x = put(&mut g, 0, "Grizzly Bears");
            tap(&mut g, x);
            creatures.push(x);
        }
        assert!(offered(&g, halo, 2).is_empty(), "fourteen");
        let last = put(&mut g, 0, "Savannah Lions");
        assert!(offered(&g, halo, 2).is_empty(), "the fifteenth isn't tapped");
        tap(&mut g, last);
        let mut h = g.clone();
        leave(&mut h, &[("Plains", 4), ("Island", 5)]);
        assert!(offered(&h, halo, 2).is_empty(), "{{W}}{{W}}{{W}}{{W}}{{W}}");
        act(&mut g, Action::ActivateWith(halo, 2, last));
        assert_eq!(pick_all(&mut g), 14);
        assert!(creatures.iter().all(|&x| !tapped(&g, x)));
        assert!(!g.is_over());
        while !g.is_over() {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.result, Some(Outcome::Winner(0)));
    }
}

#[test]
fn a_creature_tapped_for_mana_first_can_be_untapped_by_halo_fountain() {
    // CR 602.2b, 601.2g: mana abilities come before the costs are paid.
    for n in SEATS {
        let mut g = multi(n);
        let pilgrim = put(&mut g, 0, "Avacyn's Pilgrim");
        leave(&mut g, &[]);
        let tap_it = Action::TapForMana(pilgrim, 0);
        assert!(!can(&g, tap_it), "no use for it by hand without the Fountain");
        let halo = put(&mut g, 0, "Halo Fountain");
        assert!(offered(&g, halo, 0).is_empty(), "no tapped creature yet");
        act(&mut g, tap_it);
        assert_eq!(offered(&g, halo, 0), vec![pilgrim]);
        use_ability(&mut g, halo, 0, Some(pilgrim), vec![]);
        assert!(!tapped(&g, pilgrim));
        assert_eq!(tokens(&g, 0, "Citizen").len(), 1);
    }
}

// ---- Metalwork Colossus ----

#[test]
fn metalwork_colossus_costs_less_for_the_mana_value_of_noncreature_artifacts() {
    for n in SEATS {
        let mut g = multi(n);
        let colossus = hand(&mut g, 0, "Metalwork Colossus");
        let exactly = |g: &Game, k: usize| {
            let lands = [
                ("Plains", k.min(5)),
                ("Island", k.saturating_sub(5).min(5)),
                ("Swamp", k.saturating_sub(10)),
            ];
            let mut h = g.clone();
            leave(&mut h, &lands);
            assert!(can(&h, Action::Cast(colossus)), "castable for {k}");
            if k > 0 {
                let mut less = lands;
                let last = less.iter().rposition(|e| e.1 > 0).unwrap();
                less[last].1 -= 1;
                leave(&mut h, &less);
                assert!(!can(&h, Action::Cast(colossus)), "not for {}", k - 1);
            }
        };
        exactly(&g, 11);
        // Not a creature, another player's artifact, an enchantment or a card elsewhere; a token's is 0.
        put(&mut g, 0, "Arcbound Ravager");
        put(&mut g, far(n), "Thopter Foundry");
        put(&mut g, 0, "Rhystic Study");
        graveyard(&mut g, 0, "Thopter Foundry");
        put_token(&mut g, 0, "Blood");
        exactly(&g, 11);
        put(&mut g, 0, "Thopter Foundry"); // 2, the hybrid pip counts for 1
        exactly(&g, 9);
        put(&mut g, 0, "Halo Fountain"); // 3
        put(&mut g, 0, "Aether Vial"); // 1
        exactly(&g, 5);
        for _ in 0..3 {
            put(&mut g, 0, "Halo Fountain");
        }
        exactly(&g, 0);
        cast_with(&mut g, colossus, first);
        assert_eq!(at(&g, colossus), Zone::Battlefield);
        assert_eq!(pt(&g, colossus), (10, 10));
    }
}

#[test]
fn metalwork_colossus_comes_back_to_hand_for_two_artifacts() {
    for n in SEATS {
        let mut g = multi(n);
        let colossus = graveyard(&mut g, 0, "Metalwork Colossus");
        let foundry = put(&mut g, 0, "Thopter Foundry");
        put(&mut g, far(n), "Aether Vial");
        put(&mut g, 0, "Grizzly Bears");
        assert!(offered(&g, colossus, 0).is_empty(), "one artifact");
        let blood = put_token(&mut g, 0, "Blood");
        let ravager = put(&mut g, 0, "Arcbound Ravager");
        assert_eq!(
            sorted(offered(&g, colossus, 0)),
            sorted(vec![foundry, blood, ravager])
        );
        let before = lands_untapped(&g);
        act(&mut g, Action::ActivateWith(colossus, 0, blood));
        assert_eq!(sorted(picks(&g)), sorted(vec![foundry, ravager]));
        act(&mut g, Action::Pick(foundry));
        assert_eq!(at(&g, colossus), Zone::Graveyard, "on the stack");
        settle(&mut g);
        assert_eq!(at(&g, colossus), Zone::Hand);
        assert_eq!(at(&g, foundry), Zone::Graveyard);
        assert_eq!(at(&g, ravager), Zone::Battlefield);
        assert_eq!(lands_untapped(&g), before, "no mana");
        // Only from the graveyard.
        let there = put(&mut g, 0, "Metalwork Colossus");
        assert!(offered(&g, there, 0).is_empty());
    }
}

// ---- Glass-Cast Heart ----

#[test]
fn glass_cast_heart_makes_one_blood_when_vampires_attack() {
    for n in SEATS {
        let mut g = multi(n);
        put(&mut g, 0, "Glass-Cast Heart");
        let a = put(&mut g, 0, "Highborn Vampire");
        let b = put(&mut g, 0, "Highborn Vampire");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let mut h = g.clone();
        attack(&mut g, far(n), &[a, b, bears]);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Blood").len(), 1, "one or more: once");
        attack(&mut h, far(n), &[bears]);
        settle(&mut h);
        assert!(tokens(&h, 0, "Blood").is_empty(), "no Vampire attacked");
    }
}

#[test]
fn glass_cast_heart_pays_life_for_a_vampire() {
    for n in SEATS {
        let mut g = multi(n);
        let heart = put(&mut g, 0, "Glass-Cast Heart");
        let mut want = life(&g);
        act(&mut g, Action::Activate(heart, 0));
        want[0] -= 1;
        assert_eq!(life(&g), want, "a cost");
        assert!(tapped(&g, heart));
        settle(&mut g);
        let made = tokens(&g, 0, "Vampire");
        assert_eq!(made.len(), 1);
        let v = made[0];
        assert_eq!(pt(&g, v), (1, 1));
        assert!(g.keywords(v).has(Keywords::LIFELINK));
        assert_eq!(g.def_of(v).colors, [true, false, true, false, false]);
    }
}

#[test]
fn glass_cast_heart_drains_thirteen_for_thirteen_blood() {
    for n in SEATS {
        let mut g = multi(n);
        let heart = put(&mut g, 0, "Glass-Cast Heart");
        for _ in 0..12 {
            put_token(&mut g, 0, "Blood");
        }
        put_token(&mut g, far(n), "Blood");
        put(&mut g, 0, "Sol Ring");
        assert!(offered(&g, heart, 1).is_empty(), "twelve");
        put_token(&mut g, 0, "Blood");
        put_token(&mut g, 0, "Blood");
        let first = offered(&g, heart, 1);
        assert_eq!(first.len(), 14);
        act(&mut g, Action::ActivateWith(heart, 1, first[0]));
        assert_eq!(pick_all(&mut g), 12);
        assert_eq!(at(&g, heart), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Blood").len(), 1);
        assert_eq!(tokens(&g, far(n), "Blood").len(), 1);
        settle(&mut g);
        let mut want = vec![27; n];
        want[0] = 53;
        assert_eq!(life(&g), want);
    }
}

// ---- Moxite Refinery ----

fn plus(g: &Game, id: ObjId) -> i32 {
    ob(g, id).counters
}

fn charge(g: &Game, id: ObjId) -> i32 {
    ob(g, id).kind_counters
}

#[test]
fn moxite_refinery_turns_counters_into_charge_counters() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        let hellkite = put(&mut g, 0, "Shivan Hellkite");
        g.objects[hellkite.0 as usize].counters = 3;
        let theirs = put(&mut g, far(n), "Aether Vial");
        assert_eq!(xs(&g, refinery, 0), [0, 1, 2, 3]);
        let before = lands_untapped(&g);
        start_x(&mut g, refinery, 0, 2);
        assert!(object_targets(&g).contains(&theirs), "any artifact");
        assert!(!object_targets(&g).contains(&hellkite));
        act(&mut g, target(theirs));
        assert_eq!(plus(&g, hellkite), 1, "a cost");
        assert_eq!(before - lands_untapped(&g), 2);
        assert!(tapped(&g, refinery));
        settle(&mut g);
        assert_eq!(charge(&g, theirs), 2);
        assert_eq!(plus(&g, hellkite), 1);
    }
}

#[test]
fn moxite_refinery_turns_counters_into_plus_counters() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        let vial = put(&mut g, 0, "Aether Vial");
        g.objects[vial.0 as usize].kind_counters = 4;
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        assert_eq!(xs(&g, refinery, 1), [0, 1, 2, 3, 4]);
        start_x(&mut g, refinery, 1, 4);
        assert_eq!(object_targets(&g), vec![theirs], "a creature");
        act(&mut g, target(theirs));
        assert_eq!(charge(&g, vial), 0);
        settle(&mut g);
        assert_eq!(plus(&g, theirs), 4);
        assert_eq!(pt(&g, theirs), (6, 6));
    }
}

#[test]
fn moxite_refinery_takes_every_counter_from_one_permanent() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        let vial = put(&mut g, 0, "Aether Vial");
        g.objects[vial.0 as usize].kind_counters = 2;
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].counters = 3;
        let study = put(&mut g, 0, "Rhystic Study"); // neither an artifact nor a creature
        g.objects[study.0 as usize].kind_counters = 5;
        let theirs = put(&mut g, far(n), "Aether Vial");
        g.objects[theirs.0 as usize].kind_counters = 6;
        assert_eq!(xs(&g, refinery, 1), [0, 1, 2, 3], "not five from two of them");
        let mut h = g.clone();
        start_x(&mut h, refinery, 1, 3);
        assert!(
            matches!(h.pending, Pending::ChooseTarget(0)),
            "only the Bears have three"
        );
        start_x(&mut g, refinery, 1, 2);
        assert_eq!(sorted(picks(&g)), sorted(vec![vial, bears]));
        act(&mut g, Action::Pick(bears));
        assert!(
            matches!(g.pending, Pending::ChooseTarget(0)),
            "the second comes from the Bears too: {:?}",
            g.decision
        );
        act(&mut g, target(bears));
        assert_eq!((charge(&g, vial), plus(&g, bears)), (2, 1));
        settle(&mut g);
        assert_eq!(plus(&g, bears), 3);
    }
}

#[test]
fn moxite_refinery_asks_which_kinds_of_counters() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        let coretapper = put(&mut g, 0, "Coretapper");
        g.objects[coretapper.0 as usize].counters = 2;
        g.objects[coretapper.0 as usize].kind_counters = 1;
        assert_eq!(xs(&g, refinery, 1), [0, 1, 2, 3]);
        // All of them: nothing to ask.
        let mut h = g.clone();
        start_x(&mut h, refinery, 1, 3);
        act(&mut h, target(coretapper));
        assert_eq!((plus(&h, coretapper), charge(&h, coretapper)), (0, 0));
        settle(&mut h);
        assert_eq!(plus(&h, coretapper), 3);
        // Two of the three: each is asked for.
        start_x(&mut g, refinery, 1, 2);
        let kinds: Vec<Action> = vec![Action::Mode(0), Action::Mode(9)];
        assert_eq!(g.legal_actions(), kinds, "+1/+1 or charge");
        act(&mut g, Action::Mode(9));
        // Only +1/+1 counters are left on it.
        assert!(matches!(g.pending, Pending::ChooseTarget(0)));
        act(&mut g, target(coretapper));
        assert_eq!((plus(&g, coretapper), charge(&g, coretapper)), (1, 0));
        settle(&mut g);
        assert_eq!(plus(&g, coretapper), 3);
    }
}

#[test]
fn moxite_refinery_is_a_sorcery_speed_ability_and_x_may_be_zero() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        assert_eq!(xs(&g, refinery, 0), [0], "a target, and no counter anywhere");
        assert!(xs(&g, refinery, 1).is_empty(), "no creature to target");
        // The Refinery's own counters count: it's an artifact.
        g.objects[refinery.0 as usize].kind_counters = 1;
        assert_eq!(xs(&g, refinery, 0), [0, 1]);
        let mut h = g.clone();
        leave(&mut h, &[("Swamp", 1)]);
        assert!(xs(&h, refinery, 0).is_empty(), "{{2}}");
        let mut h = g.clone();
        start_x(&mut h, refinery, 0, 0);
        act(&mut h, target(refinery));
        settle(&mut h);
        assert_eq!(charge(&h, refinery), 1);
        assert!(tapped(&h, refinery));
        others_turn(&mut g);
        assert!(xs(&g, refinery, 0).is_empty(), "only as a sorcery");
    }
}

#[test]
fn counters_make_mana_before_moxite_refinery_takes_them() {
    let mut g = game2();
    let refinery = put(&mut g, 0, "Moxite Refinery");
    leave(&mut g, &[]);
    let chalice = put(&mut g, 0, "Everflowing Chalice");
    g.objects[chalice.0 as usize].kind_counters = 2; // {T}: Add {C}{C}
    assert_eq!(
        xs(&g, refinery, 0),
        [0, 1, 2],
        "mana abilities come first (CR 601.2g)"
    );
    start_x(&mut g, refinery, 0, 2);
    act(&mut g, target(refinery));
    assert_eq!(charge(&g, chalice), 0);
    settle(&mut g);
    assert_eq!(charge(&g, refinery), 2);
}

#[test]
fn a_treasure_sacrificed_for_moxite_refinerys_mana_has_no_counters_to_take() {
    let mut g = game2();
    let refinery = put(&mut g, 0, "Moxite Refinery");
    let treasure = put_token(&mut g, 0, "Treasure");
    g.objects[treasure.0 as usize].kind_counters = 2;
    assert_eq!(xs(&g, refinery, 0), [0, 1, 2], "lands pay");
    let mut h = g.clone();
    start_x(&mut h, refinery, 0, 2);
    act(&mut h, target(refinery));
    assert_eq!(at(&h, treasure), Zone::Battlefield);
    settle(&mut h);
    assert_eq!(charge(&h, refinery), 2);
    leave(&mut g, &[("Island", 1)]);
    assert_eq!(xs(&g, refinery, 0), [0], "the Treasure is needed for {{2}}");
}

// ---- Sunken Palace ----

/// Seat 0's Sunken Palace with seven cards in the graveyard, its mana floating.
fn palace_mana(g: &mut Game) -> ObjId {
    let palace = put(g, 0, "Sunken Palace");
    for _ in 0..7 {
        graveyard(g, 0, "Plains");
    }
    let first = offered(g, palace, 0);
    assert_eq!(first.len(), 7);
    act(g, Action::ActivateWith(palace, 0, first[0]));
    pick_all(g);
    assert!(g.items.is_empty(), "a mana ability");
    assert_eq!(g.w4cmana.pool.len(), 1);
    assert!(g.players[0].graveyard.is_empty());
    assert!(tapped(g, palace));
    palace
}

#[test]
fn sunken_palace_enters_tapped_and_taps_for_blue() {
    let mut g = game2();
    let palace = hand(&mut g, 0, "Sunken Palace");
    act(&mut g, Action::PlayLand(palace));
    settle(&mut g);
    assert!(tapped(&g, palace));
    g.objects[palace.0 as usize].tapped = false;
    leave(&mut g, &[("Sunken Palace", 1)]);
    let opt = hand(&mut g, 0, "Opt");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(can(&g, Action::Cast(opt)) && !can(&g, Action::Cast(bolt)));
    act(&mut g, Action::Cast(opt));
    assert_eq!(g.items.len(), 1, "its plain mana copies nothing");
}

#[test]
fn sunken_palace_exiles_exactly_seven_cards_of_your_graveyard() {
    for n in SEATS {
        let mut g = multi(n);
        let palace = put(&mut g, 0, "Sunken Palace");
        for _ in 0..6 {
            graveyard(&mut g, 0, "Plains");
        }
        graveyard(&mut g, far(n), "Plains");
        assert!(offered(&g, palace, 0).is_empty(), "six");
        for _ in 0..2 {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        let first = offered(&g, palace, 0);
        assert_eq!(first.len(), 8);
        let before = lands_untapped(&g);
        act(&mut g, Action::ActivateWith(palace, 0, first[0]));
        assert_eq!(pick_all(&mut g), 6);
        assert_eq!(g.players[0].graveyard.len(), 1);
        assert_eq!(g.players[far(n)].graveyard.len(), 1);
        assert_eq!(before - lands_untapped(&g), 3, "{{1}}{{U}} and the Palace");
        assert_eq!(g.w4cmana.pool.len(), 1);
    }
}

#[test]
fn sunken_palaces_mana_copies_a_spell_with_new_targets() {
    for n in SEATS {
        let mut g = multi(n);
        palace_mana(&mut g);
        let strike = hand(&mut g, 0, "Lightning Strike"); // {1}{R}: 3 damage to any target
        act(&mut g, Action::Cast(strike));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(g.w4cmana.pool.is_empty(), "the {{1}}");
        assert_eq!(g.items.len(), 2, "the Strike and the trigger");
        run(&mut g, pick(vec![Target::Player(0)]));
        let mut want = vec![40; n];
        want[0] -= 3; // the copy
        want[1] -= 3;
        assert_eq!(life(&g), want);
    }
}

#[test]
fn sunken_palaces_mana_copies_a_permanent_spell_as_a_token() {
    for n in SEATS {
        let mut g = multi(n);
        palace_mana(&mut g);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        assert_eq!(g.items.len(), 2);
        settle(&mut g);
        assert_eq!(at(&g, bears), Zone::Battlefield);
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "CR 707.10f");
    }
}

#[test]
fn sunken_palaces_mana_copies_an_activated_ability_with_new_targets() {
    for n in SEATS {
        let mut g = multi(n);
        let hellkite = put(&mut g, 0, "Shivan Hellkite"); // {1}{R}: 1 damage to any target
        palace_mana(&mut g);
        act(&mut g, Action::Activate(hellkite, 0));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(g.w4cmana.pool.is_empty());
        assert_eq!(g.items.len(), 2, "the ability and the trigger");
        run(&mut g, pick(vec![Target::Player(0)]));
        let mut want = vec![40; n];
        want[0] -= 1; // the copy
        want[1] -= 1;
        assert_eq!(life(&g), want);
        // The next activation, for lands' mana, isn't copied.
        act(&mut g, Action::Activate(hellkite, 0));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(g.items.len(), 1);
    }
}

#[test]
fn sunken_palace_copies_an_ability_whose_source_was_sacrificed() {
    for n in SEATS {
        let mut g = multi(n);
        palace_mana(&mut g);
        let stone = put(&mut g, 0, "Mind Stone"); // {1}, {T}, Sacrifice this artifact: Draw a card
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Activate(stone, 0));
        assert_eq!(at(&g, stone), Zone::Graveyard);
        assert_eq!(g.items.len(), 2);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 2);
    }
}

#[test]
fn sunken_palaces_mana_copies_an_x_ability_with_its_x() {
    for n in SEATS {
        let mut g = multi(n);
        let refinery = put(&mut g, 0, "Moxite Refinery");
        g.objects[refinery.0 as usize].kind_counters = 2;
        let a = put(&mut g, 0, "Aether Vial");
        let b = put(&mut g, far(n), "Aether Vial");
        palace_mana(&mut g);
        start_x(&mut g, refinery, 0, 2);
        act(&mut g, target(a));
        assert_eq!(g.items.len(), 2);
        run(&mut g, pick(vec![Target::Object(b)]));
        assert_eq!((charge(&g, a), charge(&g, b)), (2, 2));
        assert_eq!(charge(&g, refinery), 0, "the copy costs nothing");
    }
}

#[test]
fn sunken_palace_copies_no_mana_ability() {
    let mut g = game2();
    let second = put(&mut g, 0, "Sunken Palace");
    palace_mana(&mut g);
    leave(&mut g, &[("Swamp", 1), ("Sunken Palace", 2)]);
    for x in named(&g, 0, "Sunken Palace") {
        g.objects[x.0 as usize].tapped = x != second;
    }
    for _ in 0..7 {
        graveyard(&mut g, 0, "Plains");
    }
    // {1}{U} for the second Palace's own mana ability: the first one's {U} pays its {U}.
    let first = offered(&g, second, 0);
    assert_eq!(first.len(), 7);
    act(&mut g, Action::ActivateWith(second, 0, first[0]));
    pick_all(&mut g);
    assert!(g.items.is_empty() && g.triggered.is_empty(), "nothing to copy");
    assert_eq!(g.w4cmana.pool.len(), 1, "one spent, one made");
}

#[test]
fn an_opponent_casting_their_own_spell_copies_nothing() {
    for n in SEATS {
        let mut g = multi(n);
        palace_mana(&mut g);
        let bolt = hand(&mut g, far(n), "Lightning Bolt");
        while g.pending != Pending::Priority(far(n)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(0)));
        assert_eq!(g.items.len(), 1);
        assert_eq!(g.w4cmana.pool.len(), 1, "seat 0's mana is still there");
    }
}

#[test]
fn sunken_palace_copies_a_spell_countered_in_response() {
    // CR 608.2h: "if it's no longer in that zone, ... the effect uses the object's last known information."
    for n in SEATS {
        for (name, token) in [("Lightning Strike", false), ("Grizzly Bears", true)] {
            let mut g = multi(n);
            palace_mana(&mut g);
            let spell = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(spell));
            if !token {
                act(&mut g, Action::Target(Target::Player(1)));
            }
            assert_eq!(g.items.len(), 2, "the spell and the trigger");
            let counter = hand(&mut g, far(n), "Counterspell");
            while g.pending != Pending::Priority(far(n)) {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::Cast(counter));
            act(&mut g, target(spell));
            // The Counterspell resolves first: the spell is gone before the trigger looks for it.
            while g.items.len() == 3 {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!((at(&g, spell), g.items.len()), (Zone::Graveyard, 1));
            run(&mut g, pick(vec![Target::Player(0)]));
            assert_eq!(at(&g, spell), Zone::Graveyard);
            assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), usize::from(token));
            let mut want = vec![40; n];
            want[0] -= if token { 0 } else { 3 }; // only the copy hits, with a new target
            assert_eq!(life(&g), want);
        }
    }
}

#[test]
fn two_sunken_palaces_mana_on_one_spell_makes_two_copies() {
    // CR 106.6a: one trigger for each such mana spent.
    for n in SEATS {
        let mut g = multi(n);
        palace_mana(&mut g);
        // The second one is paid for with lands: the first one's mana would copy nothing here.
        let second = put(&mut g, 0, "Sunken Palace");
        for _ in 0..7 {
            graveyard(&mut g, 0, "Plains");
        }
        let first = offered(&g, second, 0);
        assert_eq!(first.len(), 7);
        act(&mut g, Action::ActivateWith(second, 0, first[0]));
        pick_all(&mut g);
        assert_eq!(g.w4cmana.pool.len(), 2, "both Palaces' mana");
        let divination = hand(&mut g, 0, "Divination"); // {2}{U}: draw two cards
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Cast(divination));
        assert!(g.w4cmana.pool.is_empty());
        assert_eq!(g.items.len(), 3, "the spell and two triggers");
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards - 1 + 6);
    }
}

#[test]
fn plotting_or_foretelling_with_sunken_palaces_mana_copies_nothing() {
    // CR 116.2: both are special actions, not abilities.
    for n in SEATS {
        // Plot {3}{U}; foretell for {2}.
        for (name, swamps) in [("Loan Shark", 3), ("Demon Bolt", 1)] {
            let mut g = multi(n);
            palace_mana(&mut g);
            leave(&mut g, &[("Swamp", swamps)]); // not enough without the Palace's mana
            let card = hand(&mut g, 0, name);
            act(&mut g, Action::Activate(card, 0));
            assert!(g.w4cmana.pool.is_empty(), "{name}: the mana was spent");
            assert_eq!(at(&g, card), Zone::Exile, "{name}");
            // The engine puts an entry without effects on the stack for it; there is no trigger.
            assert_eq!((g.items.len(), g.triggered.len()), (1, 0), "{name}");
            settle(&mut g);
            // Nor does it wait for the next spell.
            leave(&mut g, &[("Island", 1)]);
            let opt = hand(&mut g, 0, "Opt");
            act(&mut g, Action::Cast(opt));
            assert_eq!(g.items.len(), 1, "{name}");
        }
    }
}

#[test]
fn sunken_palaces_mana_waits_while_other_mana_pays_for_what_it_wouldnt_copy() {
    for n in SEATS {
        for name in ["Loan Shark", "Demon Bolt"] {
            let mut g = multi(n);
            palace_mana(&mut g);
            let card = hand(&mut g, 0, name);
            act(&mut g, Action::Activate(card, 0));
            assert_eq!(at(&g, card), Zone::Exile, "{name}");
            settle(&mut g);
            assert_eq!(g.w4cmana.pool.len(), 1, "{name}: lands paid");
            // It's there for the next spell, and goes first.
            let bears = hand(&mut g, 0, "Grizzly Bears");
            let before = lands_untapped(&g);
            act(&mut g, Action::Cast(bears));
            assert!(g.w4cmana.pool.is_empty(), "{name}");
            assert_eq!((before - lands_untapped(&g), g.items.len()), (1, 2), "{name}");
        }
    }
}

/// Another card's floating mana is spent as before: ahead of untapped lands, though it copies nothing.
#[test]
fn other_rider_mana_is_still_spent_before_lands() {
    for n in SEATS {
        for with_palace in [false, true] {
            let mut g = multi(n);
            let goggles = put(&mut g, 0, "Pyromancer's Goggles"); // {R}, for a red instant or sorcery
            if with_palace {
                palace_mana(&mut g);
            }
            act(&mut g, Action::Activate(goggles, 0));
            assert_eq!(g.w4cmana.pool.len(), 1 + usize::from(with_palace));
            let shark = hand(&mut g, 0, "Loan Shark"); // plot {3}{U}
            let before = lands_untapped(&g);
            act(&mut g, Action::Activate(shark, 0));
            assert_eq!(before - lands_untapped(&g), 3, "the Goggles' {{R}} paid 1");
            let left: Vec<ObjId> = g.w4cmana.pool.iter().map(|u| u.source).collect();
            assert!(!left.contains(&goggles));
            assert_eq!(left.len(), usize::from(with_palace), "the Palace's waits");
        }
    }
}
