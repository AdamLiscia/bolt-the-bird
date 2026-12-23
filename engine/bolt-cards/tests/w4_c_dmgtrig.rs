//! Push 4 core piece dmgtrig. Scripts in src/scripts/w4_c_dmgtrig.rs. Helpers copied from tests/w4_c_dmgmod.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// A Stuffy Doll cast by seat 0, with player `q` chosen as it enters.
fn doll(g: &mut Game, q: usize) -> ObjId {
    let n = g.n_players();
    let card = hand(g, 0, "Stuffy Doll");
    let mut asked = 0;
    cast_with(g, card, |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        let all: Vec<Action> = (0..n).map(Action::ChoosePlayer).collect();
        assert_eq!(g.legal_actions(), all, "any player, yourself too");
        asked += 1;
        Action::ChoosePlayer(q)
    });
    assert_eq!(asked, 1);
    g.objects[card.0 as usize].since_turn = 0;
    card
}

/// The Wanderer for `p`: no noncombat damage to their other permanents.
fn wanderer(g: &mut Game, p: usize) {
    let w = put(g, p, "The Wanderer");
    g.objects[w.0 as usize].loyalty = 5;
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

#[test]
fn every_lane_w4_c_dmgtrig_card_is_supported() {
    // Parked:
    // Shellshock: [needs:token=mutagen] only the token: no "mutagen" key in scripts.rs on this base (it's on another branch). Ready: `d.spell = Some(up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), vec![Effect::LaneW4cDmgtrig(W4cDmgtrigEffect::DamageXTokenEach { def: t.grown("mutagen") })]))`.
    for name in bolt_cards::scripts::W4_C_DMGTRIG_SCRIPTED {
        supported(name);
    }
}

#[test]
fn stuffy_doll_damages_the_chosen_player_only() {
    for n in [2, 4] {
        for q in [0, n / 2] {
            let mut g = multi(n);
            let d = doll(&mut g, q);
            let mut want = vec![0; n];
            want[q] = -3;
            assert_eq!(change(&mut g, |g| bolt(g, 0, obj(d))), want);
            assert!(alive(&g, d), "indestructible");
            want[q] = -1;
            let tap = |g: &mut Game| {
                act(g, Action::Activate(d, 0));
                settle(g);
            };
            assert_eq!(change(&mut g, tap), want, "1 damage to itself");
            assert!(g.obj(d).tapped);
        }
    }
}

#[test]
fn stuffy_doll_keeps_its_player_when_control_changes() {
    let mut g = multi(4);
    let d = doll(&mut g, 2);
    g.objects[d.0 as usize].controller = 3;
    assert_eq!(change(&mut g, |g| bolt(g, 0, obj(d))), [0, 0, -3, 0]);
}

#[test]
fn stuffy_doll_blocked_by_two_and_deathtouch_triggers_once_a_step() {
    let mut g = multi(4);
    let d = doll(&mut g, 3);
    let (hawk, bear) = (
        put(&mut g, 2, "Vampire Nighthawk"),
        put(&mut g, 2, "Grizzly Bears"),
    );
    let c = change(&mut g, |g| fight(g, 2, &[d], &[(hawk, d), (bear, d)], first));
    assert_eq!(
        c,
        [0, 0, 2, -4],
        "both blockers' damage; the Nighthawk's lifelink"
    );
    assert!(alive(&g, d), "lethal deathtouch damage doesn't destroy it");
    assert_eq!(change(&mut g, |g| bolt(g, 0, obj(d))), [0, 0, 0, -3], "again");
}

#[test]
fn stuffy_doll_asks_again_as_a_new_object() {
    let mut g = multi(4);
    let d = doll(&mut g, 1);
    // Bolted, and flickered in response: the old trigger is the old choice's.
    let (b, flicker) = (hand(&mut g, 0, "Lightning Bolt"), hand(&mut g, 0, "Cloudshift"));
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(d)));
    resolve_one(&mut g, first);
    assert_eq!(g.items.len(), 1, "its trigger");
    let c = change(&mut g, |g| {
        cast_with(g, flicker, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(d)),
            _ => Action::ChoosePlayer(2),
        })
    });
    assert_eq!(c, [0, -3, 0, 0]);
    assert_eq!(change(&mut g, |g| bolt(g, 0, obj(d))), [0, 0, -3, 0]);
}

