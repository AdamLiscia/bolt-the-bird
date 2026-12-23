//! Cards push 4, core lane cmdr3: eleven precon commanders (game/w4c_cmdr3.rs, scripts/w4_c_cmdr3.rs), each at 2
//! and 4 seats and cast from the command zone with its tax. Helpers copied from tests/w3_c_o.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaCost, ObjId, Pending, Step, Target, Zone,
};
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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
fn every_lane_w4_c_cmdr3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_CMDR3_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

/// Attacks `q` with each of `who`, then finishes declaring.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    to_attacks(g);
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    let lands = g.permanents(p).filter(|&x| g.types_of(x).land && g.obj(x).tapped);
    lands.count()
}

/// How many more of `p`'s lands are tapped after `f`.
fn paid(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> usize {
    let before = tapped_lands(g, p);
    f(g);
    tapped_lands(g, p) - before
}

fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn kind(g: &Game) -> String {
    let d = g.decision.as_ref().map(|d| format!("{d:?}")).unwrap_or_default();
    d.split([' ', '{']).next().unwrap_or("").to_string()
}

/// Casts `spell` from player `p`'s hand at `t`, resolving only it (and what it triggers).
fn cast_at(g: &mut Game, p: usize, spell: &str, t: Target) {
    let c = hand(g, p, spell);
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    settle(g);
}

/// Passes until player `p`'s next `step` of a later turn, with nothing on the stack.
fn step_of(g: &mut Game, p: usize, step: Step) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && g.active == p
            && g.step == step
            && g.items.is_empty()
            && g.pending == Pending::Priority(p)
    });
}

// ---- From the command zone ----

/// Each one cast from the command zone, then again after dying: {2} more (CR 903.8), with the same
/// abilities.
#[test]
fn each_is_cast_from_the_command_zone_with_its_tax() {
    for (name, cost) in [
        ("Aminatou, Veil Piercer", 4),
        ("Olivia, Opulent Outlaw", 4),
        ("Yasmin Khan", 4),
        ("Sam, Loyal Attendant", 3),
        ("Abaddon the Despoiler", 5),
        ("Perrie, the Pulverizer", 4),
        ("Millicent, Restless Revenant", 7),
        ("Kathril, Aspect Warper", 5),
        ("Saheeli, the Gifted", 4),
        ("Daxos the Returned", 3),
        ("Marath, Will of the Wild", 3),
    ] {
        for n in [2, 4] {
            let (mut g, c) = from_command(n, name);
            assert_eq!(g.obj(c).zone, Zone::Command);
            let spent = paid(&mut g, 0, |g| cast_with(g, c, no_or_first));
            assert_eq!(
                (g.obj(c).zone, spent),
                (Zone::Battlefield, cost),
                "{name}, {n} seats"
            );
            if name == "Marath, Will of the Wild" {
                assert_eq!(g.obj(c).counters, 3);
            }
            g.move_card(c, Zone::Graveyard);
            assert_eq!(g.obj(c).zone, Zone::Command);
            settle(&mut g);
            untap_all(&mut g, 0);
            let spent = paid(&mut g, 0, |g| cast_with(g, c, no_or_first));
            assert_eq!(
                (g.obj(c).zone, spent),
                (Zone::Battlefield, cost + 2),
                "{name}, {n} seats"
            );
            if name == "Marath, Will of the Wild" {
                assert_eq!(g.obj(c).counters, 5, "the tax is mana spent to cast it");
            }
        }
    }
}

/// `game_n` with `name` as player 0's commander.
fn from_command(n: usize, name: &str) -> (Game, ObjId) {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { name } else { "Ms. Bumbleflower" })])
        .collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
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
    let c = g.commanders[0].unwrap();
    (g, c)
}

#[test]
fn who_can_be_the_other_commander() {
    let set = set("CMD").unwrap();
    let pair = |a: &str, b: &str| {
        let deck = vec![cid("Mountain"); 98];
        bolt_cards::commander_deck_problems_for(set, &[cid(a), cid(b)], &deck)
            .iter()
            .any(|p| p.contains("aren't partners"))
    };
    // Doctor's companion (CR 702.124m): the other is a Time Lord Doctor with no other creature type.
    assert!(!pair("Yasmin Khan", "The Thirteenth Doctor"));
    assert!(!pair("The Thirteenth Doctor", "Yasmin Khan"));
    assert!(pair("Yasmin Khan", "Daxos the Returned"));
    assert!(pair("The Thirteenth Doctor", "Daxos the Returned"));
    assert!(bolt_cards::can_be_commander(
        set.oracle_of(cid("Saheeli, the Gifted")).unwrap()
    ));
}

// ---- Aminatou, Veil Piercer ----

/// Aminatou in play, at player 0's upkeep with her surveil done and `card` on top of their library,
/// then passed on until something is asked or the draw step's priority.
fn first_draw(n: usize, card: &str) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let a = put(&mut g, 0, "Aminatou, Veil Piercer");
    step_of(&mut g, 0, Step::Upkeep);
    let c = g.add_card(0, cid(card), Zone::Library);
    while g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(c).zone, Zone::Hand);
    (g, a, c)
}

