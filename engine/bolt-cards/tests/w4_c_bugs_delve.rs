//! Core lane bugs-delve: a spell with delve whose cost depends on its target (Teval, Arbiter of Virtue
//! gives every spell delve) could ask how many cards to exile with no legal answer, and the game
//! stopped. Engine: bolt-core game/w3c_d.rs. Helpers and the first tests are lane D's (tests/w3_c_d.rs).
mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn settle(g: &mut Game) {
    run(g, first);
}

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

fn multi(n: usize) -> Game {
    let mut g = game_with(n, 5);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

// ---- Delve for a spell its targets price ----

/// Finishes the cast that's under way in every way there is: each choice of delve and of targets.
/// Every one must end with the spell on the stack.
fn every_way(g: Game, c: ObjId, out: &mut Vec<Game>) {
    let choices = match g.pending {
        Pending::ChooseTarget(_) => g.legal_actions(),
        Pending::Decide(_) if zone(&g, c) != Zone::Stack => {
            let l = g.legal_actions();
            if l.iter().all(|a| matches!(a, Action::Amount(_))) {
                l
            } else {
                l[..1].to_vec() // which cards to exile: they're all alike
            }
        }
        _ => {
            assert_eq!(zone(&g, c), Zone::Stack, "the cast was dropped");
            return out.push(g);
        }
    };
    assert!(!choices.is_empty(), "nothing to choose at {:?}", g.pending);
    for a in choices {
        let mut h = g.clone();
        act(&mut h, a);
        every_way(h, c, out);
    }
}

#[test]
fn a_spell_priced_by_its_target_can_be_cast_with_delve() {
    for n in [2, 4] {
        let q = far(n);
        // (spell, its land, its colored mana, what's on the battlefield)
        for (name, land, colored, board) in [
            ("Luminous Rebuke", "Plains", 1, "tapped"),
            ("Luminous Rebuke", "Plains", 1, "scion"),
            ("Luminous Rebuke", "Plains", 1, "charix"),
            ("Bitter Downfall", "Swamp", 1, "hurt"),
            ("Murder", "Swamp", 2, "scion"),
            ("Murder", "Swamp", 2, "charix"),
            ("Dragon's Prey", "Swamp", 1, "dragon"),
        ] {
            let mut g = multi(n);
            let teval = put(&mut g, 0, "Teval, Arbiter of Virtue");
            let mut creatures = vec![teval, put(&mut g, q, "Merfolk Looter")];
            let one = match board {
                "scion" => put(&mut g, 0, "Elderwood Scion"),
                "charix" => put(&mut g, q, "Charix, the Raging Isle"),
                "dragon" => put(&mut g, q, "Shivan Dragon"),
                _ => put(&mut g, q, "Serra Angel"),
            };
            creatures.push(one);
            match board {
                "tapped" => g.objects[one.0 as usize].tapped = true,
                "hurt" => g.objects[one.0 as usize].damage = 1,
                _ => {}
            }
            let c = hand(&mut g, 0, name);
            let prices: Vec<usize> = creatures
                .iter()
                .map(|&t| paid(&g, 0, Action::Cast(c), &[t]))
                .collect();
            assert!(
                prices.iter().any(|&p| p != prices[1]),
                "{name}, {board}: {prices:?}"
            );
            for cards in 0..4 {
                let mut g = g.clone();
                for _ in 0..cards {
                    graveyard(&mut g, 0, "Plains");
                }
                for lands in 0..=5 {
                    let mut h = g.clone();
                    leave(&mut h, 0, &[(land, lands)]);
                    let at = format!("{name}, {board}, {cards} cards, {lands} lands, {n} seats");
                    // Every target, with each number of cards that pays for generic mana.
                    let mut want = Vec::new();
                    for (i, &p) in prices.iter().enumerate() {
                        for k in 0..=cards.min(p - colored) {
                            if p - k <= lands {
                                want.push((creatures[i], k));
                            }
                        }
                    }
                    want.sort();
                    assert_eq!(can(&h, Action::Cast(c)), !want.is_empty(), "{at}");
                    if want.is_empty() {
                        continue;
                    }
                    act(&mut h, Action::Cast(c));
                    let mut ways = Vec::new();
                    every_way(h, c, &mut ways);
                    let mut got = Vec::new();
                    for w in &ways {
                        let spell = w.items.iter().find(|i| i.source == c).expect("cast");
                        let Some(&bolt_core::game::Chosen::Object(t, _)) = spell.targets.first() else {
                            panic!("no target");
                        };
                        let k = cards - w.players[0].graveyard.len();
                        let i = creatures.iter().position(|&x| x == t).unwrap();
                        assert_eq!(lands - lands_untapped(w, 0), prices[i] - k, "{at}");
                        got.push((t, k));
                    }
                    got.sort();
                    assert_eq!(got, want, "{at}");
                }
            }
        }
    }
}

#[test]
fn no_legal_action_leaves_the_game_as_it_was() {
    // Teval gives spells delve; each action offered must lead somewhere (f3's rule).
    for n in [2, 4] {
        for (name, land) in [("Luminous Rebuke", "Plains"), ("Bitter Downfall", "Swamp")] {
            let mut g = multi(n);
            put(&mut g, 0, "Teval, Arbiter of Virtue");
            let t = put(&mut g, far(n), "Serra Angel");
            g.objects[t.0 as usize].tapped = true;
            g.objects[t.0 as usize].damage = 1;
            let c = hand(&mut g, 0, name);
            for cards in 0..4 {
                for lands in 0..=5 {
                    let mut h = g.clone();
                    for _ in 0..cards {
                        graveyard(&mut h, 0, "Plains");
                    }
                    leave(&mut h, 0, &[(land, lands)]);
                    let offered = h.legal_actions();
                    for a in offered {
                        let mut after = h.clone();
                        act(&mut after, a);
                        let at = format!("{a:?}: {name}, {cards} cards, {lands} lands, {n} seats");
                        let same = after.pending == h.pending
                            && after.items.len() == h.items.len()
                            && after.battlefield == h.battlefield
                            && after.players[0].hand == h.players[0].hand
                            && after.players[0].graveyard == h.players[0].graveyard;
                        assert!(!same, "nothing happened: {at}");
                        if a == Action::Cast(c) {
                            assert!(!after.legal_actions().is_empty(), "{at}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn delve_of_a_spell_with_one_price_is_as_it_was() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, far(n), "Charix, the Raging Isle"); // no targets: no tax
        let c = hand(&mut g, 0, "Treasure Cruise"); // {7}{U}
        for _ in 0..5 {
            graveyard(&mut g, 0, "Plains");
        }
        leave(&mut g, 0, &[("Island", 1), ("Plains", 4)]);
        act(&mut g, Action::Cast(c));
        assert_eq!(g.legal_actions(), (3..6).map(Action::Amount).collect::<Vec<_>>());
        let mut g = multi(n);
        put(&mut g, 0, "Teval, Arbiter of Virtue");
        put(&mut g, 0, "Merfolk Looter");
        let c = hand(&mut g, 0, "Murder"); // {1}{B}{B}
        graveyard(&mut g, 0, "Plains");
        graveyard(&mut g, 0, "Plains");
        act(&mut g, Action::Cast(c));
        assert_eq!(g.legal_actions(), vec![Action::Amount(0), Action::Amount(1)]);
    }
}

#[test]
fn luminous_rebuke_with_two_lands_and_one_card_to_delve_can_be_finished() {
    // The case that stopped a game: {1}{W} at a tapped creature, {4}{W} at any other.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Teval, Arbiter of Virtue");
        let angel = put(&mut g, far(n), "Serra Angel");
        let c = hand(&mut g, 0, "Luminous Rebuke");
        let exiled = graveyard(&mut g, 0, "Plains");
        leave(&mut g, 0, &[("Plains", 2)]);
        assert!(!can(&g, Action::Cast(c)), "nothing is tapped");
        g.objects[angel.0 as usize].tapped = true;
        assert!(can(&g, Action::Cast(c)));
        act(&mut g, Action::Cast(c));
        assert!(
            matches!(g.decision, Some(Decision::ChooseDelve { .. })),
            "{:?}",
            g.decision
        );
        assert_eq!(g.legal_actions(), vec![Action::Amount(0), Action::Amount(1)]);
        for delved in [0, 1] {
            let mut h = g.clone();
            act(&mut h, Action::Amount(delved));
            // Only the target it can be paid for with: Teval is untapped.
            assert_eq!(h.legal_actions(), vec![Action::Target(obj(angel))]);
            act(&mut h, Action::Target(obj(angel)));
            assert_eq!(lands_untapped(&h, 0), delved as usize, "{delved} cards");
            let to = if delved == 1 { Zone::Exile } else { Zone::Graveyard };
            assert_eq!(zone(&h, exiled), to);
            settle(&mut h);
            assert_eq!(zone(&h, angel), Zone::Graveyard);
        }
    }
}

#[test]
fn an_overloaded_spell_has_no_target_to_pay_for() {
    // Charix is the plain spell's only target; an overloaded spell doesn't pay his tax.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Teval, Arbiter of Virtue");
        let charix = put(&mut g, far(n), "Charix, the Raging Isle");
        let c = hand(&mut g, 0, "Blustersquall"); // {U}, overload {3}{U}
        graveyard(&mut g, 0, "Plains");
        leave(&mut g, 0, &[("Island", 3)]);
        act(&mut g, Action::CastAlternative(c));
        assert_eq!(g.legal_actions(), vec![Action::Amount(1)]);
        act(&mut g, Action::Amount(1));
        assert_eq!((zone(&g, c), lands_untapped(&g, 0)), (Zone::Stack, 0));
        settle(&mut g);
        assert!(g.obj(charix).tapped);
    }
}
