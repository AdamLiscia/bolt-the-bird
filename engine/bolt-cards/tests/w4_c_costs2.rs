//! Push 4 core piece costs2. Scripts in src/scripts/w4_c_costs2.rs; the rules are bolt-core
//! game/w4c_costs2.rs. Helpers copied from tests/w3_c_d.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackKind, MAX_SEATS};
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
    if let Some(n) = g.def_of(id).loyalty {
        g.objects[id.0 as usize].loyalty = n;
    }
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

/// Passes until `done` (no blocks, and only the attacks it must make; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if can(g, Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s next turn, at its first main phase with priority: every turn before it is played
/// through, cleanup steps included.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && (g.active, g.step) == (q, Step::Main1)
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

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn lands_untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly these untapped lands (of the basics `game_n` gives them).
fn leave(g: &mut Game, p: usize, want: &[(&str, usize)]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    tap_rocks(g, p);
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

/// Taps `p`'s nonland mana sources, which a count of lands doesn't see.
fn tap_rocks(g: &mut Game, p: usize) {
    let rocks: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| ["Llanowar Elves", "Sol Ring"].contains(&g.def_of(x).name.as_str()))
        .collect();
    for x in rocks {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn untap(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// The mana it takes to cast `card` with `a` at `targets` (no more than those): what's tapped.
fn paid(g: &Game, p: usize, a: Action, targets: &[ObjId]) -> usize {
    let mut h = g.clone();
    tap_rocks(&mut h, p);
    let before = lands_untapped(&h, p);
    act(&mut h, a);
    for &t in targets {
        act(&mut h, Action::Target(obj(t)));
    }
    if matches!(h.pending, Pending::ChooseTarget(_)) && can(&h, Action::No) {
        act(&mut h, Action::No);
    }
    before - lands_untapped(&h, p)
}

/// `card`, untargeted, costs `p` exactly `n`: that's what's paid, `exact` lands are enough, and with
/// one land fewer (any one of them) it can't be cast.
fn costs(g: &Game, p: usize, card: ObjId, exact: &[(&str, usize)]) {
    let a = Action::Cast(card);
    let n: usize = exact.iter().map(|e| e.1).sum();
    assert_eq!(paid(g, p, a, &[]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, p, exact);
    assert!(can(&h, a), "castable with {exact:?}");
    for i in 0..exact.len() {
        if exact[i].1 == 0 {
            continue;
        }
        let mut less = exact.to_vec();
        less[i].1 -= 1;
        let mut h = g.clone();
        leave(&mut h, p, &less);
        assert!(!can(&h, a), "not castable with {less:?}");
    }
}

/// Passes until player `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// Casts `card` with `a`, then these targets in this order (any more slots: none).
fn cast_at(g: &mut Game, a: Action, targets: &[Target]) {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) && can(g, Action::No) {
        act(g, Action::No);
    }
}

/// Seat 0 draws a card and discards `card` with Merfolk Looter.
fn loot(g: &mut Game, looter: ObjId, card: ObjId) {
    g.objects[looter.0 as usize].tapped = false;
    act(g, Action::Activate(looter, 0));
    run(g, |g| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| matches!(a, Action::Pick(x) | Action::Discard(x) if *x == card))
            .unwrap_or(&l[0])
    });
    assert_eq!(zone(g, card), Zone::Graveyard, "discarded");
}

fn commander(g: &Game, p: usize) -> ObjId {
    g.commanders[p].expect("a commander")
}

/// `p` has only these cards in its library, the last on top.
fn library(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    g.players[p].library.clear();
    names
        .iter()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect()
}

#[test]
fn every_lane_w4_c_costs2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COSTS2_SCRIPTED {
        supported(name);
    }
}

// ---- Bone Miser ----