#[test]
fn a_copy_of_stuffy_doll_chooses_its_own_player() {
    let mut g = multi(4);
    let d = doll(&mut g, 1);
    let image = hand(&mut g, 0, "Phantasmal Image");
    cast_with(&mut g, image, |g| {
        if g.legal_actions().contains(&Action::Pick(d)) {
            Action::Pick(d)
        } else {
            Action::ChoosePlayer(3)
        }
    });
    assert_eq!(g.def_of(image).name, "Stuffy Doll");
    let act_card = hand(&mut g, 0, "Blasphemous Act");
    let c = change(&mut g, |g| cast_with(g, act_card, first));
    assert_eq!(c, [0, -13, 0, -13]);
}

#[test]
fn the_links_gain_life_for_the_auras_controller() {
    for name in ["Spirit Link", "Vampiric Link"] {
        // Cast on your own creature.
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let link = hand(&mut g, 0, name);
        cast_with(&mut g, link, pick(vec![obj(bear)]));
        let c = change(&mut g, |g| fight(g, 1, &[bear], &[], first));
        assert_eq!(c, [2, -2], "{name}");
        // Four seats: seat 2's creature, stolen by seat 0, with seat 3's Aura.
        let mut g = multi(4);
        let bear = put(&mut g, 2, "Grizzly Bears");
        g.objects[bear.0 as usize].controller = 0;
        put_on(&mut g, 3, name, bear);
        let c = change(&mut g, |g| fight(g, 1, &[bear], &[], first));
        assert_eq!(c, [0, -2, 0, 2], "{name}: neither its controller nor its owner");
    }
}

#[test]
fn spirit_link_is_no_lifelink_and_both_happen() {
    let mut g = game2();
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    put_on(&mut g, 0, "Spirit Link", hawk);
    assert_eq!(change(&mut g, |g| fight(g, 1, &[hawk], &[], first)), [4, -2]);
    let mut g = multi(4);
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    put_on(&mut g, 2, "Spirit Link", hawk);
    let c = change(&mut g, |g| fight(g, 1, &[hawk], &[], first));
    assert_eq!(c, [2, -2, 2, 0], "lifelink for one, the trigger for the other");
}

#[test]
fn spirit_link_totals_a_steps_damage_and_survives_the_creature() {
    let mut g = game2();
    let rex = put(&mut g, 0, "Colossal Dreadmaw"); // 6/6 trample
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Shivan Dragon"));
    let link = put_on(&mut g, 0, "Spirit Link", rex);
    let mut fired = 0;
    let before = life(&g);
    declare(&mut g, 1, &[rex]);
    let mut blocks = vec![(a, rex), (b, rex)];
    while g.step != Step::Main2 {
        let act_now = match g.pending {
            Pending::DeclareBlockers(_) => match blocks.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        for e in act(&mut g, act_now) {
            fired += matches!(e, bolt_core::Event::Triggered { source } if source == link) as u32;
        }
    }
    assert_eq!(fired, 1, "one event for both blockers");
    assert!(!alive(&g, rex) && !alive(&g, link), "2 + 5 damage killed it");
    assert_eq!(g.players[0].life, before[0] + 6);
}

#[test]
fn vampiric_link_counts_noncombat_damage_after_changes() {
    let mut g = game2();
    let pinger = put(&mut g, 0, "Goblin Sharpshooter");
    put_on(&mut g, 0, "Vampiric Link", pinger);
    put(&mut g, 0, "Angrath's Marauders"); // double
    let c = change(&mut g, |g| {
        act(g, Action::Activate(pinger, 0));
        run(g, pick(vec![Target::Player(1)]));
    });
    assert_eq!(c, [2, -2]);
    // Prevented: Fog Bank's combat damage.
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let fog = put(&mut g, 1, "Fog Bank");
    put_on(&mut g, 0, "Vampiric Link", bear);
    let c = change(&mut g, |g| fight(g, 1, &[bear], &[(fog, bear)], first));
    assert_eq!(c, [0, 0]);
}

#[test]
fn vampiric_link_triggers_for_each_strike_of_a_double_striker() {
    let mut g = game2();
    let redcap = put(&mut g, 0, "Raging Redcap"); // 1/2 double strike
    let link = put_on(&mut g, 0, "Vampiric Link", redcap);
    let before = life(&g);
    declare(&mut g, 1, &[redcap]);
    let mut fired = 0;
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        for e in act(&mut g, a) {
            fired += matches!(e, bolt_core::Event::Triggered { source } if source == link) as u32;
        }
    }
    assert_eq!((fired, life(&g)), (2, vec![before[0] + 2, before[1] - 2]));
}

