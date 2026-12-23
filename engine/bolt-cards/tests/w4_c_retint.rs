//! Cards push 4, lane tokens, part 2: shared tokens in their printed colours, each made by its cards
//! (handoff/push4/core_changed_cards_retint2.txt).
use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};

const GREEN: [bool; 5] = [false, false, false, false, true];

fn cid(code: &str, name: &str) -> usize {
    set(code)
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in {code}"))
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, code: &str, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(code, name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Two players on the set `code`, five of each basic land each, at player 0's first main phase.
fn table(code: &str) -> Game {
    let mut g = Game::empty(set(code).unwrap().defs.clone(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, cid(code, "Plains"), Zone::Library);
        }
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, code, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Passes until the stack is empty, answering targets and decisions with yes, else the first choice.
fn settle(g: &mut Game) {
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => {
                let l = g.legal_actions();
                if l.contains(&Action::Yes) {
                    Action::Yes
                } else {
                    l[0]
                }
            }
            _ if g.items.is_empty() && g.triggered.is_empty() => return,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// Player 0 attacks player 1 with `attackers`; the attack triggers resolve.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

/// Player 0's tokens named `name`: `n` of them, each `colors` and `pt`.
fn check(g: &Game, name: &str, n: usize, colors: [bool; 5], pt: (i32, i32), what: &str) {
    let t: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect();
    assert_eq!(t.len(), n, "{what}: how many");
    for x in t {
        assert_eq!(g.colors_of(x), colors, "{what}: colours");
        assert_eq!((g.power(x), g.toughness(x)), pt, "{what}: size");
        assert!(g.types_of(x).creature, "{what}: a creature");
    }
}

#[test]
fn wrenn_and_sevens_treefolk_is_green() {
    let mut g = table("CMD");
    let w = put(&mut g, "CMD", 0, "Wrenn and Seven");
    g.objects[w.0 as usize].loyalty = 5;
    act(&mut g, Action::Loyalty(w, 2));
    settle(&mut g);
    check(&g, "Treefolk", 1, GREEN, (25, 25), "Wrenn and Seven");
}

#[test]
fn forest_dryads_are_green() {
    let mut g = table("CMD");
    let woods = g.add_card(0, cid("CMD", "Awaken the Woods"), Zone::Hand);
    act(&mut g, Action::CastX(woods, 2));
    settle(&mut g);
    check(&g, "Forest Dryad", 2, GREEN, (1, 1), "Awaken the Woods");

    let mut g = table("CMD");
    let staff = put(&mut g, "CMD", 0, "Staff of Titania");
    let bears = put(&mut g, "CMD", 0, "Grizzly Bears");
    act(&mut g, Action::Activate(staff, 0));
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    attack(&mut g, &[bears]);
    check(&g, "Forest Dryad", 1, GREEN, (1, 1), "Staff of Titania");
}

#[test]
fn nissas_ashaya_is_green() {
    // The land that enters with seven or more turns Nissa over; then her -2 makes Ashaya.
    let mut g = table("CMD");
    let nissa = put(&mut g, "CMD", 0, "Nissa, Vastwood Seer // Nissa, Sage Animist");
    let forest = g.add_card(0, cid("CMD", "Forest"), Zone::Hand);
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!(g.def_of(nissa).name, "Nissa, Sage Animist");
    act(&mut g, Action::Loyalty(nissa, 1));
    settle(&mut g);
    check(
        &g,
        "Ashaya, the Awoken World",
        1,
        GREEN,
        (4, 4),
        "Nissa, Sage Animist",
    );
}
