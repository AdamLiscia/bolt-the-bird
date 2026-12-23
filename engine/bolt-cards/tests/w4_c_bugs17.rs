//! Push 4, lane bugs17: what an effect says about the tokens it creates also goes for the extra ones.
//! Helpers as in w4_c_bugs12.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

const CHATTERFANG: &str = "Chatterfang, Squirrel General";
const TOOK: &str = "Peregrin Took";
const QUINA: &str = "Quina, Qu Gourmet";
const MANUFACTOR: &str = "Academy Manufactor";

fn count(g: &Game, name: &str) -> usize {
    tokens(g, 0, name).len()
}

/// Seat 0's tokens with one of these names.
fn all(g: &Game, names: &[&str]) -> Vec<ObjId> {
    names.iter().flat_map(|name| tokens(g, 0, name)).collect()
}

fn haste(g: &Game, x: ObjId) -> bool {
    g.keywords(x).has(Keywords::HASTE)
}

/// Whether `x` is attacking seat `q`.
fn attacks(g: &Game, x: ObjId, q: usize) -> bool {
    let c = g.combat.as_ref().expect("in combat");
    c.attackers.contains(&x) && (!g.multi_combat || c.attacked.contains(&(x, q)))
}

/// Everything until the next turn begins, "at the beginning of the next end step" included.
fn end_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| g.turn > turn);
}

/// Seat 0 activates `id`'s ability `k`, aiming at `at` if it asks, and everything resolves.
fn activate(g: &mut Game, id: ObjId, k: usize, at: Option<ObjId>) {
    act(g, Action::Activate(id, k));
    run(g, pick(at.map(Target::Object).into_iter().collect()));
}

// ------------------------------- 1. What the creating effect says goes for the extra tokens too

/// Chatterfang (2021-06-18): "The additional Squirrel tokens won't have any abilities the other tokens
/// were created with. Anything else specified in the effect creating the token (such as tapped,
/// attacking, "That token gains haste," or "Exile that token at end of combat") applies to both the
/// original tokens and the Squirrels." Peregrin Took and Quina have the same ruling.
#[test]
fn extras_of_tokens_created_tapped_and_attacking_are_tapped_and_attacking() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        for name in [CHATTERFANG, QUINA, TOOK] {
            put(&mut g, 0, name);
        }
        let hero = put(&mut g, 0, "Hero of Bladehold");
        attack(&mut g, 0, q, hero);
        settle(&mut g);
        assert_eq!((count(&g, "Soldier"), count(&g, "Squirrel")), (2, 2));
        assert_eq!(count(&g, "Frog"), 1, "one or more tokens: one Frog");
        for x in all(&g, &["Soldier", "Squirrel", "Frog"]) {
            assert!(g.obj(x).tapped, "{}", g.def_of(x).name);
            assert!(attacks(&g, x, q), "{}", g.def_of(x).name);
        }
        let food = tokens(&g, 0, "Food");
        assert_eq!(food.len(), 1, "one or more tokens: one Food");
        assert!(g.obj(food[0]).tapped);
        let combat = g.combat.as_ref().unwrap();
        assert!(!combat.attackers.contains(&food[0]), "only a creature attacks");
    }
}

#[test]
fn each_opponents_attacking_token_has_its_squirrel() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let adeline = put(&mut g, 0, "Adeline, Resplendent Cathar");
        attack(&mut g, 0, far(n), adeline);
        settle(&mut g);
        for name in ["Human", "Squirrel"] {
            let made = tokens(&g, 0, name);
            assert_eq!(made.len(), n - 1, "{name}");
            for q in 1..n {
                assert!(made.iter().any(|&x| attacks(&g, x, q)), "{name} at seat {q}");
            }
        }
    }
}

#[test]
fn extras_gain_haste_until_end_of_turn_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [CHATTERFANG, QUINA] {
            put(&mut g, 0, name);
        }
        let monument = put(&mut g, 0, "Mardu Monument");
        activate(&mut g, monument, 0, None); // three Warriors gain menace and haste
        let made = all(&g, &["Warrior", "Squirrel", "Frog"]);
        assert_eq!(made.len(), 3 + 3 + 1);
        for &x in &made {
            assert!(haste(&g, x) && g.keywords(x).has(Keywords::MENACE));
        }
        end_turn(&mut g);
        for x in made {
            assert_eq!(g.obj(x).zone, Zone::Battlefield);
            assert!(!haste(&g, x), "only until end of turn");
        }
    }
}