#[test]
fn bone_miser_rewards_each_kind_of_discard() {
    let mut g = game2();
    put(&mut g, 0, "Bone Miser");
    let looter = put(&mut g, 0, "Merfolk Looter");
    for (name, zombies, mana, cards) in [
        ("Grizzly Bears", 1, 0, 0),
        ("Island", 0, 2, 0),
        ("Lightning Bolt", 0, 0, 1),
        ("Dryad Arbor", 1, 2, 0), // a land and a creature: both of those, and no card
    ] {
        let mut h = g.clone();
        let card = hand(&mut h, 0, name);
        let before = h.players[0].hand.len();
        loot(&mut h, looter, card);
        assert_eq!(tokens(&h, 0, "Zombie").len(), zombies, "{name}: Zombies");
        assert_eq!(h.players[0].pool.len(), mana, "{name}: mana");
        // One drawn and one discarded for the Looter, then Bone Miser's card.
        assert_eq!(h.players[0].hand.len(), before + cards, "{name}: cards");
    }
}

#[test]
fn bone_miser_ignores_what_opponents_discard() {
    let mut g = game_n(4);
    put(&mut g, 2, "Bone Miser");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let card = hand(&mut g, 0, "Grizzly Bears");
    loot(&mut g, looter, card);
    for p in 0..4 {
        assert!(tokens(&g, p, "Zombie").is_empty(), "seat {p}");
    }
}

// ---- costs ----

#[test]
fn arcane_melee_makes_everyones_instants_and_sorceries_cheaper() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, far(n), "Arcane Melee");
        let card = hand(&mut g, 0, "Divination");
        costs(&g, 0, card, &[("Island", 1)]);
        let bear = hand(&mut g, 0, "Grizzly Bears");
        costs(&g, 0, bear, &[("Forest", 2)]);
        // Only the generic part.
        let murder = hand(&mut g, 0, "Murder");
        let victim = put(&mut g, 1, "Grizzly Bears");
        assert_eq!(paid(&g, 0, Action::Cast(murder), &[victim]), 2);
    }
}

#[test]
fn avatar_of_fury_counts_one_opponents_lands() {
    for n in [2, 4] {
        // Six lands each, twelve or more among the opponents together: still not seven.
        let mut g = game_with(n, 1);
        for p in 0..n {
            put(&mut g, p, "Mountain");
        }
        for _ in 0..4 {
            put(&mut g, 0, "Mountain"); // your own lands don't count
        }
        let card = hand(&mut g, 0, "Avatar of Fury");
        assert_eq!(paid(&g, 0, Action::Cast(card), &[]), 8, "{n} seats");
        put(&mut g, far(n), "Mountain");
        costs(&g, 0, card, &[("Mountain", 2)]);
    }
}

#[test]
fn avatar_of_fury_breathes_fire() {
    let mut g = game2();
    let avatar = put(&mut g, 0, "Avatar of Fury");
    for _ in 0..2 {
        act(&mut g, Action::Activate(avatar, 0));
        settle(&mut g);
    }
    assert_eq!((g.power(avatar), g.toughness(avatar)), (8, 6));
}

fn siege(g: &mut Game, p: usize, mode: u8) -> ObjId {
    let id = put(g, p, "Monastery Siege");
    g.objects[id.0 as usize].chosen_mode = Some(mode);
    id
}

#[test]
fn monastery_siege_asks_khans_or_dragons() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Monastery Siege");
    cast_with(&mut g, card, |g| {
        assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
        Action::Mode(1)
    });
    assert_eq!(g.obj(card).chosen_mode, Some(1));
}

#[test]
fn monastery_siege_dragons_taxes_opponents_aiming_at_you_or_yours() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = far(n);
        siege(&mut g, q, 1);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let card = hand(&mut g, 0, "Lightning Bolt");
        let cast = Action::Cast(card);
        let price = |t: Target| {
            let mut h = g.clone();
            let before = lands_untapped(&h, 0);
            cast_at(&mut h, cast, &[t]);
            before - lands_untapped(&h, 0)
        };
        assert_eq!(price(obj(theirs)), 3, "{n} seats");
        assert_eq!(price(Target::Player(q)), 3);
        assert_eq!(price(obj(mine)), 1);
        assert_eq!(price(Target::Player(0)), 1);
        if n == 4 {
            assert_eq!(price(Target::Player(1)), 1, "another opponent of the Siege's");
        }
        // With one Mountain left the taxed targets can't be chosen at all.
        let mut h = g.clone();
        leave(&mut h, 0, &[("Mountain", 1)]);
        act(&mut h, cast);
        assert!(can(&h, Action::Target(obj(mine))));
        assert!(!can(&h, Action::Target(obj(theirs))));
        assert!(!can(&h, Action::Target(Target::Player(q))));
    }
}

