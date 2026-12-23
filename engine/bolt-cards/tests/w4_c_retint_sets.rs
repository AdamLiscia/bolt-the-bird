//! Cards push 4, lane tokens, part 2, A2: shared tokens in their printed colours, each made by its cards
//! (handoff/push4/core_changed_cards_retint3.txt).
use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Pending, Step, Target, Zone};

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLACK_GREEN: [bool; 5] = [false, false, true, false, true];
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
fn foundations_sage_makes_a_black_and_green_insect() {
    let mut g = table("FDN");
    let sage = put(&mut g, "FDN", 0, "Infestation Sage");
    let stab = g.add_card(0, cid("FDN", "Stab"), Zone::Hand);
    act(&mut g, Action::Cast(stab));
    act(&mut g, Action::Target(Target::Object(sage)));
    settle(&mut g);
    check(&g, "Insect", 1, BLACK_GREEN, (1, 1), "Infestation Sage");
}

#[test]
fn foundations_ajani_makes_white_cats() {
    let mut g = table("FDN");
    let ajani = put(&mut g, "FDN", 0, "Ajani, Caller of the Pride");
    g.objects[ajani.0 as usize].loyalty = 8;
    g.players[0].life = 3;
    act(&mut g, Action::Loyalty(ajani, 2));
    settle(&mut g);
    check(&g, "Cat", 3, WHITE, (2, 2), "Ajani");
}

#[test]
fn bloomburrow_commander_cats_are_green() {
    let mut g = table("BLC");
    put(&mut g, "BLC", 0, "Jolrael, Mwonvuli Recluse");
    let h = g.add_card(0, cid("BLC", "Harmonize"), Zone::Hand); // draws three: the second makes a Cat
    act(&mut g, Action::Cast(h));
    settle(&mut g);
    check(&g, "Cat", 1, GREEN, (2, 2), "Jolrael");

    let mut g = table("BLC");
    let chariot = g.add_card(0, cid("BLC", "Esika's Chariot"), Zone::Hand);
    act(&mut g, Action::Cast(chariot));
    settle(&mut g);
    check(&g, "Cat", 2, GREEN, (2, 2), "Esika's Chariot");
}

/// The per-set colours touch only the tokens listed here: every other token of every set is exactly its
/// `token_defs` definition, and a set without an entry has them all.
#[test]
fn per_set_colours_change_nothing_else() {
    let listed: &[(&str, usize, [bool; 5])] = &[
        ("FDN", 0, BLACK_GREEN), // Insect 1/1 flying
        ("FDN", 22, WHITE),      // Cat 2/2
        ("CMD", 0, BLACK_GREEN), // Insect 1/1 flying
        ("CMD", 22, GREEN),      // Cat 2/2
        ("BLC", 22, GREEN),      // Cat 2/2
    ];
    let shared = bolt_cards::scripts::token_defs();
    for code in ["FDN", "TDM", "BLC", "CMD"] {
        let s = set(code).unwrap();
        let base = s.card_count();
        assert_eq!(s.n_tokens, shared.len());
        let egg = bolt_cards::scripts::Tokens::starting_at(base).dragon_egg;
        for (i, want) in shared.iter().enumerate() {
            let mut want = want.clone();
            let mut got = s.defs[base + i].clone();
            if let Some(x) = listed.iter().find(|x| (x.0, x.1) == (code, i)) {
                assert_ne!(want.colors, x.2, "{code} token {i}: the entry changes it");
                want.colors = x.2;
            }
            if base + i == egg {
                // `CardSet::load` gives the Dragon Egg its "create a Dragon" trigger in every set.
                got.triggers.pop();
            }
            assert_eq!(format!("{got:?}"), format!("{want:?}"), "{code} token {i}");
        }
    }
}