/// "Sacrifice them at the beginning of the next end step": the extras are among them.
#[test]
fn extras_are_sacrificed_with_those_tokens() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [CHATTERFANG, TOOK] {
            put(&mut g, 0, name);
        }
        let victim = put(&mut g, far(n), "Grizzly Bears");
        let skirmish = hand(&mut g, 0, "Salt Road Skirmish");
        cast_with(&mut g, skirmish, pick(vec![Target::Object(victim)]));
        assert_eq!(g.obj(victim).zone, Zone::Graveyard);
        let made = all(&g, &["Warrior", "Squirrel", "Food"]);
        assert_eq!(made.len(), 2 + 2 + 1);
        assert!(made.iter().all(|&x| haste(&g, x)));
        end_turn(&mut g);
        assert!(all(&g, &["Warrior", "Squirrel", "Food"]).is_empty());
    }
}

/// Ugin: "When that token leaves the battlefield, put the exiled card into your hand." A delayed
/// trigger about the token created is something else the effect specifies.
#[test]
fn a_delayed_trigger_about_that_token_watches_its_squirrel() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let ugin = put(&mut g, 0, "Ugin, the Ineffable");
        g.objects[ugin.0 as usize].loyalty = 4;
        let top = *g.players[0].library.last().unwrap();
        act(&mut g, Action::Loyalty(ugin, 0));
        settle(&mut g);
        assert_eq!(g.obj(top).zone, Zone::Exile);
        let squirrels = tokens(&g, 0, "Squirrel");
        assert_eq!(squirrels.len(), 1);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(squirrels[0])]));
        assert_eq!(count(&g, "Squirrel"), 0);
        assert_eq!(count(&g, "Spirit"), 1);
        assert_eq!(g.obj(top).zone, Zone::Hand);
    }
}

/// Additive Evolution: "Create a 0/0 green and blue Fractal creature token. Put three +1/+1 counters on
/// it." Chatterfang (2021-06-18): "The additional Squirrel tokens won't have any abilities the other
/// tokens were created with. Anything else specified in the effect creating the token (such as tapped,
/// attacking, "That token gains haste," or "Exile that token at end of combat") applies to both the
/// original tokens and the Squirrels." Counters aren't an ability, so they're "anything else". No ruling
/// names counters: this reading was confirmed on 2026-12-23.
#[test]
fn counters_the_creating_effect_puts_on_the_token_go_on_its_squirrel_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let evolution = hand(&mut g, 0, "Additive Evolution");
        cast_with(&mut g, evolution, first);
        let (fractal, squirrel) = (tokens(&g, 0, "Fractal"), tokens(&g, 0, "Squirrel"));
        assert_eq!((fractal.len(), squirrel.len()), (1, 1));
        assert_eq!((g.obj(fractal[0]).counters, g.obj(squirrel[0]).counters), (3, 3));
        assert_eq!((g.power(fractal[0]), g.power(squirrel[0])), (3, 4));
    }
}

/// Gilded Goose: "When this creature enters, create a Food token." The Food's own ability ("{2}, {T},
/// Sacrifice this token: You gain 3 life") is one it's created with, so the Squirrel doesn't have it
/// (the ruling above; confirmed on 2026-12-23).
#[test]
fn a_foods_ability_doesnt_go_on_its_squirrel() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let goose = hand(&mut g, 0, "Gilded Goose");
        cast_with(&mut g, goose, first);
        let (food, squirrel) = (tokens(&g, 0, "Food"), tokens(&g, 0, "Squirrel"));
        assert_eq!((food.len(), squirrel.len()), (1, 1));
        let gain = |g: &Game, x: ObjId| g.legal_actions().contains(&Action::Activate(x, 0));
        assert!(gain(&g, food[0]));
        assert!(!gain(&g, squirrel[0]) && g.def_of(squirrel[0]).activated.is_empty());
        assert!(!g.has_subtype(squirrel[0], "Food"));
    }
}

/// "A 1/1 white Warrior creature token with vigilance": an ability it's created with.
#[test]
fn squirrels_dont_get_an_ability_the_token_is_created_with() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        put(&mut g, 0, "Oketra's Monument");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        let (warrior, squirrel) = (tokens(&g, 0, "Warrior"), tokens(&g, 0, "Squirrel"));
        assert_eq!((warrior.len(), squirrel.len()), (1, 1));
        assert!(g.keywords(warrior[0]).has(Keywords::VIGILANCE));
        assert!(!g.keywords(squirrel[0]).has(Keywords::VIGILANCE));
    }
}

// ---- Token copies