/// CR 601.2f: the increases first, then the reductions, which take the generic mana those added too.
#[test]
fn discounts_take_from_every_tax() {
    // (the permanent of seat `far`'s, it's their turn, what seat 0's Lightning Bolt costs for a target
    // that's taxed, with one Goblin Electromancer)
    let taxes = [
        ("Monastery Siege", false, 2),
        ("Thalia, Guardian of Thraben", false, 1),
        ("Thalia, the Survivor", false, 1),
        ("Grand Arbiter Augustin IV", false, 1),
        ("God-Pharaoh's Statue", false, 2),
        ("Jubilant Skybonder", false, 2),
        ("Charix, the Raging Isle", false, 2),
        ("Syr Elenora, the Discerning", false, 2),
        ("Elderwood Scion", false, 2),
        ("Kopala, Warden of Waves", false, 2),
        ("Defense Grid", true, 3),
        ("Tithe Taker", true, 1),
    ];
    for n in [2, 4] {
        let q = far(n);
        for (name, their_turn, want) in taxes {
            let mut g = multi(n);
            let tax = put(&mut g, q, name);
            if name == "Monastery Siege" {
                g.objects[tax.0 as usize].chosen_mode = Some(1);
            }
            let at = match name {
                "Charix, the Raging Isle"
                | "Syr Elenora, the Discerning"
                | "Elderwood Scion"
                | "Kopala, Warden of Waves" => tax,
                _ => put(&mut g, q, "Serra Angel"), // it has flying
            };
            put(&mut g, 0, "Goblin Electromancer");
            if their_turn {
                turn_of(&mut g, q);
                until_priority(&mut g, 0);
            }
            let card = hand(&mut g, 0, "Lightning Bolt");
            assert_eq!(paid(&g, 0, Action::Cast(card), &[at]), want, "{name}, {n} seats");
        }
    }
}

#[test]
fn discounts_take_from_a_spells_own_increase() {
    for n in [2, 4] {
        let mut g = multi(n);
        for _ in 0..3 {
            put(&mut g, 0, "Goblin Electromancer");
        }
        let dragon = put(&mut g, far(n), "Shivan Dragon");
        let bears = put(&mut g, far(n), "Grizzly Bears");
        let prey = hand(&mut g, 0, "Dragon's Prey"); // {2}{B}
        assert_eq!(
            paid(&g, 0, Action::Cast(prey), &[dragon]),
            2,
            "2 + 2 - 3, and {{B}}"
        );
        assert_eq!(paid(&g, 0, Action::Cast(prey), &[bears]), 1);
        // Aven Interrupter: {2} more from a graveyard.
        put(&mut g, far(n), "Aven Interrupter");
        let twice = graveyard(&mut g, 0, "Think Twice"); // flashback {2}{U}
        assert_eq!(paid(&g, 0, Action::CastFlashback(twice), &[]), 2);
        // Redirect Lightning: {R}, and {2} or 5 life.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, Action::Cast(bolt), &[Target::Player(1)]);
        let redirect = hand(&mut g, 0, "Redirect Lightning");
        assert_eq!(paid(&g, 0, Action::Cast(redirect), &[bolt]), 1);
        assert_eq!(paid(&g, 0, Action::CastAlternative(redirect), &[bolt]), 1);
    }
}

#[test]
fn monastery_siege_doesnt_tax_its_controller_or_in_khans_mode() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let card = hand(&mut g, 0, "Lightning Bolt");
    let mut h = g.clone();
    siege(&mut h, 0, 1);
    assert_eq!(paid(&h, 0, Action::Cast(card), &[mine]), 1);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    siege(&mut g, 1, 0);
    assert_eq!(paid(&g, 0, Action::Cast(card), &[theirs]), 1);
}