/// Reveals the card and passes until its miracle trigger resolves.
fn reveal(g: &mut Game) {
    assert_eq!(kind(g), "LpNsMiracleReveal");
    act(g, Action::Yes);
    assert_eq!(g.items.len(), 1);
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

#[test]
fn aminatou_surveils_two_on_her_controllers_upkeep_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Aminatou, Veil Piercer");
        let mut asked = Vec::new();
        for _ in 0..n {
            let now = g.turn;
            let mut guard = 0;
            while !(g.turn > now && g.step == Step::Draw) {
                guard += 1;
                assert!(guard < 500);
                if kind(&g) == "Surveil" && matches!(g.pending, Pending::Decide(_)) {
                    if asked.last() != Some(&(g.active, g.turn)) {
                        asked.push((g.active, g.turn));
                    }
                }
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    Pending::DeclareAttackers(_) => Action::FinishAttacks,
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
        }
        assert_eq!(asked.len(), 1, "{n} seats: {asked:?}");
        assert_eq!(asked[0].0, 0);
    }
}

#[test]
fn aminatou_gives_the_first_enchantment_drawn_miracle_for_four_less() {
    for n in [2, 4] {
        let (mut g, _, c) = first_draw(n, "Propaganda"); // {2}{U}
        reveal(&mut g);
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(c)) && l.contains(&Action::PassPriority));
        let spent = paid(&mut g, 0, |g| {
            act(g, Action::Cast(c));
            settle(g);
        });
        assert_eq!(
            (g.obj(c).zone, spent),
            (Zone::Battlefield, 1),
            "{{U}}, in the draw step"
        );
    }
}

#[test]
fn aminatou_miracle_can_be_declined_twice() {
    let (mut g, _, c) = first_draw(2, "Propaganda");
    act(&mut g, Action::No);
    assert!(g.items.is_empty());
    assert_eq!(g.obj(c).zone, Zone::Hand);
    let (mut g, _, c) = first_draw(2, "Propaganda");
    reveal(&mut g);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn aminatou_miracle_x_is_chosen_and_the_four_comes_off_it() {
    let (mut g, _, c) = first_draw(2, "The Meathook Massacre"); // {X}{B}{B}
    reveal(&mut g);
    let spent = paid(&mut g, 0, |g| {
        act(g, Action::CastX(c, 5));
        assert_eq!(g.items.last().map(|i| i.x), Some(5));
        settle(g);
    });
    assert_eq!(
        (g.obj(c).zone, spent),
        (Zone::Battlefield, 3),
        "X is 5: {{1}}{{B}}{{B}}"
    );
}

#[test]
fn aminatou_miracle_isnt_impending() {
    let (mut g, _, c) = first_draw(2, "Overlord of the Hauntwoods"); // {3}{G}{G}
    reveal(&mut g);
    let spent = paid(&mut g, 0, |g| {
        act(g, Action::Cast(c));
        settle(g);
    });
    assert_eq!((g.obj(c).zone, spent), (Zone::Battlefield, 2));
    assert_eq!(g.obj(c).time_counters, 0);
    assert!(g.types_of(c).creature);
}

#[test]
fn aminatou_miracle_casts_either_half_of_a_room() {
    // The {4} comes off the chosen half's cost, not both halves' together. CR 709.3a: "Only the chosen
    // half is evaluated to see if it can be cast." CR 709.3b: "While on the stack, only the
    // characteristics of the half being cast exist. The other half's characteristics are treated as
    // though they didn't exist."
    for (right, cost) in [(false, 1), (true, 2)] {
        let (mut g, _, c) = first_draw(2, "Dollmaker's Shop // Porcelain Gallery"); // {1}{W} // {4}{W}{W}
        reveal(&mut g);
        let a = if right {
            Action::CastOmen(c)
        } else {
            Action::Cast(c)
        };
        assert!(g.legal_actions().contains(&a));
        let spent = paid(&mut g, 0, |g| {
            act(g, a);
            settle(g);
        });
        assert_eq!(
            (g.obj(c).zone, spent),
            (Zone::Battlefield, cost),
            "right: {right}"
        );
    }
}

#[test]
fn aminatou_gives_nothing_else_miracle() {
    // Not a creature card, not an opponent's enchantment card, not the second card drawn.
    let (g, ..) = first_draw(2, "Grizzly Bears");
    assert_ne!(kind(&g), "LpNsMiracleReveal");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Aminatou, Veil Piercer");
        let q = far(n);
        step_of(&mut g, q, Step::Upkeep);
        let c = g.add_card(q, cid("Propaganda"), Zone::Library);
        while g.step == Step::Upkeep {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.obj(c).zone, Zone::Hand);
        assert_ne!(kind(&g), "LpNsMiracleReveal", "{n} seats");
        // Her controller's first card of that turn has it, drawn on the opponent's turn.
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let mine = scour(&mut g, q);
        assert_eq!(kind(&g), "LpNsMiracleReveal", "{n} seats");
        act(&mut g, Action::No);
        advance(&mut g, |g| {
            g.pending == Pending::Priority(0) && g.items.is_empty()
        });
        let second = scour(&mut g, q);
        assert_ne!(kind(&g), "LpNsMiracleReveal", "{n} seats");
        assert_eq!((g.obj(mine).zone, g.obj(second).zone), (Zone::Hand, Zone::Hand));
    }
}

/// Player 0 draws a Propaganda with Thought Scour (`q` mills two).
fn scour(g: &mut Game, q: usize) -> ObjId {
    let c = g.add_card(0, cid("Propaganda"), Zone::Library);
    let s = hand(g, 0, "Thought Scour");
    act(g, Action::Cast(s));
    act(g, Action::Target(Target::Player(q)));
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
    c
}