/// "Except it has haste": the copy is created with it. "Sacrifice it ...": the effect says it.
#[test]
fn kiki_jikis_squirrel_has_no_haste_but_is_sacrificed() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let kiki = put(&mut g, 0, "Kiki-Jiki, Mirror Breaker");
        let bears = put(&mut g, 0, "Grizzly Bears");
        activate(&mut g, kiki, 0, Some(bears));
        let (copy, squirrel) = (tokens(&g, 0, "Grizzly Bears"), tokens(&g, 0, "Squirrel"));
        assert_eq!((copy.len(), squirrel.len()), (1, 1));
        assert!(haste(&g, copy[0]) && !haste(&g, squirrel[0]));
        end_turn(&mut g);
        assert_eq!((count(&g, "Grizzly Bears"), count(&g, "Squirrel")), (0, 0));
    }
}

/// "Except it has haste and "At the beginning of the end step, sacrifice this token."": both are
/// abilities of the copy, so the Squirrel stays.
#[test]
fn electroduplicates_squirrel_stays() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let spell = hand(&mut g, 0, "Electroduplicate");
        cast_with(&mut g, spell, pick(vec![Target::Object(bears)]));
        let (copy, squirrel) = (tokens(&g, 0, "Grizzly Bears"), tokens(&g, 0, "Squirrel"));
        assert_eq!((copy.len(), squirrel.len()), (1, 1));
        assert!(haste(&g, copy[0]) && !haste(&g, squirrel[0]));
        end_turn(&mut g);
        assert_eq!((count(&g, "Grizzly Bears"), count(&g, "Squirrel")), (0, 1));
    }
}

/// "Create a token that's a copy ... That token gains haste."
#[test]
fn helm_of_the_hosts_squirrel_gains_haste() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let helm = put(&mut g, 0, "Helm of the Host");
        attach(&mut g, helm, bears);
        advance(&mut g, |g| count(g, "Squirrel") > 0);
        settle(&mut g);
        let made = all(&g, &["Grizzly Bears", "Squirrel"]);
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|&x| haste(&g, x)));
        end_turn(&mut g);
        assert!(made.iter().all(|&x| haste(&g, x)), "it doesn't end");
    }
}

/// "The token enters tapped and attacking that player. Sacrifice it at the beginning of the next end
/// step."
#[test]
fn a_tapped_and_attacking_token_copys_squirrel_attacks_too() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        put(&mut g, 0, "Echoing Assault");
        let bears = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, 0, q, bears);
        run(&mut g, pick(vec![Target::Object(bears)]));
        let (copy, squirrel) = (tokens(&g, 0, "Grizzly Bears"), tokens(&g, 0, "Squirrel"));
        assert_eq!((copy.len(), squirrel.len()), (1, 1));
        for x in [copy[0], squirrel[0]] {
            assert!(g.obj(x).tapped && attacks(&g, x, q));
        }
        end_turn(&mut g);
        assert_eq!((count(&g, "Grizzly Bears"), count(&g, "Squirrel")), (0, 0));
    }
}

/// Flamerush Rider: "... a copy of another target attacking creature and that's tapped and attacking.
/// Exile the token at end of combat."
#[test]
fn a_token_copy_exiled_at_end_of_combat_takes_its_squirrel_along() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        let rider = put(&mut g, 0, "Flamerush Rider");
        let bears = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        for c in [rider, bears] {
            let a = if g.multi_combat {
                Action::AttackPlayer(c, q)
            } else {
                Action::Attack(c)
            };
            act(&mut g, a);
        }
        act(&mut g, Action::FinishAttacks);
        run(&mut g, pick(vec![Target::Object(bears)]));
        let made = all(&g, &["Grizzly Bears", "Squirrel"]);
        assert_eq!(made.len(), 2);
        for &x in &made {
            assert!(g.obj(x).tapped);
            assert!((1..n).any(|q| attacks(&g, x, q)), "it attacks somebody");
        }
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(all(&g, &["Grizzly Bears", "Squirrel"]).is_empty());
    }
}

// ---- "One or more tokens": one extra for all of them

#[test]
fn many_tokens_created_at_once_come_with_one_food_and_one_frog() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [TOOK, QUINA] {
            put(&mut g, 0, name);
        }
        let army = hand(&mut g, 0, "Army of the Damned");
        cast_with(&mut g, army, first); // thirteen tapped Zombies
        assert_eq!(count(&g, "Zombie"), 13);
        assert_eq!((count(&g, "Food"), count(&g, "Frog")), (1, 1));
        let made = all(&g, &["Zombie", "Food", "Frog"]);
        assert!(made.iter().all(|&x| g.obj(x).tapped));
    }
}