#[test]
fn monastery_siege_khans_draws_and_discards_in_your_draw_step_only() {
    for (mode, extra) in [(0, 1), (1, 0)] {
        let mut g = game2();
        siege(&mut g, 0, mode);
        let (hand0, grave) = (g.players[0].hand.len(), g.players[0].graveyard.len());
        turn_of(&mut g, 1);
        assert_eq!(
            g.players[0].graveyard.len(),
            grave,
            "not in an opponent's draw step"
        );
        turn_of(&mut g, 0);
        // The turn's card, and with Khans one more drawn and one discarded.
        assert_eq!(g.players[0].hand.len(), hand0 + 1);
        assert_eq!(g.players[0].graveyard.len(), grave + extra);
    }
}

#[test]
fn myth_unbound_cuts_the_commanders_cost_and_draws_when_it_returns() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Myth Unbound");
        let c = commander(&g, 0);
        assert_eq!(paid(&g, 0, Action::Cast(c), &[]), 3, "never cast yet");
        for casts in 1..=2 {
            cast_with(&mut g, c, first);
            assert!(alive(&g, c));
            untap(&mut g, 0);
            let sword = hand(&mut g, 0, "Swords to Plowshares");
            let before = g.players[0].hand.len();
            act(&mut g, Action::Cast(sword));
            run(&mut g, |g| {
                let l = g.legal_actions();
                let t = Action::Target(obj(c));
                if l.contains(&t) {
                    t
                } else if l.contains(&Action::Yes) {
                    Action::Yes
                } else {
                    l[0]
                }
            });
            assert_eq!(zone(&g, c), Zone::Command);
            assert_eq!(g.players[0].hand.len(), before, "Swords cast, a card drawn");
            untap(&mut g, 0);
            // {2} more and {1} less for each cast.
            assert_eq!(paid(&g, 0, Action::Cast(c), &[]), 3 + casts, "{n} seats");
        }
        assert_eq!(g.obj(c).command_zone_casts, 2);
    }
}

#[test]
fn myth_unbound_ignores_other_commanders() {
    let mut g = game_n(4);
    put(&mut g, 2, "Myth Unbound");
    let c = commander(&g, 0);
    g.objects[c.0 as usize].command_zone_casts = 2;
    assert_eq!(paid(&g, 0, Action::Cast(c), &[]), 7);
}

#[test]
fn seal_of_the_guildpact_asks_for_two_different_colors() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Seal of the Guildpact");
    act(&mut g, Action::Cast(card));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        let l = g.legal_actions();
        if asked == 1 {
            assert_eq!(l.len(), 5);
            Action::Mode(0) // white
        } else {
            assert_eq!(l.len(), 4);
            assert!(!l.contains(&Action::Mode(0)), "two colors, not one twice");
            Action::Mode(2) // black
        }
    });
    assert_eq!(asked, 2);
    untap(&mut g, 0);
    let victim = put(&mut g, 1, "Grizzly Bears");
    let utter = hand(&mut g, 0, "Utter End"); // {2}{W}{B}
    assert_eq!(paid(&g, 0, Action::Cast(utter), &[victim]), 2, "both colors");
    let murder = hand(&mut g, 0, "Murder"); // {1}{B}{B}
    assert_eq!(paid(&g, 0, Action::Cast(murder), &[victim]), 2, "one of them");
    let blue = hand(&mut g, 0, "Divination"); // {2}{U}
    assert_eq!(paid(&g, 0, Action::Cast(blue), &[]), 3, "neither");
    // An opponent's spells cost what they always did.
    let mut h = g.clone();
    turn_of(&mut h, 1);
    let theirs = hand(&mut h, 1, "Murder");
    let mine = put(&mut h, 0, "Grizzly Bears");
    assert_eq!(paid(&h, 1, Action::Cast(theirs), &[mine]), 3);
}

// ---- Firespout ----