#[test]
fn aminatou_leaving_doesnt_stop_a_revealed_miracle() {
    // The trigger is on the stack by itself (CR 113.7a) and names the cost.
    let (mut g, a, c) = first_draw(2, "Propaganda");
    act(&mut g, Action::Yes);
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(kill));
    act(&mut g, Action::Target(Target::Object(a)));
    while g.obj(a).zone == Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    let spent = paid(&mut g, 0, |g| act(g, Action::Cast(c)));
    assert_eq!(spent, 1);
}

/// `first_draw` of a Propaganda ({2}{U}) whose definition `change` changes first: no scripted
/// enchantment has these costs yet.
fn first_draw_of(n: usize, change: impl Fn(&mut bolt_core::CardDef)) -> (Game, ObjId) {
    let mut g = multi(n);
    let mut defs = (*set("CMD").unwrap().defs).clone();
    change(&mut defs[cid("Propaganda")]);
    g.defs = std::sync::Arc::new(defs);
    put(&mut g, 0, "Aminatou, Veil Piercer");
    step_of(&mut g, 0, Step::Upkeep);
    let c = g.add_card(0, cid("Propaganda"), Zone::Library);
    while g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    reveal(&mut g);
    (g, c)
}

#[test]
fn aminatou_miracle_can_be_kicked() {
    // CR 118.9d: additional costs apply to a spell cast for an alternative cost.
    for n in [2, 4] {
        for (kicked, cost) in [(false, 1), (true, 3)] {
            let (mut g, c) = first_draw_of(n, |d| d.kicker = ManaCost::parse("{1}{W}"));
            let a = if kicked {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            };
            assert!(g.legal_actions().contains(&a));
            let spent = paid(&mut g, 0, |g| {
                act(g, a);
                assert_eq!(g.items.last().map(|i| i.kicked), Some(kicked));
                settle(g);
            });
            assert_eq!((g.obj(c).zone, spent), (Zone::Battlefield, cost), "{n} seats");
        }
        // Multikicker, any number of times.
        for kicks in [0, 2] {
            let (mut g, c) = first_draw_of(n, |d| d.mana_ext.multikicker = ManaCost::parse("{1}{W}"));
            let spent = paid(&mut g, 0, |g| {
                act(g, Action::CastX(c, kicks));
                settle(g);
            });
            let want = 1 + 2 * kicks as usize;
            assert_eq!((g.obj(c).zone, spent), (Zone::Battlefield, want), "{n} seats");
        }
    }
}

#[test]
fn aminatou_miracle_can_pay_squad() {
    for n in [2, 4] {
        let squad = |d: &mut bolt_core::CardDef| {
            d.mana_ext.w3c_f.squad = true;
            d.mana_ext.multikicker = ManaCost::parse("{1}{W}");
        };
        let (mut g, c) = first_draw_of(n, squad);
        assert!(g.legal_actions().contains(&Action::CastX(c, 0)));
        let spent = paid(&mut g, 0, |g| {
            act(g, Action::CastX(c, 2));
            settle(g);
        });
        assert_eq!((g.obj(c).zone, spent), (Zone::Battlefield, 5), "{n} seats");
    }
}

#[test]
fn aminatou_miracle_takes_a_defilers_additional_cost() {
    // Defiler of Vigor: "As an additional cost to cast green permanent spells, you may pay 2 life.
    // Those spells cost {G} less to cast if you paid life this way."
    for n in [2, 4] {
        for pay_life in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Aminatou, Veil Piercer");
            put(&mut g, 0, "Defiler of Vigor");
            step_of(&mut g, 0, Step::Upkeep);
            let c = g.add_card(0, cid("Enchantress's Presence"), Zone::Library); // {2}{G}
            while g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_)) {
                act(&mut g, Action::PassPriority);
            }
            reveal(&mut g);
            let before = life(&g)[0];
            let spent = paid(&mut g, 0, |g| {
                act(
                    g,
                    if pay_life {
                        Action::CastAlternative(c)
                    } else {
                        Action::Cast(c)
                    },
                );
                settle(g);
            });
            let want = if pay_life { (0, 2) } else { (1, 0) };
            assert_eq!((spent, before - life(&g)[0]), want, "{n} seats");
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
        }
    }
}

