//! Cards push 4, lane tokens, part 2, B: shared tokens in their printed colours, each made by its cards
//! (handoff/push4/core_changed_cards_retint4.txt).
use bolt_cards::set;
use bolt_core::{Action, Game, Keywords, ObjId, Pending, Step, Target, Zone};

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLUE: [bool; 5] = [false, true, false, false, false];
const BLACK: [bool; 5] = [false, false, true, false, false];
const BLACK_GREEN: [bool; 5] = [false, false, true, false, true];
const GREEN_WHITE: [bool; 5] = [true, false, false, false, true];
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

/// Player 0's attackers' combat damage, unblocked, its triggers answered yes.
fn combat_damage(g: &mut Game) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        match g.pending {
            Pending::DeclareBlockers(_) => act(g, Action::FinishBlocks),
            Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => {
                act(g, Action::PassPriority)
            }
            _ => settle(g),
        }
    }
}

#[test]
fn infestation_sages_insect_is_black_and_green_and_scouring_swarms_is_black() {
    let mut g = table("CMD");
    let sage = put(&mut g, "CMD", 0, "Infestation Sage");
    let stab = g.add_card(0, cid("CMD", "Stab"), Zone::Hand);
    act(&mut g, Action::Cast(stab));
    act(&mut g, Action::Target(Target::Object(sage)));
    settle(&mut g);
    check(&g, "Insect", 1, BLACK_GREEN, (1, 1), "Infestation Sage");

    let mut g = table("CMD");
    put(&mut g, "CMD", 0, "Scouring Swarm");
    let orb = put(&mut g, "CMD", 0, "Zuran Orb");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(o, _) | Action::ActivateWith(o, _, _) if *o == orb))
        .expect("Zuran Orb's ability");
    act(&mut g, a);
    settle(&mut g);
    check(&g, "Insect", 1, BLACK, (1, 1), "Scouring Swarm");
    let insect = g.permanents(0).find(|&x| g.is_token(x)).expect("the Insect");
    assert!(g.obj(insect).tapped);
    assert!(g.keywords(insect).has(Keywords::FLYING));
}

#[test]
fn ajanis_cats_are_white_and_jolraels_and_esikas_are_green() {
    let mut g = table("CMD");
    let ajani = put(&mut g, "CMD", 0, "Ajani, Caller of the Pride");
    g.objects[ajani.0 as usize].loyalty = 8;
    g.players[0].life = 3;
    act(&mut g, Action::Loyalty(ajani, 2));
    settle(&mut g);
    check(&g, "Cat", 3, WHITE, (2, 2), "Ajani");

    let mut g = table("CMD");
    put(&mut g, "CMD", 0, "Jolrael, Mwonvuli Recluse");
    let h = g.add_card(0, cid("CMD", "Harmonize"), Zone::Hand); // draws three: the second makes a Cat
    act(&mut g, Action::Cast(h));
    settle(&mut g);
    check(&g, "Cat", 1, GREEN, (2, 2), "Jolrael");

    let mut g = table("CMD");
    let chariot = g.add_card(0, cid("CMD", "Esika's Chariot"), Zone::Hand);
    act(&mut g, Action::Cast(chariot));
    settle(&mut g);
    check(&g, "Cat", 2, GREEN, (2, 2), "Esika's Chariot");
}

#[test]
fn sharding_sphinxs_thopter_is_blue() {
    let mut g = table("CMD");
    let sphinx = put(&mut g, "CMD", 0, "Sharding Sphinx");
    attack(&mut g, &[sphinx]);
    combat_damage(&mut g);
    check(&g, "Thopter", 1, BLUE, (1, 1), "Sharding Sphinx");
    let t = g.permanents(0).find(|&x| g.is_token(x)).expect("the Thopter");
    assert!(g.types_of(t).artifact);
    assert!(g.keywords(t).has(Keywords::FLYING));
}

#[test]
fn rhyss_elf_warrior_is_green_and_white() {
    let mut g = table("CMD");
    let rhys = put(&mut g, "CMD", 0, "Rhys the Redeemed");
    act(&mut g, Action::Activate(rhys, 0));
    settle(&mut g);
    check(&g, "Elf Warrior", 1, GREEN_WHITE, (1, 1), "Rhys the Redeemed");
}

/// The other cards that make these tokens keep the shared ones, in their old colours.
#[test]
fn the_shared_thopter_and_elf_warrior_are_unchanged() {
    let cmd = set("CMD").unwrap();
    let t = bolt_cards::scripts::Tokens::starting_at(cmd.card_count());
    assert_eq!(cmd.defs[t.thopter].colors, [false; 5]);
    assert_eq!(cmd.defs[t.elf_warrior].colors, GREEN);
}