/// Seat 0 casts Firespout off exactly these lands. The question's answers (none: not asked), and
/// whether the creature without flying and the one with it are alive after `answer`.
fn firespout(n: usize, lands: &[&str], answer: Option<u8>) -> (Vec<Action>, bool, bool) {
    let mut g = game_n(n);
    let ground = put(&mut g, far(n), "Grizzly Bears");
    let flier = put(&mut g, far(n), "Serra Angel");
    g.objects[flier.0 as usize].damage = 1; // 3 more is lethal
    leave(&mut g, 0, &[]);
    for name in lands {
        let id = put(&mut g, 0, name);
        g.objects[id.0 as usize].tapped = false;
    }
    let card = hand(&mut g, 0, "Firespout");
    act(&mut g, Action::Cast(card));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        answer.map_or(offered[0], Action::Mode)
    });
    (offered, alive(&g, ground), alive(&g, flier))
}

#[test]
fn firespout_hits_by_the_colors_spent() {
    for n in [2, 4] {
        assert_eq!(
            firespout(n, &["Mountain", "Plains", "Plains"], None),
            (vec![], false, true)
        );
        assert_eq!(
            firespout(n, &["Forest", "Plains", "Plains"], None),
            (vec![], true, false)
        );
        assert_eq!(
            firespout(n, &["Mountain", "Forest", "Plains"], None),
            (vec![], false, false)
        );
    }
}

#[test]
fn firespout_asks_what_a_dual_land_made() {
    let lands = ["Command Tower", "Plains", "Plains"];
    let modes = vec![Action::Mode(1), Action::Mode(2)];
    // Seat 0's commander is red and green, so the Tower makes either.
    assert_eq!(firespout(2, &lands, Some(1)), (modes.clone(), false, true));
    assert_eq!(firespout(2, &lands, Some(2)), (modes, true, false));
    let two = ["Command Tower", "Command Tower", "Plains"];
    let modes = vec![Action::Mode(1), Action::Mode(2), Action::Mode(3)];
    assert_eq!(firespout(2, &two, Some(3)), (modes.clone(), false, false));
    assert_eq!(firespout(2, &two, Some(1)), (modes, false, true));
}

// ---- Counterflux ----

/// Seats 1 and up each have a Lightning Bolt at seat 0 on the stack, and seat 0 one of its own at
/// seat 1. Seat 0 has priority.
fn bolts(n: usize) -> (Game, Vec<ObjId>) {
    let mut g = game_n(n);
    let mut cards = vec![hand(&mut g, 0, "Lightning Bolt")];
    cast_at(&mut g, Action::Cast(cards[0]), &[Target::Player(1)]);
    for p in 1..n {
        until_priority(&mut g, p);
        let card = hand(&mut g, p, "Lightning Bolt");
        cast_at(&mut g, Action::Cast(card), &[Target::Player(0)]);
        cards.push(card);
    }
    until_priority(&mut g, 0);
    (g, cards)
}

#[test]
fn counterflux_counters_one_spell_you_dont_control() {
    let (mut g, bolts) = bolts(4);
    let card = hand(&mut g, 0, "Counterflux");
    act(&mut g, Action::Cast(card));
    let mut offered = object_targets(&g);
    offered.sort();
    assert_eq!(offered, bolts[1..], "not your own Bolt");
    act(&mut g, Action::Target(obj(bolts[2])));
    settle(&mut g);
    assert_eq!(life(&g), [34, 37, 40, 40]);
}