#[test]
fn aminatou_miracle_obeys_what_stops_spells() {
    // Gaddock Teeg: noncreature spells with mana value 4 or greater can't be cast.
    let mut g = multi(4);
    put(&mut g, 0, "Aminatou, Veil Piercer");
    put(&mut g, 2, "Gaddock Teeg");
    step_of(&mut g, 0, Step::Upkeep);
    let c = g.add_card(0, cid("Doubling Season"), Zone::Library); // mana value 5
    while g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    reveal(&mut g);
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn a_card_with_two_miracles_is_cast_for_the_one_you_choose() {
    // No enchantment card has miracle printed: Propaganda ({2}{U}) is given "Miracle {W}{W}{W}".
    for n in [2, 4] {
        for own in [true, false] {
            let (mut g, c) = first_draw_of(n, |d| d.lp_ns.miracle = ManaCost::parse("{W}{W}{W}"));
            let l = g.legal_actions();
            assert!(
                l.contains(&Action::Cast(c)) && l.contains(&Action::CastAlternative(c)),
                "{l:?}"
            );
            let spent = paid(&mut g, 0, |g| {
                act(
                    g,
                    if own {
                        Action::CastAlternative(c)
                    } else {
                        Action::Cast(c)
                    },
                );
                settle(g);
            });
            assert_eq!(
                (g.obj(c).zone, spent),
                (Zone::Battlefield, if own { 3 } else { 1 }),
                "{n} seats"
            );
        }
    }
}

// ---- Olivia, Opulent Outlaw ----

#[test]
fn olivia_makes_one_treasure_for_each_player_outlaws_hit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let o = put(&mut g, 0, "Olivia, Opulent Outlaw"); // an Assassin herself
        let pirate = put(&mut g, 0, "Ragavan, Nimble Pilferer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert!(g.keywords(o).has(Keywords::FLYING) && g.keywords(o).has(Keywords::LIFELINK));
        let before = tokens(&g, 0, "Treasure").len();
        attack(&mut g, &[o, bear], far(n));
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(tokens(&g, 0, "Treasure").len(), before + 1, "{n} seats");
        // A creature that isn't an outlaw makes none.
        turn_of(&mut g, 0);
        attack(&mut g, &[bear], far(n));
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(tokens(&g, 0, "Treasure").len(), before + 1);
        // Ragavan makes its own Treasure as well. Olivia's: one for both outlaws hitting one player.
        turn_of(&mut g, 0);
        attack(&mut g, &[o, pirate], far(n));
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(tokens(&g, 0, "Treasure").len(), before + 3, "{n} seats");
    }
    // Two players hit in one combat damage step: once for each.
    let mut g = multi(4);
    let o = put(&mut g, 0, "Olivia, Opulent Outlaw");
    let other = put(&mut g, 0, "Changeling Outcast"); // every creature type
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(o, 1));
    act(&mut g, Action::AttackPlayer(other, 3));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn olivia_trades_two_treasures_you_choose_for_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let o = put(&mut g, 0, "Olivia, Opulent Outlaw");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        let treasure = set("CMD").unwrap();
        let def = (0..treasure.defs.len())
            .find(|&i| treasure.is_token(i) && treasure.defs[i].name == "Treasure")
            .unwrap();
        let mut t = vec![g.add_card(0, def, Zone::Battlefield)];
        assert!(
            !g.legal_actions().contains(&Action::ActivateWith(o, 0, t[0])),
            "one isn't two"
        );
        t.push(g.add_card(0, def, Zone::Battlefield));
        t.push(g.add_card(0, def, Zone::Battlefield));
        let spent = paid(&mut g, 0, |g| {
            act(g, Action::ActivateWith(o, 0, t[0]));
            assert!(!g.legal_actions().contains(&Action::Pick(t[0])));
            act(g, Action::Pick(t[2])); // which others go is the player's choice
            settle(g);
        });
        assert_eq!(spent, 3);
        let here = |x: ObjId| g.obj(x).zone == Zone::Battlefield;
        assert!(!here(t[0]) && here(t[1]) && !here(t[2]));
        assert_eq!(
            (g.obj(o).counters, g.obj(bear).counters, g.obj(theirs).counters),
            (2, 2, 0)
        );
        // Only as a sorcery.
        g.add_card(0, def, Zone::Battlefield);
        assert!(g.legal_actions().contains(&Action::ActivateWith(o, 0, t[1])));
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        assert!(!g.legal_actions().contains(&Action::ActivateWith(o, 0, t[1])));
    }
}

// ---- Yasmin Khan ----

#[test]
fn yasmin_khans_card_is_playable_until_her_next_end_step() {
    for n in [2, 4] {
        // On your own turn: until this turn's end step.
        let mut g = multi(n);
        let y = put(&mut g, 0, "Yasmin Khan");
        let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        act(&mut g, Action::Activate(y, 0));
        settle(&mut g);
        assert_eq!((g.obj(bear).zone, g.obj(y).tapped), (Zone::Exile, true));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(bear)), "{l:?}");
        advance(&mut g, |g| g.step == Step::End);
        turn_of(&mut g, 0);
        assert!(!g.legal_actions().contains(&Action::Cast(bear)), "{n} seats");
        // On an opponent's turn: through your own next turn, up to its end step.
        turn_of(&mut g, 1);
        untap_all(&mut g, 0);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let land = g.add_card(0, cid("Forest"), Zone::Library);
        act(&mut g, Action::Activate(y, 0));
        settle(&mut g);
        turn_of(&mut g, 0);
        assert!(g.legal_actions().contains(&Action::PlayLand(land)), "{n} seats");
        act(&mut g, Action::PlayLand(land));
        assert_eq!(g.obj(land).zone, Zone::Battlefield);
    }
}

// ---- Sam, Loyal Attendant ----

#[test]
fn sam_makes_food_and_its_ability_costs_one_less() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sam, Loyal Attendant");
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        let food = tokens(&g, 0, "Food");
        assert_eq!(food.len(), 1);
        let n_ab = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == food[0]));
        let mut want = life(&g);
        let spent = paid(&mut g, 0, |g| {
            act(g, n_ab.expect("the Food's ability"));
            settle(g);
        });
        want[0] += 3;
        assert_eq!((spent, life(&g)), (1, want), "{n} seats");
        // An opponent's Food costs as printed, and Sam's trigger is his controller's combat only.
        let q = far(n);
        turn_of(&mut g, q);
        let def = g.obj(food[0]).def;
        let theirs = g.add_card(q, def, Zone::Battlefield);
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == theirs));
        let spent = paid(&mut g, q, |g| {
            act(g, a.expect("the Food's ability"));
            settle(g);
        });
        assert_eq!(spent, 2);
        advance(&mut g, |g| g.step == Step::Main2 || g.step == Step::End);
        assert!(tokens(&g, 0, "Food").is_empty() && tokens(&g, q, "Food").is_empty());
    }
}