#[test]
fn fiendlash_uses_the_power_as_it_resolves() {
    let mut g = multi(4);
    let dragon = put(&mut g, 0, "Shivan Dragon"); // 5/5
    let lash = put(&mut g, 0, "Fiendlash");
    equip_to(&mut g, lash, dragon);
    assert_eq!(g.power(dragon), 7);
    assert!(g.keywords(dragon).has(Keywords::REACH));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(dragon)));
    let mut offered = Vec::new();
    resolve_one(&mut g, |g| {
        offered = g.legal_actions();
        Action::Target(Target::Player(2))
    });
    assert!(!offered.contains(&Action::Target(obj(dragon))), "no creature");
    g.objects[dragon.0 as usize].counters = 1; // it grows in response
    assert_eq!(change(&mut g, settle), [0, 0, -8, 0]);
}

#[test]
fn fiendlash_uses_the_last_power_of_a_creature_that_died() {
    for (gone, name) in [(false, "Grizzly Bears"), (true, "Shivan Dragon")] {
        let mut g = multi(4);
        let c = put(&mut g, 0, name);
        let lash = put_on(&mut g, 0, "Fiendlash", c);
        let power = g.power(c);
        let b = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(b));
        act(&mut g, Action::Target(obj(c)));
        // The Bears die to the Bolt itself, before the trigger is put on the stack.
        resolve_one(&mut g, |_| Action::Target(Target::Player(3)));
        let dealt = change(&mut g, |g| {
            if gone {
                let u = hand(g, 0, "Unsummon");
                cast_with(g, u, pick(vec![obj(c)]));
            } else {
                settle(g);
            }
        });
        assert!(!alive(&g, c) && alive(&g, lash));
        assert_eq!(dealt, [0, 0, 0, -power], "{name}");
    }
}

#[test]
fn fiendlash_with_a_lifelink_creature_that_left_gains_life() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Grizzly Bears");
    put_on(&mut g, 0, "Fiendlash", c);
    put_on(&mut g, 0, "Loxodon Warhammer", c); // +3/+0, lifelink
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(c)));
    resolve_one(&mut g, |_| Action::Target(Target::Player(2)));
    assert!(!alive(&g, c));
    assert_eq!(change(&mut g, settle), [7, 0, -7, 0], "2 + 2 + 3");
}

#[test]
fn fiendlash_triggers_once_for_two_blockers() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Colossal Dreadmaw");
    put_on(&mut g, 0, "Fiendlash", dragon); // 8/6 trample
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Savannah Lions"));
    let mut asked = 0;
    let c = change(&mut g, |g| {
        fight(g, 1, &[dragon], &[(a, dragon), (b, dragon)], |_| {
            asked += 1;
            Action::Target(Target::Player(1))
        })
    });
    assert_eq!((asked, c), (1, vec![0, -(8 - 2 - 1) - 8]));
}

#[test]
fn marauding_raptor_grows_only_if_a_dinosaur_was_dealt_damage() {
    let mut g = game2();
    let raptor = put(&mut g, 0, "Marauding Raptor");
    let ripjaw = hand(&mut g, 0, "Ripjaw Raptor"); // {2}{G}{G} 4/5
    assert_eq!(g.players[0].pool.len(), 0);
    let cards = g.players[0].hand.len();
    cast_with(&mut g, ripjaw, first);
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        3,
        "{{1}} less"
    );
    assert_eq!((g.obj(ripjaw).damage, g.power(raptor)), (2, 4));
    assert_eq!(g.players[0].hand.len(), cards, "enrage drew a card");
    let lions = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, lions, first);
    assert!(!alive(&g, lions));
    assert_eq!(g.power(raptor), 4, "not a Dinosaur");
    // A Dinosaur that dies of it counts.
    let tyrox = hand(&mut g, 0, "Tyrox, Saurid Tyrant"); // 4/1
    cast_with(&mut g, tyrox, first);
    assert!(!alive(&g, tyrox));
    assert_eq!(g.power(raptor), 6);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(raptor), 2, "until end of turn");
}

#[test]
fn marauding_raptor_gets_nothing_when_the_damage_is_prevented() {
    let mut g = game2();
    let raptor = put(&mut g, 0, "Marauding Raptor");
    wanderer(&mut g, 0);
    let ripjaw = hand(&mut g, 0, "Ripjaw Raptor");
    cast_with(&mut g, ripjaw, first);
    assert_eq!((g.obj(ripjaw).damage, g.power(raptor)), (0, 2));
}

