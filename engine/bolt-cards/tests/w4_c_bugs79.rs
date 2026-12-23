//! Cards push 4, lane bugs79: each emblem with "Creatures you control get +2/+2" counts (Vivien Reid;
//! Elspeth, Sun's Champion), and the loyalty counter a planeswalker's own ability puts on it goes
//! through every counter replacement (Lae'zel, Doubling Season, Vorinclex), as every other loyalty
//! counter an effect puts, at two and four seats.
//! Helpers copied from tests/w4_c_want2.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, PlayerId, Step, Target, Zone};
use common::act;

const VIVIEN: &str = "Vivien Reid";
const ELSPETH: &str = "Elspeth, Sun's Champion";
const AJANI: &str = "Ajani Resolute";
const LAEZEL: &str = "Lae'zel, Vlaakith's Champion";
const VORINCLEX: &str = "Vorinclex, Monstrous Raider";

const SEATS: [usize; 2] = [2, 4];

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn table(n: usize) -> Game {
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
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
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
fn put(g: &mut Game, p: PlayerId, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: PlayerId, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Resolves everything on the stack; a choice of a target or permanent takes `want` if it's offered,
/// else the first legal answer.
fn settle(g: &mut Game, want: Option<ObjId>) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => {
                let l = g.legal_actions();
                want.into_iter()
                    .flat_map(|x| [Action::Target(Target::Object(x)), Action::Pick(x)])
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            }
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// Activates loyalty ability `n` of `id` and resolves everything.
fn loyalty(g: &mut Game, id: ObjId, n: usize) {
    act(g, Action::Loyalty(id, n));
    settle(g, None);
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
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

/// Seat `q`'s next first main phase, with priority.
fn main_of(g: &mut Game, q: PlayerId) {
    advance(g, |g| {
        g.active == q && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

fn size(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Seat `p` gets `name`'s emblem: its third ability, for all its loyalty.
fn emblem(g: &mut Game, p: PlayerId, name: &str, cost: i32) {
    let w = walker(g, p, name, cost);
    let before = g.emblems.len();
    loyalty(g, w, 2);
    assert_eq!(g.emblems.len(), before + 1, "{name}'s emblem");
    assert_ne!(g.obj(w).zone, Zone::Battlefield, "{name} has no loyalty left");
}

// ---- Emblems (CR 114.4: "Abilities of emblems function in the command zone.") ----

/// "You get an emblem with 'Creatures you control get +2/+2 and have vigilance, trample, and
/// indestructible.'": two emblems have two such abilities (CR 613.4c), +4/+4.
#[test]
fn each_vivien_emblem_counts() {
    for n in SEATS {
        let mut g = table(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        emblem(&mut g, 0, VIVIEN, 8);
        assert_eq!(size(&g, mine), (4, 4), "{n} seats: one emblem");
        emblem(&mut g, 0, VIVIEN, 8);
        assert_eq!(size(&g, mine), (6, 6), "{n} seats: two emblems");
        assert_eq!(size(&g, theirs), (2, 2), "{n} seats: another player's creature");
        let k = g.keywords(mine);
        assert!(
            k.has(Keywords::VIGILANCE) && k.has(Keywords::TRAMPLE) && k.has(Keywords::INDESTRUCTIBLE),
            "{n} seats"
        );
        assert!(!k.has(Keywords::FLYING), "{n} seats");
        assert!(!g.keywords(theirs).has(Keywords::TRAMPLE), "{n} seats");
    }
}

/// "You get an emblem with 'Creatures you control get +2/+2 and have flying.'"
#[test]
fn each_elspeth_emblem_counts() {
    for n in SEATS {
        let mut g = table(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        emblem(&mut g, 0, ELSPETH, 7);
        assert_eq!(size(&g, mine), (4, 4), "{n} seats: one emblem");
        emblem(&mut g, 0, ELSPETH, 7);
        assert_eq!(size(&g, mine), (6, 6), "{n} seats: two emblems");
        assert!(g.keywords(mine).has(Keywords::FLYING), "{n} seats");
        assert!(!g.keywords(mine).has(Keywords::TRAMPLE), "{n} seats");
        // A creature that comes later, too.
        let late = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(size(&g, late), (6, 6), "{n} seats");
    }
}

/// Vivien's and Elspeth's emblems add up, and each player's emblems count for their own creatures.
#[test]
fn vivien_and_elspeth_emblems_add_up_for_their_owner() {
    for n in SEATS {
        let mut g = table(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        emblem(&mut g, 0, VIVIEN, 8);
        emblem(&mut g, 0, ELSPETH, 7);
        assert_eq!(size(&g, mine), (6, 6), "{n} seats");
        assert!(g.keywords(mine).has(Keywords::FLYING) && g.keywords(mine).has(Keywords::TRAMPLE));
        main_of(&mut g, n - 1);
        emblem(&mut g, n - 1, ELSPETH, 7);
        assert_eq!(size(&g, theirs), (4, 4), "{n} seats");
        assert_eq!(size(&g, mine), (6, 6), "{n} seats");
    }
}

// ---- A loyalty counter from the planeswalker's own ability (CR 614.1a, 616.1) ----
//
// Ajani Resolute: "Whenever you gain life, put a loyalty counter on Ajani. / 0: You gain 1 life."
// Lae'zel: "If you would put one or more counters on a creature or planeswalker you control or on
// yourself, put that many plus one of each of those kinds of counters on that permanent or player
// instead."
// Vorinclex: "If you would put one or more counters on a permanent or player, put twice that many of
// each of those kinds of counters on that permanent or player instead. / If an opponent would put one
// or more counters on a permanent or player, they put half that many of each of those kinds of
// counters on that permanent or player instead, rounded down."

/// The loyalty counters seat 0's Ajani gets from gaining life once, with `mine` on seat 0's side and
/// each of `theirs` on that seat's.
fn counters_on_ajani(n: usize, mine: &[&str], theirs: &[(PlayerId, &str)]) -> i32 {
    let mut g = table(n);
    let ajani = walker(&mut g, 0, AJANI, 5);
    for name in mine {
        put(&mut g, 0, name);
    }
    for &(p, name) in theirs {
        put(&mut g, p, name);
    }
    loyalty(&mut g, ajani, 0);
    assert_eq!(g.players[0].life, 41, "{n} seats");
    g.obj(ajani).loyalty - 5
}

#[test]
fn your_lae_zel_adds_one_loyalty_counter() {
    for n in SEATS {
        assert_eq!(counters_on_ajani(n, &[], &[]), 1, "{n} seats: neither");
        assert_eq!(counters_on_ajani(n, &[LAEZEL], &[]), 2, "{n} seats");
        assert_eq!(
            counters_on_ajani(n, &[], &[(n - 1, LAEZEL)]),
            1,
            "{n} seats: another player's Lae'zel"
        );
    }
}

#[test]
fn your_vorinclex_doubles_the_loyalty_counter() {
    for n in SEATS {
        assert_eq!(counters_on_ajani(n, &[VORINCLEX], &[]), 2, "{n} seats");
    }
}

/// Half of one, rounded down, is none.
#[test]
fn an_opponents_vorinclex_halves_the_loyalty_counter() {
    for n in SEATS {
        let v = (n - 1, VORINCLEX);
        assert_eq!(counters_on_ajani(n, &[], &[v]), 0, "{n} seats");
        assert_eq!(counters_on_ajani(n, &[LAEZEL], &[v]), 1, "{n} seats: half of two");
        assert_eq!(
            counters_on_ajani(n, &["Doubling Season", LAEZEL], &[v]),
            2,
            "{n} seats: half of four"
        );
    }
    // Two opponents' Vorinclexes each halve.
    let both = [(1, VORINCLEX), (3, VORINCLEX)];
    assert_eq!(counters_on_ajani(4, &["Doubling Season", LAEZEL], &both), 1);
}

/// The order the engine uses for every other counter: plus one first, then the doublers.
#[test]
fn the_loyalty_counters_replacements_combine() {
    for n in SEATS {
        assert_eq!(counters_on_ajani(n, &["Doubling Season"], &[]), 2, "{n} seats");
        assert_eq!(
            counters_on_ajani(n, &["Doubling Season", LAEZEL], &[]),
            4,
            "{n} seats"
        );
        assert_eq!(
            counters_on_ajani(n, &["Doubling Season", LAEZEL, VORINCLEX], &[]),
            8,
            "{n} seats"
        );
    }
}

/// All Will Be One: "Whenever you put one or more counters on a permanent or player": none were put.
#[test]
fn no_counter_put_is_no_counter_seen() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, AJANI, 5);
        put(&mut g, 0, "All Will Be One");
        let v = put(&mut g, n - 1, VORINCLEX);
        loyalty(&mut g, ajani, 0);
        assert_eq!(g.obj(ajani).loyalty, 5, "{n} seats");
        assert_eq!(g.obj(v).damage, 0, "{n} seats");
        assert!((1..n).all(|q| g.players[q].life == 40), "{n} seats");
    }
}

/// A card that was there before: "Whenever you draw a card, put a loyalty counter on Teferi. / 0: Draw
/// a card."
#[test]
fn teferi_gets_lae_zels_counter_too() {
    for n in SEATS {
        let mut g = table(n);
        let teferi = walker(&mut g, 0, "Teferi, Temporal Pilgrim", 4);
        put(&mut g, 0, LAEZEL);
        loyalty(&mut g, teferi, 0);
        assert_eq!(g.obj(teferi).loyalty, 6, "{n} seats");
    }
}

// ---- The other effects that put loyalty counters ----

/// `run` in games with and without the cards that change counters: it returns how many loyalty
/// counters seat 0 put on a planeswalker of theirs, `k` without any of them.
fn with_each_replacement(k: i32, run: impl Fn(&mut Game) -> i32) {
    let season = "Doubling Season";
    for n in SEATS {
        let cases: [(&[&str], &[&str], i32); 8] = [
            (&[], &[], k),
            (&[LAEZEL], &[], k + 1),
            (&[VORINCLEX], &[], 2 * k),
            (&[season], &[], 2 * k),
            (&[season, LAEZEL], &[], 2 * (k + 1)),
            (&[season, LAEZEL, VORINCLEX], &[], 4 * (k + 1)),
            (&[], &[LAEZEL], k),
            (&[], &[VORINCLEX], k / 2),
        ];
        for (mine, theirs, want) in cases {
            let mut g = table(n);
            for name in mine {
                put(&mut g, 0, name);
            }
            for name in theirs {
                put(&mut g, n - 1, name);
            }
            assert_eq!(run(&mut g), want, "{n} seats, yours {mine:?}, theirs {theirs:?}");
        }
    }
}

/// Seat 0 casts `name` (at `target`) and everything resolves.
fn cast(g: &mut Game, name: &str, target: ObjId) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Hand);
    act(g, Action::Cast(c));
    settle(g, Some(target));
    c
}

/// "Whenever equipped creature deals combat damage during your turn, put that many loyalty counters on
/// The Aetherspark."
#[test]
fn the_aethersparks_counters_are_replaced() {
    with_each_replacement(2, |g| {
        let spark = walker(g, 0, "The Aetherspark", 4);
        let bears = put(g, 0, "Grizzly Bears");
        let zcc = g.obj(bears).zcc;
        g.objects[spark.0 as usize].attached_to = Some((bears, zcc));
        advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let attack = if g.multi_combat {
            Action::AttackPlayer(bears, g.n_players() - 1)
        } else {
            Action::Attack(bears)
        };
        act(g, attack);
        act(g, Action::FinishAttacks);
        advance(g, |g| g.step == Step::Main2);
        g.obj(spark).loyalty - 4
    });
}

/// "Whenever a creature you control dies, put a loyalty counter on each planeswalker you control."
#[test]
fn way_of_the_necromancers_counters_are_replaced() {
    with_each_replacement(1, |g| {
        put(g, 0, "Way of the Necromancer");
        let vivien = walker(g, 0, VIVIEN, 5);
        let theirs = walker(g, 1, VIVIEN, 5);
        let bears = put(g, 0, "Grizzly Bears");
        cast(g, "Murder", bears);
        assert_eq!(g.obj(theirs).loyalty, 5);
        g.obj(vivien).loyalty - 5
    });
}

/// "Put a +1/+1 counter on each creature you control and a loyalty counter on each other planeswalker
/// you control."
#[test]
fn ajani_the_greathearteds_counters_are_replaced() {
    with_each_replacement(1, |g| {
        let ajani = walker(g, 0, "Ajani, the Greathearted", 5);
        let vivien = walker(g, 0, VIVIEN, 5);
        loyalty(g, ajani, 1);
        assert_eq!(g.obj(ajani).loyalty, 3);
        g.obj(vivien).loyalty - 5
    });
}

/// The Wolf's "When this token dies, put a loyalty counter on each Garruk you control."
#[test]
fn garruks_wolves_counters_are_replaced() {
    with_each_replacement(1, |g| {
        let garruk = walker(g, 0, "Garruk, Cursed Huntsman", 5);
        let vivien = walker(g, 0, VIVIEN, 5);
        loyalty(g, garruk, 0);
        let wolf = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Wolf");
        cast(g, "Murder", wolf.expect("a Wolf"));
        assert_eq!(g.obj(vivien).loyalty, 5);
        g.obj(garruk).loyalty - 5
    });
}

/// "Each of them enters with an additional +1/+1 counter on it if it's a creature and an additional
/// loyalty counter on it if it's a planeswalker." One event with its own loyalty (CR 306.5b): Vivien's 5
/// and the 1 together.
#[test]
fn semesters_ends_loyalty_counter_is_replaced_with_the_others() {
    with_each_replacement(6, |g| {
        let vivien = walker(g, 0, VIVIEN, 2);
        let c = g.add_card(0, cid("Semester's End"), Zone::Hand);
        act(g, Action::Cast(c));
        act(g, Action::Target(Target::Object(vivien)));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(g, Action::No);
        }
        settle(g, None);
        assert_eq!(g.obj(vivien).zone, Zone::Exile);
        advance(g, |g| g.step == Step::End);
        assert_eq!(g.obj(vivien).zone, Zone::Battlefield);
        g.obj(vivien).loyalty
    });
}

/// Spark Double: "it enters with an additional loyalty counter on it if it's a planeswalker".
#[test]
fn spark_doubles_loyalty_counters_are_replaced() {
    with_each_replacement(6, |g| {
        let vivien = walker(g, 0, VIVIEN, 2);
        let spark = cast(g, "Spark Double", vivien);
        assert_eq!(g.def_of(spark).name, VIVIEN);
        g.obj(spark).loyalty
    });
}

// ---- A planeswalker that left and came back (CR 400.7) ----

/// With an ability of seat 0's `id` on the stack, seat 0 casts Shock, and Displacer Kitten's trigger
/// ("exile up to one target nonland permanent you control, then return that card to the
/// battlefield") exiles `id` and returns it. Then everything resolves.
fn blink_in_response(g: &mut Game, id: ObjId) {
    put(g, 0, "Displacer Kitten");
    let before = g.obj(id).zcc;
    assert!(!g.items.is_empty(), "the ability is on the stack");
    let shock = g.add_card(0, cid("Shock"), Zone::Hand);
    act(g, Action::Cast(shock));
    act(g, Action::Target(Target::Player(1)));
    settle(g, Some(id));
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
    assert_ne!(g.obj(id).zcc, before, "a new object");
}

/// "Whenever you gain life, put a loyalty counter on Ajani.": not on the Ajani who came back.
#[test]
fn a_blinked_ajani_gets_no_counter_from_the_old_ones_trigger() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, AJANI, 2);
        act(&mut g, Action::Loyalty(ajani, 0));
        advance(&mut g, |g| {
            g.players[0].life == 41 && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        blink_in_response(&mut g, ajani);
        assert_eq!(Some(g.obj(ajani).loyalty), g.def_of(ajani).loyalty, "{n} seats");
        // His own trigger still works.
        loyalty(&mut g, ajani, 0);
        assert_eq!(
            Some(g.obj(ajani).loyalty - 1),
            g.def_of(ajani).loyalty,
            "{n} seats"
        );
    }
}

/// "Put that many loyalty counters on The Aetherspark.": not on the one that came back.
#[test]
fn a_blinked_aetherspark_gets_no_counters_from_the_old_ones_trigger() {
    for n in SEATS {
        let mut g = table(n);
        let spark = walker(&mut g, 0, "The Aetherspark", 2);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let zcc = g.obj(bears).zcc;
        g.objects[spark.0 as usize].attached_to = Some((bears, zcc));
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let attack = if g.multi_combat {
            Action::AttackPlayer(bears, 1)
        } else {
            Action::Attack(bears)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| {
            g.players[1].life == 38 && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        blink_in_response(&mut g, spark);
        assert_eq!(Some(g.obj(spark).loyalty), g.def_of(spark).loyalty, "{n} seats");
    }
}

// ---- A clone that enters as a planeswalker (CR 306.5b, 707.5) ----

/// "You may have this creature enter as a copy of any nonland permanent on the battlefield." It enters
/// with the copied planeswalker's printed loyalty in counters, not with what's left on it.
#[test]
fn clever_impersonators_loyalty_counters_are_replaced() {
    with_each_replacement(5, |g| {
        let vivien = walker(g, 1, VIVIEN, 2);
        let clone = cast(g, "Clever Impersonator", vivien);
        assert_eq!(g.def_of(clone).name, VIVIEN);
        g.obj(clone).loyalty
    });
}

/// Waxen Shapethief put onto the battlefield without being cast, as a copy of an artifact planeswalker
/// (Mirror Box: "The 'legend rule' doesn't apply to permanents you control.").
#[test]
fn a_reanimated_clones_loyalty_counters_are_replaced() {
    with_each_replacement(4, |g| {
        put(g, 0, "Mirror Box");
        let spark = walker(g, 0, "The Aetherspark", 2);
        let clone = g.add_card(0, cid("Waxen Shapethief"), Zone::Graveyard);
        let c = g.add_card(0, cid("Reanimate"), Zone::Hand);
        act(g, Action::Cast(c));
        act(g, Action::Target(Target::Object(clone)));
        settle(g, Some(spark));
        assert_eq!(g.obj(clone).zone, Zone::Battlefield);
        assert_eq!(g.def_of(clone).name, "The Aetherspark");
        g.obj(clone).loyalty
    });
}