#[test]
fn sams_partner_with_lets_the_target_player_search() {
    let set = set("CMD").unwrap();
    let Some(frodo) = set.index_of("Frodo, Adventurous Hobbit") else {
        return;
    };
    for n in [2, 4] {
        for take in [true, false] {
            let mut g = multi(n);
            let q = far(n);
            let f = g.add_card(q, frodo, Zone::Library);
            let s = hand(&mut g, 0, "Sam, Loyal Attendant");
            let mut asked = None;
            cast_with(&mut g, s, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Target(Target::Player(q))) {
                    return Action::Target(Target::Player(q));
                }
                asked = Some(g.pending.clone());
                assert!(l.contains(&Action::Pick(f)) && l.contains(&Action::No));
                if take {
                    Action::Pick(f)
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, Some(Pending::Decide(q)), "that player's choice");
            let zone = if take { Zone::Hand } else { Zone::Library };
            assert_eq!(g.obj(f).zone, zone, "{n} seats");
        }
    }
}

// ---- Abaddon the Despoiler ----

/// Abaddon in play; each opponent but the last has lost 3 life to a Lightning Bolt this turn.
fn abaddon(n: usize) -> (Game, i32) {
    let mut g = multi(n);
    put(&mut g, 0, "Abaddon the Despoiler");
    let hit: Vec<usize> = if n == 2 { vec![1] } else { vec![1, 2] };
    for &q in &hit {
        let c = hand(&mut g, 0, "Lightning Bolt");
        let had = g.triggered.len() + g.items.len();
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(q)));
        let cascades = q > 1; // mana value 1, once somebody has lost life
        assert_eq!(g.items.len(), had + 1 + cascades as usize);
        run(&mut g, no_or_first);
        while matches!(g.pending, Pending::FreeCast(_)) {
            act(&mut g, Action::PassPriority);
        }
        settle(&mut g);
    }
    (g, 3 * hit.len() as i32)
}

#[test]
fn abaddon_gives_cascade_up_to_the_life_opponents_lost() {
    for n in [2, 4] {
        // 3 life lost with two players, 6 in all from two opponents with four.
        let (mut g, lost) = abaddon(n);
        let angel = hand(&mut g, 0, "Serra Angel"); // mana value 5
        act(&mut g, Action::Cast(angel));
        assert_eq!(g.items.len(), 1 + (5 <= lost) as usize, "{n} seats");
        let (mut g, _) = abaddon(n);
        let bear = hand(&mut g, 0, "Grizzly Bears"); // mana value 2
        let one = g.add_card(0, cid("Savannah Lions"), Zone::Library);
        let two = g.add_card(0, cid("Grizzly Bears"), Zone::Library); // on top, but not less than 2
        act(&mut g, Action::Cast(bear));
        assert_eq!(g.items.len(), 2, "cascade above the spell");
        while !matches!(g.pending, Pending::FreeCast(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert!(g.legal_actions().contains(&Action::PassPriority), "you may");
        let spent = paid(&mut g, 0, |g| act(g, Action::Cast(one)));
        assert_eq!(spent, 0);
        settle(&mut g);
        assert_eq!(g.obj(one).zone, Zone::Battlefield);
        assert_eq!(g.obj(two).zone, Zone::Library);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    }
}

#[test]
fn abaddon_counts_x_and_only_your_hand_on_your_turn() {
    // Walking Ballista {X}{X}: X is 1, mana value 2, cascade below 2; X is 2, mana value 4.
    for (x, cascades) in [(1, true), (2, false)] {
        let (mut g, _) = abaddon(2);
        let b = hand(&mut g, 0, "Walking Ballista");
        let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
        act(&mut g, Action::CastX(b, x));
        assert_eq!(g.items.len(), 1 + cascades as usize, "X {x}");
        if cascades {
            while !matches!(g.pending, Pending::FreeCast(_)) {
                act(&mut g, Action::PassPriority);
            }
            assert!(g.legal_actions().contains(&Action::Cast(lions)));
        }
    }
    // Not on another player's turn, nor for another player's spells.
    let mut g = multi(4);
    put(&mut g, 0, "Abaddon the Despoiler");
    turn_of(&mut g, 2);
    cast_at(&mut g, 2, "Lightning Bolt", Target::Player(1));
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(g.items.len(), 1);
}

// ---- Perrie, the Pulverizer ----

#[test]
fn perrie_shields_and_pumps_by_the_kinds_of_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let p = hand(&mut g, 0, "Perrie, the Pulverizer");
        act(&mut g, Action::Cast(p));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert!(
            [theirs, bear, p].iter().all(|x| object_targets(&g).contains(x)),
            "any creature"
        );
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).shield_counters, 1);
        assert_eq!(g.obj(bear).controller, 0);
        // Shield, +1/+1, charge (on two permanents: one kind) and wish; an opponent's stun counter
        // isn't yours.
        let set = |g: &mut Game, x: ObjId, k: i32| g.objects[x.0 as usize].kind_counters = k;
        for name in ["Everflowing Chalice", "Everflowing Chalice", "Wishclaw Talisman"] {
            let x = put(&mut g, 0, name);
            set(&mut g, x, 2);
        }
        g.objects[p.0 as usize].counters = 1;
        g.objects[theirs.0 as usize].stun = 1;
        g.objects[p.0 as usize].since_turn = 0;
        attack(&mut g, &[p], far(n));
        let offered = object_targets(&g);
        assert!(offered.contains(&bear) && !offered.contains(&theirs));
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(pt(&g, bear), (6, 6), "{n} seats: 4 kinds");
        assert!(g.keywords(bear).has(Keywords::TRAMPLE));
        turn_of(&mut g, 1);
        assert_eq!(pt(&g, bear), (2, 2));
    }
}