#[test]
fn counterflux_overloaded_counters_each_spell_you_dont_control() {
    for n in [2, 4] {
        let (mut g, bolts) = bolts(n);
        let card = hand(&mut g, 0, "Counterflux");
        let before = lands_untapped(&g, 0);
        act(&mut g, Action::CastAlternative(card));
        assert_eq!(before - lands_untapped(&g, 0), 4);
        settle(&mut g);
        let mut want = vec![40; n];
        want[1] = 37; // your own Bolt still resolves
        assert_eq!(life(&g), want, "{n} seats");
        assert!(bolts.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
    }
}

/// A copy's source is the original card, but it's its own controller's spell.
#[test]
fn counterflux_and_taigam_tell_a_copy_from_the_original() {
    for n in [2, 4] {
        for taigam in [0, 1] {
            let (mut g, bolts) = bolts(n);
            put(&mut g, taigam, "Taigam, Ojutai Master");
            // Seat 1's copy of seat 0's Bolt, at seat 0.
            let original = g
                .items
                .iter()
                .find(|i| i.source == bolts[0])
                .expect("on the stack");
            let mut copy = original.clone();
            copy.kind = StackKind::SpellCopy;
            copy.controller = 1;
            copy.targets = vec![Chosen::Player(0)];
            g.items.push(copy);
            let card = hand(&mut g, 0, "Counterflux");
            act(&mut g, Action::CastAlternative(card));
            settle(&mut g);
            let mut want = vec![40; n];
            want[1] = 37; // seat 0's own Bolt
            if taigam == 1 {
                want[0] -= 6; // seat 1's Bolt and its copy can't be countered
            }
            assert_eq!(life(&g), want, "{n} seats, seat {taigam}'s Taigam");
        }
    }
}

#[test]
fn counterflux_cant_be_countered() {
    let (mut g, bolts) = bolts(2);
    let card = hand(&mut g, 0, "Counterflux");
    cast_at(&mut g, Action::Cast(card), &[obj(bolts[1])]);
    until_priority(&mut g, 1);
    let counter = hand(&mut g, 1, "Counterspell");
    cast_at(&mut g, Action::Cast(counter), &[obj(card)]);
    settle(&mut g);
    assert_eq!(life(&g), [40, 37]);
}

// ---- Magus of the Vineyard ----

#[test]
fn magus_of_the_vineyard_gives_each_player_mana_in_their_first_main_phase() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let magus = put(&mut g, 0, "Magus of the Vineyard");
        g.objects[magus.0 as usize].tapped = true; // it doesn't matter
        for q in (1..n).chain([0]) {
            advance(&mut g, |g| {
                (g.active, g.step) == (q, Step::Main1) && !g.items.is_empty()
            });
            settle(&mut g);
            assert_eq!(g.step, Step::Main1);
            for p in 0..n {
                let pool = &g.players[p].pool;
                assert_eq!(
                    pool.len(),
                    if p == q { 2 } else { 0 },
                    "seat {p} on seat {q}'s turn"
                );
                assert!(pool.iter().all(|m| m.colors[4] && !m.colors[3]));
            }
        }
    }
}

// ---- Taigam, Ojutai Master ----

#[test]
fn taigams_spells_cant_be_countered() {
    let mut g = game2();
    put(&mut g, 0, "Taigam, Ojutai Master");
    for (name, countered) in [
        ("Divination", false),
        ("Shivan Dragon", false),
        ("Grizzly Bears", true),
    ] {
        let mut h = g.clone();
        for _ in 0..3 {
            put(&mut h, 0, "Mountain");
        }
        let card = hand(&mut h, 0, name);
        act(&mut h, Action::Cast(card));
        until_priority(&mut h, 1);
        let counter = hand(&mut h, 1, "Counterspell");
        cast_at(&mut h, Action::Cast(counter), &[obj(card)]);
        let before = h.players[0].hand.len();
        settle(&mut h);
        match name {
            "Divination" => assert_eq!(h.players[0].hand.len(), before + 2),
            _ => assert_eq!(alive(&h, card), !countered, "{name}"),
        }
    }
    // The opponent's own spells still can be.
    turn_of(&mut g, 1);
    let card = hand(&mut g, 1, "Divination");
    act(&mut g, Action::Cast(card));
    until_priority(&mut g, 0);
    let counter = hand(&mut g, 0, "Counterspell");
    cast_at(&mut g, Action::Cast(counter), &[obj(card)]);
    let before = g.players[1].hand.len();
    settle(&mut g);
    assert_eq!(g.players[1].hand.len(), before);
}

/// From the attack to seat 0's second main phase.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

