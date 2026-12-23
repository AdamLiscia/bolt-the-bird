//! Cards push 4, lane bugs79: each emblem with "Creatures you control get +2/+2" counts (Vivien Reid;
//! Elspeth, Sun's Champion), and the loyalty counter a planeswalker's own ability puts on it goes
//! through every counter replacement (Lae'zel, Doubling Season, Vorinclex), at two and four seats.
//! Helpers copied from tests/w4_c_want2.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, PlayerId, Step, Target, Zone};
use common::act;

const VIVIEN: &str = "Vivien Reid";
const ELSPETH: &str = "Elspeth, Sun's Champion";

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