#[test]
fn perrie_counts_as_the_ability_resolves() {
    let mut g = multi(2);
    let p = put(&mut g, 0, "Perrie, the Pulverizer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[p], 1);
    act(&mut g, Action::Target(Target::Object(bear)));
    g.objects[p.0 as usize].stun = 1;
    g.objects[bear.0 as usize].keyword_counters = Keywords::FLYING.with(Keywords::REACH);
    settle(&mut g);
    assert_eq!(pt(&g, bear), (5, 5), "stun, flying, reach");
}

// ---- Millicent, Restless Revenant ----

#[test]
fn millicent_costs_less_for_each_spirit() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Supreme Phantom");
        put(&mut g, 0, "Selfless Spirit");
        put(&mut g, far(n), "Selfless Spirit");
        let m = hand(&mut g, 0, "Millicent, Restless Revenant");
        let spent = paid(&mut g, 0, |g| cast_with(g, m, first));
        assert_eq!((g.obj(m).zone, spent), (Zone::Battlefield, 5), "{n} seats");
    }
}

#[test]
fn millicent_makes_spirits_for_deaths_and_combat_damage() {
    for n in [2, 4] {
        let q = far(n);
        let made = |g: &Game| tokens(g, 0, "Spirit").len();
        let mut g = multi(n);
        let m = put(&mut g, 0, "Millicent, Restless Revenant");
        let phantom = put(&mut g, 0, "Mausoleum Wanderer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Mausoleum Wanderer");
        // Each that hits, itself included, makes one.
        attack(&mut g, &[m, phantom, bear], q);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(made(&g), 2, "{n} seats");
        let t = tokens(&g, 0, "Spirit")[0];
        assert_eq!(pt(&g, t), (1, 1));
        assert!(flies(&g, t));
        // Neither a Spirit token, another player's Spirit nor something else dying does.
        for x in [t, theirs, bear] {
            cast_at(&mut g, 0, "Murder", Target::Object(x));
        }
        assert_eq!(made(&g), 1);
        cast_at(&mut g, 0, "Murder", Target::Object(phantom));
        assert_eq!(made(&g), 2);
        cast_at(&mut g, 0, "Murder", Target::Object(m));
        assert_eq!(made(&g), 3, "her own death too");
    }
}

#[test]
fn millicent_sees_spirits_that_die_with_her() {
    let mut g = multi(4);
    put(&mut g, 0, "Millicent, Restless Revenant");
    put(&mut g, 0, "Mausoleum Wanderer");
    let w = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, w, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
}

#[test]
fn a_token_copy_of_millicent_counts_itself() {
    let mut g = multi(2);
    let m = put(&mut g, 0, "Millicent, Restless Revenant");
    let helm = put(&mut g, 0, "Helm of the Host");
    g.objects[helm.0 as usize].attached_to = Some((m, g.obj(m).zcc));
    to_attacks(&mut g);
    let copy = named(&g, 0, "Millicent, Restless Revenant")
        .into_iter()
        .find(|&x| x != m)
        .expect("the Helm's token");
    g.move_card(m, Zone::Exile);
    attack(&mut g, &[copy], 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        tokens(&g, 0, "Spirit").len(),
        1,
        "\"Millicent\" is the token itself"
    );
    cast_at(&mut g, 0, "Murder", Target::Object(copy));
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
}

// ---- Kathril, Aspect Warper ----

#[test]
fn kathril_puts_each_keyword_counter_where_you_choose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, far(n), "Grizzly Bears");
        graveyard(&mut g, 0, "Serra Angel"); // flying, vigilance
        graveyard(&mut g, 0, "Serra Angel");
        graveyard(&mut g, far(n), "Changeling Outcast");
        graveyard(&mut g, 0, "Grizzly Bears");
        let k = hand(&mut g, 0, "Kathril, Aspect Warper");
        let mut asked = 0;
        cast_with(&mut g, k, |g| {
            let l = g.legal_actions();
            assert_eq!(l.len(), 2, "your two creatures, and you must: {l:?}");
            assert!(!l.contains(&Action::Pick(theirs)));
            asked += 1;
            Action::Pick(if asked == 1 { bear } else { k })
        });
        assert_eq!(asked, 2, "{n} seats");
        assert_eq!(g.obj(bear).keyword_counters, Keywords::FLYING);
        assert_eq!(g.obj(k).keyword_counters, Keywords::VIGILANCE);
        assert_eq!(g.obj(k).counters, 2);
        assert!(flies(&g, bear));
    }
}

#[test]
fn kathril_with_nothing_to_copy_and_with_doubling_season() {
    let mut g = multi(2);
    let k = hand(&mut g, 0, "Kathril, Aspect Warper");
    cast_with(&mut g, k, first);
    assert_eq!(
        (g.obj(k).counters, g.obj(k).keyword_counters),
        (0, Keywords::NONE)
    );
    // Doubling Season: two flying counters are put, so two +1/+1 counters, doubled.
    let mut g = multi(2);
    put(&mut g, 0, "Doubling Season");
    graveyard(&mut g, 0, "Mausoleum Wanderer"); // flying
    let k = hand(&mut g, 0, "Kathril, Aspect Warper");
    cast_with(&mut g, k, first);
    assert_eq!(
        (g.obj(k).counters, g.obj(k).keyword_counters),
        (4, Keywords::FLYING)
    );
}