#[test]
fn hercules_grows_the_first_time_each_turn() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hercules, Olympian Hero"); // 3/3
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Savannah Lions"));
    fight(&mut g, 1, &[h], &[(a, h), (b, h)], first);
    assert!(alive(&g, h), "indestructible");
    assert_eq!(
        g.obj(h).counters,
        1 + 2 + 2,
        "attacking, then both blockers' damage"
    );
    bolt(&mut g, 0, obj(h));
    assert_eq!(g.obj(h).counters, 5, "the second time this turn");
    turn_of(&mut g, 4, 1);
    bolt(&mut g, 1, obj(h));
    assert_eq!(g.obj(h).counters, 8, "a new turn");
}

#[test]
fn hercules_must_survive() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hercules, Olympian Hero");
    bolt(&mut g, 0, obj(h));
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    assert_eq!(g.obj(h).counters, 0);
}

#[test]
fn provoke_the_trolls_pumps_a_creature_dealt_damage() {
    let mut g = game2();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let p = hand(&mut g, 0, "Provoke the Trolls");
    cast_with(&mut g, p, pick(vec![obj(dragon)]));
    assert_eq!((g.obj(dragon).damage, g.power(dragon)), (3, 10));
    let p = hand(&mut g, 0, "Provoke the Trolls");
    let c = change(&mut g, |g| cast_with(g, p, pick(vec![Target::Player(1)])));
    assert_eq!(c, [0, -3]);
    let mut g = game2();
    wanderer(&mut g, 1);
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let p = hand(&mut g, 0, "Provoke the Trolls");
    cast_with(&mut g, p, pick(vec![obj(dragon)]));
    assert_eq!((g.obj(dragon).damage, g.power(dragon)), (0, 5), "prevented");
}

#[test]
fn cut_propulsion_doubles_for_a_flier() {
    let mut g = game2();
    let (rex, dragon) = (
        put(&mut g, 1, "Hercules, Olympian Hero"),
        put(&mut g, 1, "Vampire Nighthawk"),
    );
    g.objects[rex.0 as usize].counters = 1; // 4/4
    let c = hand(&mut g, 0, "Cut Propulsion");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(rex)));
    settle(&mut g);
    assert!(!alive(&g, rex), "4 damage from itself");
    let c = hand(&mut g, 0, "Cut Propulsion");
    let gained = change(&mut g, |g| cast_with(g, c, pick(vec![obj(dragon)])));
    assert!(!alive(&g, dragon));
    assert_eq!(gained, [0, 4], "its own lifelink: twice its power");
}

#[test]
fn dissipation_field_returns_each_permanent_to_its_owner() {
    let mut g = multi(4);
    put(&mut g, 2, "Dissipation Field");
    let (bear, stolen) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 3, "Savannah Lions"));
    g.objects[stolen.0 as usize].controller = 0;
    fight(&mut g, 2, &[bear, stolen], &[], first);
    assert_eq!((g.obj(bear).zone, g.obj(stolen).zone), (Zone::Hand, Zone::Hand));
    assert!(g.players[0].hand.contains(&bear) && g.players[3].hand.contains(&stolen));
    // Not a spell's damage, and not damage to someone else.
    let before = g.battlefield.len();
    bolt(&mut g, 0, Target::Player(2));
    let pinger = put(&mut g, 0, "Goblin Sharpshooter");
    act(&mut g, Action::Activate(pinger, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.battlefield.len(), before + 1);
}

#[test]
fn existing_damage_triggers_and_lifelink_are_unchanged() {
    // The same turn with and without a card of this piece in the game.
    let run_with = |ours: bool| {
        let mut g = game2();
        if ours {
            put(&mut g, 1, "Hercules, Olympian Hero");
        }
        assert_eq!(g.w4c_dmgtrig.on, ours);
        put(&mut g, 0, "Coastal Piracy"); // deals combat damage to an opponent
        let (ripjaw, hawk) = (
            put(&mut g, 0, "Ripjaw Raptor"),     // is dealt damage
            put(&mut g, 0, "Vampire Nighthawk"), // lifelink
        );
        bolt(&mut g, 0, obj(ripjaw));
        fight(&mut g, 1, &[ripjaw, hawk], &[], yes_or_first);
        (life(&g), g.players[0].hand.len(), g.obj(ripjaw).damage)
    };
    let without = run_with(false);
    assert_eq!(run_with(true), without);
    assert_eq!(without.0, [42, 34]);
}