/// "For each of those creatures, create a token that's a copy of that creature. Those tokens gain
/// haste. Exile them at the beginning of the next end step."
#[test]
fn hate_mirages_two_copies_come_with_one_food() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [CHATTERFANG, TOOK] {
            put(&mut g, 0, name);
        }
        let theirs = [
            put(&mut g, far(n), "Grizzly Bears"),
            put(&mut g, n - 1, "Savannah Lions"),
        ];
        let mirage = hand(&mut g, 0, "Hate Mirage");
        cast_with(
            &mut g,
            mirage,
            pick(theirs.iter().map(|&x| Target::Object(x)).collect()),
        );
        let made = all(&g, &["Grizzly Bears", "Savannah Lions", "Squirrel", "Food"]);
        assert_eq!((made.len(), count(&g, "Squirrel"), count(&g, "Food")), (5, 2, 1));
        assert!(made.iter().all(|&x| haste(&g, x)));
        end_turn(&mut g);
        assert!(made.iter().all(|&x| g.obj(x).zone != Zone::Battlefield));
    }
}

/// Wavesifter investigates twice: two creations, one after the other.
#[test]
fn investigating_twice_creates_tokens_twice() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, TOOK);
        let sifter = hand(&mut g, 0, "Wavesifter");
        cast_with(&mut g, sifter, first);
        assert_eq!((count(&g, "Clue"), count(&g, "Food")), (2, 2));
    }
}

// ------------------------------- 2. A doubler and Chatterfang: once each (CR 616.1)

/// One token doubled is two tokens, plus that many Squirrels: two. The other way round it's a token
/// plus a Squirrel, both doubled: two again.
#[test]
fn a_doubler_and_chatterfang_make_as_many_squirrels_as_tokens() {
    for n in [2, 4] {
        for doubler in ["Parallel Lives", "Anointed Procession"] {
            let mut g = multi(n);
            put(&mut g, 0, CHATTERFANG);
            put(&mut g, 0, doubler);
            let port = put(&mut g, 0, "Fountainport");
            activate(&mut g, port, 1, None); // a Fish
            assert_eq!((count(&g, "Fish"), count(&g, "Squirrel")), (2, 2), "{doubler}");
        }
        // Two doublers: four and four.
        let mut g = multi(n);
        for name in [CHATTERFANG, "Parallel Lives", "Anointed Procession"] {
            put(&mut g, 0, name);
        }
        let port = put(&mut g, 0, "Fountainport");
        activate(&mut g, port, 1, None);
        assert_eq!((count(&g, "Fish"), count(&g, "Squirrel")), (4, 4));
    }
}

#[test]
fn doubled_attacking_tokens_have_as_many_attacking_squirrels() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        for name in [CHATTERFANG, "Parallel Lives"] {
            put(&mut g, 0, name);
        }
        let hero = put(&mut g, 0, "Hero of Bladehold");
        attack(&mut g, 0, q, hero);
        settle(&mut g);
        assert_eq!((count(&g, "Soldier"), count(&g, "Squirrel")), (4, 4));
        let made = all(&g, &["Soldier", "Squirrel"]);
        assert!(made.iter().all(|&x| g.obj(x).tapped && attacks(&g, x, q)));
    }
}

// ------------------------------- 3. Academy Manufactor: "a Clue, Food, or Treasure token"

/// Seat 0's (Clues, Foods, Treasures).
fn kinds(g: &Game) -> (usize, usize, usize) {
    (count(g, "Clue"), count(g, "Food"), count(g, "Treasure"))
}

/// A token copy of a Treasure is a Treasure token: one of each instead. "That token gains haste.
/// Sacrifice it at the beginning of the next end step" goes for all three.
#[test]
fn academy_manufactor_sees_a_token_copy_of_a_treasure() {
    for n in [2, 4] {
        for (manufactors, each) in [(1, 1), (2, 3)] {
            let mut g = multi(n);
            let dome = put(&mut g, 0, "Chrome Dome");
            let port = put(&mut g, 0, "Fountainport");
            activate(&mut g, port, 2, None); // a Treasure
            let treasure = tokens(&g, 0, "Treasure")[0];
            for _ in 0..manufactors {
                put(&mut g, 0, MANUFACTOR);
            }
            activate(&mut g, dome, 0, Some(treasure));
            assert_eq!(kinds(&g), (each, each, 1 + each), "{manufactors} of them");
            for x in all(&g, &["Clue", "Food", "Treasure"]) {
                assert_eq!(haste(&g, x), x != treasure);
            }
            end_turn(&mut g);
            assert_eq!(kinds(&g), (0, 0, 1));
        }
    }
}