#[test]
fn kathril_gone_still_gives_the_keywords() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Mausoleum Wanderer");
    let k = hand(&mut g, 0, "Kathril, Aspect Warper");
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    while g.obj(k).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "her trigger");
    act(&mut g, Action::Cast(kill));
    act(&mut g, Action::Target(Target::Object(k)));
    settle(&mut g);
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).keyword_counters, Keywords::FLYING);
    assert_eq!(g.obj(bear).counters, 0);
}

// ---- Saheeli, the Gifted ----

#[test]
fn saheeli_makes_a_servo_or_gives_the_next_spell_affinity() {
    for n in [2, 4] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Saheeli, the Gifted");
        g.objects[s.0 as usize].loyalty = 4;
        act(&mut g, Action::Loyalty(s, 0));
        settle(&mut g);
        let servo = tokens(&g, 0, "Servo");
        assert_eq!((servo.len(), pt(&g, servo[0]), g.obj(s).loyalty), (1, (1, 1), 5));
        put(&mut g, 0, "Sol Ring");
        put(&mut g, far(n), "Sol Ring");
        let ring = named(&g, 0, "Sol Ring")[0];
        g.objects[ring.0 as usize].tapped = true; // it can't pay
        turn_of(&mut g, 0);
        g.objects[ring.0 as usize].tapped = true;
        act(&mut g, Action::Loyalty(s, 1));
        settle(&mut g);
        // Counted as the spell is cast: two artifacts, then a third put in play.
        put(&mut g, 0, "Ornithopter");
        let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
        let again = hand(&mut g, 0, "Serra Angel");
        let spent = paid(&mut g, 0, |g| cast_with(g, angel, first));
        assert_eq!(spent, 2, "{n} seats");
        let spent = paid(&mut g, 0, |g| cast_with(g, again, first));
        assert_eq!(spent, 5, "only the next one");
    }
}

#[test]
fn saheeli_copies_each_artifact_until_the_next_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Saheeli, the Gifted");
        g.objects[s.0 as usize].loyalty = 8;
        put(&mut g, 0, "Sol Ring");
        put(&mut g, 0, "Ornithopter");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, far(n), "Sol Ring");
        act(&mut g, Action::Loyalty(s, 2));
        settle(&mut g);
        assert_eq!(g.obj(s).loyalty, 1);
        let (rings, birds) = (tokens(&g, 0, "Sol Ring"), tokens(&g, 0, "Ornithopter"));
        assert_eq!((rings.len(), birds.len()), (1, 1), "{n} seats");
        assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
        assert!(g.keywords(birds[0]).has(Keywords::HASTE) && g.keywords(rings[0]).has(Keywords::HASTE));
        turn_of(&mut g, 1);
        assert!(tokens(&g, 0, "Sol Ring").is_empty() && tokens(&g, 0, "Ornithopter").is_empty());
        assert_eq!(named(&g, 0, "Sol Ring").len(), 1);
    }
}

// ---- Daxos the Returned ----

#[test]
fn daxos_counts_enchantment_spells_and_his_spirits_grow() {
    for n in [2, 4] {
        let mut g = multi(n);
        let d = put(&mut g, 0, "Daxos the Returned");
        let e = hand(&mut g, 0, "Propaganda");
        cast_with(&mut g, e, first);
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert_eq!(g.grpd.experience[0], 1);
        let spent = paid(&mut g, 0, |g| {
            act(g, Action::Activate(d, 0));
            settle(g);
        });
        assert_eq!(spent, 3);
        let t = tokens(&g, 0, "Spirit");
        assert_eq!((t.len(), pt(&g, t[0])), (1, (1, 1)), "{n} seats");
        let ty = g.types_of(t[0]);
        assert!(ty.creature && ty.enchantment && !ty.artifact);
        assert_eq!(g.colors_of(t[0]), [true, false, true, false, false]);
        // It keeps counting, without Daxos too; an opponent's enchantments and counters don't count.
        let e = hand(&mut g, 0, "Phyrexian Arena");
        cast_with(&mut g, e, first);
        assert_eq!(pt(&g, t[0]), (2, 2));
        cast_at(&mut g, 0, "Murder", Target::Object(d));
        g.grpd.experience[far(n)] = 7;
        assert_eq!(pt(&g, t[0]), (2, 2));
        g.objects[t[0].0 as usize].counters = 1;
        assert_eq!(pt(&g, t[0]), (3, 3));
    }
}

#[test]
fn a_daxos_spirit_with_no_experience_counters_dies() {
    let mut g = multi(2);
    let d = put(&mut g, 0, "Daxos the Returned");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert!(tokens(&g, 0, "Spirit").is_empty());
}

// ---- Marath, Will of the Wild ----

fn marath(n: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    let m = hand(&mut g, 0, "Marath, Will of the Wild");
    cast_with(&mut g, m, first);
    assert_eq!((g.obj(m).counters, pt(&g, m)), (3, (3, 3)));
    (g, m)
}

fn x_action(id: ObjId, n: usize, x: u8) -> Action {
    Action::ActivateX {
        id,
        n,
        victim: None,
        x,
    }
}