// ---- From the review ----

#[test]
fn dissipation_field_leaves_the_planeswalker_when_her_emblem_deals_the_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Dissipation Field");
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].loyalty = 8;
        act(&mut g, Action::Loyalty(chandra, 2));
        settle(&mut g);
        assert_eq!(g.emblems.len(), 1);
        let dealt = lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1)));
        assert_eq!(dealt, 3 + 1, "the Bolt, and the emblem for the one mana");
        assert!(alive(&g, chandra), "the emblem is the source, no permanent");
        // Her own ability's damage is hers.
        let mut g = multi(n);
        put(&mut g, 1, "Dissipation Field");
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].loyalty = 3;
        act(&mut g, Action::Loyalty(chandra, 0));
        run(&mut g, pick(vec![Target::Player(1)]));
        assert_eq!(g.obj(chandra).zone, Zone::Hand);
    }
}

/// Seat 0 casts Ripjaw Raptor (4/5) with `raptor` out, up to Marauding Raptor's trigger on the stack.
fn raptor_triggers(g: &mut Game) -> ObjId {
    let ripjaw = hand(g, 0, "Ripjaw Raptor");
    act(g, Action::Cast(ripjaw));
    resolve_one(g, first);
    assert_eq!((g.items.len(), g.obj(ripjaw).damage), (1, 0), "its trigger waits");
    ripjaw
}

#[test]
fn marauding_raptor_that_came_back_is_another_creature() {
    let mut g = game2();
    let raptor = put(&mut g, 0, "Marauding Raptor");
    let ripjaw = raptor_triggers(&mut g);
    let flicker = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, flicker, pick(vec![obj(raptor)]));
    assert!(alive(&g, raptor));
    assert_eq!(g.obj(ripjaw).damage, 2, "the old one still deals it");
    assert_eq!(g.power(raptor), 2, "the new one gets nothing");
}

#[test]
fn marauding_raptor_that_left_deals_damage_as_it_last_was() {
    let mut g = multi(4);
    let raptor = put(&mut g, 3, "Marauding Raptor");
    g.objects[raptor.0 as usize].controller = 0; // stolen
    put_on(&mut g, 0, "Loxodon Warhammer", raptor); // lifelink
    let ripjaw = raptor_triggers(&mut g);
    let u = hand(&mut g, 0, "Unsummon");
    let c = change(&mut g, |g| cast_with(g, u, pick(vec![obj(raptor)])));
    assert_eq!((g.obj(raptor).zone, g.obj(ripjaw).damage), (Zone::Hand, 2));
    assert_eq!(c, [2, 0, 0, 0], "lifelink, for its last controller");
}

/// Seat 0 casts Slip Out the Back on `c` (a +1/+1 counter, and it phases out); all resolves.
fn slip_out(g: &mut Game, c: ObjId) {
    let slip = hand(g, 0, "Slip Out the Back");
    cast_with(g, slip, pick(vec![obj(c)]));
    assert!(g.phased_out_now(c));
}

#[test]
fn a_phased_out_permanent_is_neither_returned_nor_given_counters() {
    let mut g = multi(4);
    put(&mut g, 2, "Dissipation Field");
    let bear = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, 2, &[bear]);
    advance(&mut g, |g| !g.items.is_empty());
    slip_out(&mut g, bear);
    assert!(!g.players[0].hand.contains(&bear));
    let mut g = game2();
    let h = put(&mut g, 0, "Hercules, Olympian Hero");
    g.objects[h.0 as usize].counters = 2; // 5/5
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(h)));
    resolve_one(&mut g, first);
    assert_eq!(g.items.len(), 1, "his trigger");
    slip_out(&mut g, h);
    assert_eq!(g.obj(h).counters, 3, "only Slip Out the Back's");
}

#[test]
fn fiendlash_uses_the_last_power_of_a_creature_that_phased_out() {
    let mut g = multi(4);
    let dragon = put(&mut g, 0, "Shivan Dragon"); // 5/5
    put_on(&mut g, 0, "Fiendlash", dragon);
    put_on(&mut g, 0, "Loxodon Warhammer", dragon); // +3/+0, lifelink
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(dragon)));
    resolve_one(&mut g, |_| Action::Target(Target::Player(2)));
    // The Equipment phases out with it, but it had 5 + 2 + 3 + 1 power, and lifelink.
    assert_eq!(change(&mut g, |g| slip_out(g, dragon)), [11, 0, -11, 0]);
}