/// Goldhound is an "Artifact Creature — Treasure Dog", so a token that's a copy of it would be a
/// Treasure token. Academy Manufactor: "If you would create a Clue, Food, or Treasure token, instead
/// create one of each." Its ruling (2021-06-18): "If you control one Academy Manufactor and would create
/// some number of Clue, Food, or Treasure tokens, you will instead create that many Clue tokens, that
/// many Food tokens, and that many Treasure tokens." So the copy itself isn't created, only a plain
/// token of each kind. No ruling covers token copies: this reading was confirmed on 2026-12-23.
#[test]
fn academy_manufactor_replaces_a_token_copy_of_a_treasure_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, MANUFACTOR);
        let hound = put(&mut g, 0, "Goldhound");
        let rite = hand(&mut g, 0, "Rite of Replication");
        cast_with(&mut g, rite, pick(vec![Target::Object(hound)]));
        assert_eq!(count(&g, "Goldhound"), 0);
        assert_eq!(kinds(&g), (1, 1, 1));
    }
}

/// Academy Manufactor (2021-06-18): "If you control two Academy Manufactors ..., you will instead
/// create three times that many Clue tokens, three times that many Food tokens, and three times that
/// many Treasure tokens."
#[test]
fn two_academy_manufactors_make_three_of_each() {
    for n in [2, 4] {
        for (doubler, each) in [(false, 3), (true, 6)] {
            let mut g = multi(n);
            for _ in 0..2 {
                put(&mut g, 0, MANUFACTOR);
            }
            if doubler {
                put(&mut g, 0, "Parallel Lives");
            }
            let port = put(&mut g, 0, "Fountainport");
            activate(&mut g, port, 2, None);
            assert_eq!(kinds(&g), (each, each, each));
        }
    }
}

// ------------------------------- 4. Endure: "an N/N white Spirit creature token"

/// CR 701.63a: "To do so, that permanent's controller creates an N/N white Spirit creature token unless
/// they put N +1/+1 counters on that permanent." The token's size is its own: no counters.
#[test]
fn endures_spirit_is_n_n_without_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG);
        put(&mut g, 0, "Hardened Scales"); // one more +1/+1 counter, where there are any
        let outrider = hand(&mut g, 0, "Sandskitter Outrider"); // endures 2
        cast_with(&mut g, outrider, no_or_first);
        let (spirit, squirrel) = (tokens(&g, 0, "Spirit"), tokens(&g, 0, "Squirrel"));
        assert_eq!((spirit.len(), squirrel.len()), (1, 1));
        assert_eq!(g.obj(spirit[0]).counters, 0);
        assert_eq!((g.power(spirit[0]), g.toughness(spirit[0])), (2, 2));
        assert_eq!((g.power(squirrel[0]), g.toughness(squirrel[0])), (1, 1));
        // The other choice: the counters go on the creature.
        let other = hand(&mut g, 0, "Sandskitter Outrider");
        cast_with(&mut g, other, yes_or_first);
        assert_eq!(g.obj(other).counters, 3);
        assert_eq!(count(&g, "Spirit"), 1);
    }
}

/// CR 707.2: the size it was created with is part of what's copied.
#[test]
fn a_copy_of_endures_spirit_is_as_big() {
    for n in [2, 4] {
        let mut g = multi(n);
        let outrider = hand(&mut g, 0, "Sandskitter Outrider");
        cast_with(&mut g, outrider, no_or_first);
        let spirit = tokens(&g, 0, "Spirit")[0];
        let populate = hand(&mut g, 0, "Rootborn Defenses");
        cast_with(&mut g, populate, pick(vec![Target::Object(spirit)]));
        let rite = hand(&mut g, 0, "Rite of Replication");
        cast_with(&mut g, rite, pick(vec![Target::Object(spirit)]));
        let all = tokens(&g, 0, "Spirit");
        assert_eq!(all.len(), 3);
        for x in all {
            assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        }
    }
}

/// CR 701.63b: "If a permanent is instructed to endure 0, nothing happens. No counters are put on that
/// permanent and no tokens are created."
#[test]
fn enduring_zero_does_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CHATTERFANG); // it would show a Spirit that was created and died
        put(&mut g, 0, "Warden of the Grove"); // no counters: X is 0
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, |g| panic!("nothing to choose: {:?}", g.decision));
        assert_eq!((count(&g, "Spirit"), count(&g, "Squirrel")), (0, 0));
        assert_eq!(g.obj(bears).counters, 0);
    }
}