#[test]
fn marath_spends_x_mana_and_x_counters_on_one_of_three() {
    for n in [2, 4] {
        let q = far(n);
        let (mut g, m) = marath(n);
        let l = g.legal_actions();
        for k in 0..3 {
            assert!(!l.contains(&x_action(m, k, 0)), "X can't be 0");
            assert!(l.contains(&x_action(m, k, 1)) && l.contains(&x_action(m, k, 3)));
            assert!(!l.contains(&x_action(m, k, 4)), "three counters");
        }
        let bear = put(&mut g, q, "Grizzly Bears");
        let spent = paid(&mut g, 0, |g| {
            act(g, x_action(m, 0, 2));
            act(g, Action::Target(Target::Object(bear)));
            settle(g);
        });
        assert_eq!(
            (spent, g.obj(m).counters, g.obj(bear).counters),
            (2, 1, 2),
            "{n} seats"
        );
        // The last counter as damage: Marath is gone before it resolves, and still deals it.
        let mut want = life(&g);
        act(&mut g, x_action(m, 1, 1));
        act(&mut g, Action::Target(Target::Player(q)));
        assert_eq!(g.obj(m).zone, Zone::Graveyard);
        settle(&mut g);
        want[q] -= 1;
        assert_eq!(life(&g), want);
        let (mut g, m) = marath(n);
        act(&mut g, x_action(m, 2, 2));
        settle(&mut g);
        let t = tokens(&g, 0, "Elemental");
        assert_eq!((t.len(), pt(&g, t[0]), g.obj(t[0]).counters), (1, (2, 2), 0));
        assert_eq!(g.colors_of(t[0]), [false, false, false, false, true]);
    }
}

#[test]
fn marath_x_is_limited_by_mana_too() {
    let (mut g, m) = marath(2);
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for &l in &lands {
        g.objects[l.0 as usize].tapped = true;
    }
    assert!(!g.legal_actions().contains(&x_action(m, 2, 1)));
    g.objects[lands[0].0 as usize].tapped = false;
    let l = g.legal_actions();
    assert!(l.contains(&x_action(m, 2, 1)) && !l.contains(&x_action(m, 2, 2)));
}

#[test]
fn marath_put_onto_the_battlefield_has_no_counters() {
    let (mut g, m) = marath(4);
    let e = hand(&mut g, 0, "Ephemerate");
    act(&mut g, Action::Cast(e));
    act(&mut g, Action::Target(Target::Object(m)));
    settle(&mut g);
    assert_eq!(
        g.obj(m).zone,
        Zone::Graveyard,
        "no mana was spent to cast it: 0/0"
    );
}

// ---- The hooks and existing cards ----

/// A game of random existing cards (none of this lane's) played by a seeded picker, with this
/// lane's gate as it is (`on` false) or forced open; what was offered and done at each step.
fn played(n: usize, seed: u64, on: bool) -> Vec<String> {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W4_C_CMDR3_SCRIPTED;
    let cards: Vec<usize> = (0..pool.defs.len())
        .filter(|&i| pool.supported[i] && !pool.defs[i].token && !mine.contains(&pool.defs[i].name.as_str()))
        .collect();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(cid);
    let mut x = seed;
    let mut roll = |k: usize| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) as usize % k
    };
    let decks: Vec<Vec<usize>> = (0..n)
        .map(|_| {
            (0..99)
                .map(|i| {
                    if i % 5 < 2 {
                        lands[roll(5)]
                    } else {
                        cards[roll(cards.len())]
                    }
                })
                .collect()
        })
        .collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let cmd = vec![vec![cid("Bello, Bard of the Brambles")]; n];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(pool.defs.clone(), &decks, &cmd, options, seed, 0);
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            put(&mut g, p, land);
            put(&mut g, p, land);
        }
    }
    assert!(!g.w4cmdr3.on, "no existing card opens the gate");
    g.w4cmdr3.on = on;
    let mut log = Vec::new();
    while !g.is_over() && log.len() < 700 {
        let l = g.legal_actions();
        // Rather act than pass, or the game is all passing.
        let mut a = l[roll(l.len())];
        if a == Action::PassPriority {
            a = l[roll(l.len())];
        }
        log.push(format!("{:?} {:?} {l:?} {a:?} {:?}", g.pending, g.step, life(&g)));
        if g.apply(a).is_err() {
            log.push("refused".into()); // an unpayable announcement, rolled back
        }
    }
    log
}

#[test]
fn existing_cards_play_the_same_with_the_hooks_on() {
    for n in [2, 4] {
        for seed in 1..=6 {
            let (off, on) = (played(n, seed, false), played(n, seed, true));
            assert!(off.len() > 100, "{n} seats, seed {seed}: {}", off.len());
            for (i, (a, b)) in off.iter().zip(&on).enumerate() {
                assert_eq!(a, b, "{n} seats, seed {seed}, step {i}");
            }
            assert_eq!(off.len(), on.len());
        }
    }
}

#[test]
fn only_this_lanes_cards_open_its_gate() {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W4_C_CMDR3_SCRIPTED;
    let mut g = game_with(2, 0);
    for i in
        (0..pool.defs.len()).filter(|&i| !mine.contains(&pool.defs[i].name.as_str()) && !pool.defs[i].token)
    {
        g.add_card(0, i, Zone::Library);
    }
    assert!(!g.w4cmdr3.on);
    // Those with a piece a hook reads.
    for name in [
        "Aminatou, Veil Piercer",
        "Abaddon the Despoiler",
        "Marath, Will of the Wild",
    ] {
        let mut g = game_with(2, 0);
        g.add_card(0, cid(name), Zone::Library);
        assert!(g.w4cmdr3.on, "{name}");
    }
}