#[test]
fn taigam_gives_rebound_after_attacking() {
    for n in [2, 4] {
        let mut g = multi(n);
        let taigam = put(&mut g, 0, "Taigam, Ojutai Master");
        // Before the attack: no rebound.
        let early = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, early, pick(vec![Target::Player(1)]));
        assert_eq!(zone(&g, early), Zone::Graveyard);
        attack(&mut g, &[(taigam, 1)]);
        act(&mut g, Action::FinishAttacks);
        to_main2(&mut g);
        let card = hand(&mut g, 0, "Lightning Bolt");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, card, pick(vec![Target::Player(1)]));
        assert_eq!(zone(&g, card), Zone::Exile, "{n} seats");
        cast_with(&mut g, bear, first);
        assert!(alive(&g, bear), "not an instant or sorcery");
        // At the beginning of seat 0's next upkeep it may be cast again, and then it's done.
        let before = g.players[1].life;
        let mut guard = 0;
        while (g.active, g.step) != (0, Step::Main1) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", g.pending);
            let l = g.legal_actions();
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
                _ if l.contains(&Action::Cast(card)) => Action::Cast(card),
                Pending::Priority(_) => Action::PassPriority,
                _ => l[0],
            };
            act(&mut g, a);
        }
        assert_eq!(g.players[1].life, before - 3, "{n} seats");
        assert_eq!(
            zone(&g, card),
            Zone::Graveyard,
            "cast from exile: no second rebound"
        );
    }
}

#[test]
fn a_countered_or_fizzled_spell_doesnt_rebound() {
    let mut g = game2();
    let taigam = put(&mut g, 0, "Taigam, Ojutai Master");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(taigam, 1)]);
    act(&mut g, Action::FinishAttacks);
    to_main2(&mut g);
    let murder = hand(&mut g, 0, "Murder");
    cast_at(&mut g, Action::Cast(murder), &[obj(bear)]);
    until_priority(&mut g, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), &[obj(bear)]);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, murder), Zone::Graveyard, "its only target was gone");
}

// ---- Divergent Transformations ----

#[test]
fn divergent_transformations_costs_one_less_per_opponent() {
    for n in [2, 3, 4] {
        let mut g = game_n(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Divergent Transformations");
        assert_eq!(paid(&g, 0, Action::Cast(card), &[a, b]), 7 - (n - 1), "{n} seats");
    }
}

#[test]
fn divergent_transformations_swaps_each_creature_for_its_controllers_next() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = game_n(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, q, "Grizzly Bears");
        let mine = library(
            &mut g,
            0,
            &["Serra Angel", "Shivan Dragon", "Island", "Lightning Bolt"],
        );
        let theirs = library(&mut g, q, &["Island", "Island"]); // no creature at all
        let card = hand(&mut g, 0, "Divergent Transformations");
        cast_at(&mut g, Action::Cast(card), &[obj(a), obj(b)]);
        settle(&mut g);
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
        assert!(alive(&g, mine[1]), "the first creature from the top");
        assert_eq!(g.obj(mine[1]).controller, 0);
        assert_eq!(zone(&g, mine[0]), Zone::Library);
        assert_eq!(g.players[0].library.len(), 3, "the rest are shuffled in");
        assert_eq!(g.players[q].library.len(), theirs.len(), "{n} seats");
    }
}

#[test]
fn divergent_transformations_twice_for_one_player_and_only_for_what_was_exiled() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Merfolk Looter");
    let lib = library(&mut g, 1, &["Island", "Serra Angel", "Shivan Dragon"]);
    let card = hand(&mut g, 0, "Divergent Transformations");
    cast_at(&mut g, Action::Cast(card), &[obj(a), obj(b)]);
    let mut h = g.clone();
    settle(&mut g);
    assert!(alive(&g, lib[1]) && alive(&g, lib[2]));
    // One target gone in response: one creature.
    until_priority(&mut h, 1);
    let bolt = hand(&mut h, 1, "Lightning Bolt");
    cast_at(&mut h, Action::Cast(bolt), &[obj(b)]);
    settle(&mut h);
    assert_eq!(zone(&h, b), Zone::Graveyard);
    assert!(alive(&h, lib[2]) && !alive(&h, lib[1]));
}
