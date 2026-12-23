//! Push 4 core piece prevent. Scripts in src/scripts/w4_c_prevent.rs. Helpers copied from tests/w4_c_dmgmod.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::EmblemKind;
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

/// Passes until `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::Priority(p));
}

/// Mountains enough for many red spells in one turn.
fn mountains(g: &mut Game, p: usize) {
    for _ in 0..8 {
        put(g, p, "Mountain");
    }
}

/// Casts `card` with `target`, and leaves it on the stack.
fn cast_only(g: &mut Game, cast: Action, target: Option<Target>) {
    act(g, cast);
    if let Some(t) = target {
        act(g, Action::Target(t));
    }
    assert!(!g.items.is_empty());
}

/// `card` is cast and resolves, answering its color question with `k` (WUBRG).
fn cast_choosing(g: &mut Game, card: ObjId, p: usize, k: u8) {
    let mut asked = 0;
    cast_with(g, card, |g| {
        assert_eq!(g.pending, Pending::Decide(p));
        assert_eq!(g.legal_actions(), [0, 1, 2, 3, 4].map(Action::Mode));
        asked += 1;
        Action::Mode(k)
    });
    assert_eq!(asked, 1);
}

#[test]
fn every_lane_w4_c_prevent_card_is_supported() {
    // Parked:
    // Prismatic Strands: [needs:cost] "Flashback—Tap an untapped white creature you control.": a flashback cost that taps a creature of a color, piece addcost's `mana_ext.w4c_addcost.flashback_objects` (branch core-w4-addcost). The effect is done (W4cPreventEffect::ColorOfYourChoiceThisTurn), and the script waits in a comment in scripts/w4_c_prevent.rs.
    for name in bolt_cards::scripts::W4_C_PREVENT_SCRIPTED {
        supported(name);
    }
}

#[test]
fn emmara_protects_only_your_creature_tokens() {
    let mut g = multi(4);
    let pyromancer = put(&mut g, 0, "Young Pyromancer");
    bolt(&mut g, 0, Target::Player(2));
    let token = tokens(&g, 0, "Elemental")[0];
    let emmara = put(&mut g, 0, "Emmara Tandris");
    bolt(&mut g, 0, obj(token));
    assert!(alive(&g, token), "3 damage to a 1/1 prevented");
    assert_eq!(g.obj(token).damage, 0);
    bolt(&mut g, 0, obj(pyromancer));
    assert!(!alive(&g, pyromancer), "not a token");
    // Seat 2's tokens are not Emmara's controller's.
    turn_of(&mut g, 5, 2);
    put(&mut g, 2, "Young Pyromancer");
    bolt(&mut g, 2, Target::Player(3));
    let theirs = tokens(&g, 2, "Elemental")[0];
    bolt(&mut g, 2, obj(theirs));
    assert!(!alive(&g, theirs));
    bolt(&mut g, 2, obj(token));
    assert!(alive(&g, token));
    let blade = hand(&mut g, 2, "Doom Blade");
    cast_with(&mut g, blade, pick(vec![obj(emmara)]));
    assert!(!alive(&g, emmara));
    bolt(&mut g, 2, obj(token));
    assert!(!alive(&g, token), "nothing protects it now");
}

#[test]
fn bitter_feud_links_the_two_chosen_players() {
    let mut g = multi(4);
    mountains(&mut g, 0);
    let feud = hand(&mut g, 0, "Bitter Feud");
    let mut asked = Vec::new();
    cast_with(&mut g, feud, |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(matches!(g.decision, Some(Decision::ChoosePlayer { .. })));
        asked.push(g.legal_actions().len());
        Action::ChoosePlayer(if asked.len() == 1 { 0 } else { 2 })
    });
    assert_eq!(asked, [4, 3], "two different players");
    assert_eq!(lost(&mut g, 2, |g| bolt(g, 0, Target::Player(2))), 6);
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
    assert_eq!(
        lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))),
        3,
        "not themselves"
    );
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let other = put(&mut g, 1, "Colossal Dreadmaw");
    bolt(&mut g, 0, obj(theirs));
    assert!(!alive(&g, theirs), "6 to a permanent of the other chosen player");
    bolt(&mut g, 0, obj(other));
    assert!(alive(&g, other));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(lost(&mut g, 2, |g| fight(g, 2, &[bear], &[], first)), 4);
    // Both ways, whoever controls the Feud.
    turn_of(&mut g, 4, 1);
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 1, Target::Player(0))), 3);
    turn_of(&mut g, 5, 2);
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 2, Target::Player(0))), 6);
}

#[test]
fn bitter_feud_with_two_players_asks_nothing() {
    let mut g = game2();
    let feud = hand(&mut g, 0, "Bitter Feud");
    cast_with(&mut g, feud, |g| panic!("asked {:?}", g.decision));
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 6);
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3);
}

#[test]
fn hindervines_stops_creatures_without_a_plus_counter() {
    let mut g = multi(4);
    let (bear, grown) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[grown.0 as usize].counters = 1;
    let blocker = put(&mut g, 2, "Grizzly Bears");
    let vines = hand(&mut g, 0, "Hindervines");
    cast_with(&mut g, vines, first);
    let dealt = lost(&mut g, 2, |g| {
        fight(g, 2, &[bear, grown], &[(blocker, bear)], first)
    });
    assert_eq!(dealt, 3, "only the 3/3 with a counter");
    assert!(alive(&g, bear) && alive(&g, blocker));
    assert_eq!(lost(&mut g, 2, |g| bolt(g, 0, Target::Player(2))), 3, "noncombat");
    // The turn is over: so is the prevention.
    turn_of(&mut g, 7, 0);
    assert_eq!(lost(&mut g, 2, |g| fight(g, 2, &[bear], &[], first)), 2);
}

#[test]
fn pack_leader_protects_your_dogs_when_it_attacks() {
    let mut g = multi(4);
    let leader = put(&mut g, 0, "Pack Leader");
    let hound = put(&mut g, 0, "Patrol Hound");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(hound), g.power(leader), g.power(bear)), (3, 2, 2));
    let angels: Vec<ObjId> = (0..3).map(|_| put(&mut g, 2, "Serra Angel")).collect();
    let blocks = [(angels[0], leader), (angels[1], hound), (angels[2], bear)];
    fight(&mut g, 2, &[leader, hound, bear], &blocks, first);
    assert!(alive(&g, leader) && alive(&g, hound));
    assert!(!alive(&g, bear), "not a Dog");
    assert_eq!(g.obj(angels[1]).damage, 3, "the Dogs' own damage is dealt");
    bolt(&mut g, 0, obj(hound));
    assert!(!alive(&g, hound), "noncombat damage");
    // Not attacking: no prevention.
    turn_of(&mut g, 7, 0);
    let hound = put(&mut g, 0, "Patrol Hound");
    fight(&mut g, 2, &[hound], &[(angels[0], hound)], first);
    assert!(!alive(&g, hound));
}

#[test]
fn loyal_unicorn_needs_your_commander() {
    for with in [false, true] {
        let mut g = multi(4);
        let unicorn = put(&mut g, 0, "Loyal Unicorn");
        let bear = put(&mut g, 0, "Grizzly Bears");
        if with {
            let c = put(&mut g, 0, "Bello, Bard of the Brambles");
            g.commanders[0] = Some(c);
        }
        let angel = put(&mut g, 2, "Serra Angel");
        fight(&mut g, 2, &[bear], &[(angel, bear)], first);
        assert_eq!(alive(&g, bear), with);
        assert_eq!(g.obj(angel).damage, 2, "damage by your creatures is dealt");
        if with {
            assert!(!g.obj(bear).tapped, "it had vigilance");
            bolt(&mut g, 0, obj(unicorn));
            assert_eq!(g.obj(unicorn).damage, 3, "noncombat damage");
            turn_of(&mut g, 4, 1);
            assert!(!g.keywords(bear).has(Keywords::VIGILANCE), "until end of turn");
        }
    }
}

#[test]
fn chant_of_vitu_ghazi_gives_its_caster_all_the_life_at_once() {
    let mut g = multi(4);
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions"));
    let mate = put(&mut g, 2, "Ajani's Pridemate");
    let chant = hand(&mut g, 2, "Chant of Vitu-Ghazi");
    declare(&mut g, 1, &[a, b]);
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(chant));
    advance(&mut g, |g| {
        g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    let before = life(&g);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    let mut want = before;
    want[2] += 4;
    assert_eq!(
        life(&g),
        want,
        "2 + 2 prevented, seat 1 untouched, the life is seat 2's"
    );
    assert_eq!(g.obj(mate).counters, 1, "one gain, not one per creature");
    assert_eq!(
        lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))),
        3,
        "not a creature"
    );
}

#[test]
fn chant_of_vitu_ghazi_counts_one_effects_damage_as_one_gain() {
    let mut g = multi(4);
    mountains(&mut g, 0);
    let mate = put(&mut g, 0, "Ajani's Pridemate");
    let chant = hand(&mut g, 0, "Chant of Vitu-Ghazi");
    cast_with(&mut g, chant, first);
    let giant = hand(&mut g, 0, "Magma Giant");
    let before = life(&g);
    cast_with(&mut g, giant, first);
    // 2 damage to each of four players and of two creatures.
    let mut want = before;
    want[0] += 12;
    assert_eq!(life(&g), want);
    assert_eq!(g.obj(mate).counters, 1);
}

#[test]
fn chant_of_vitu_ghazi_gives_life_with_other_prevention_on() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let guard = put(&mut g, 1, "Guard Gomazoa");
        for name in ["Hindervines", "Chant of Vitu-Ghazi"] {
            let card = hand(&mut g, 0, name);
            cast_with(&mut g, card, first);
        }
        // Seat 1's own prevention: it wouldn't choose the Chant, which gives seat 0 life.
        let before = life(&g);
        fight(&mut g, 1, &[bears], &[(guard, bears)], first);
        let mut want = before;
        want[0] += 1; // the Gomazoa's 1 to seat 0's Bears: seat 0 chooses the Chant
        assert_eq!(life(&g), want, "{n} seats");
        assert_eq!((g.obj(bears).damage, g.obj(guard).damage), (0, 0));
    }
}

#[test]
fn urzas_rage_kicked_leaves_deflecting_palm_waiting() {
    for n in [2, 4] {
        let mut g = multi(n);
        mountains(&mut g, 0);
        let rage = hand(&mut g, 0, "Urza's Rage");
        let palm = hand(&mut g, 1, "Deflecting Palm");
        cast_only(&mut g, Action::CastKicked(rage), Some(Target::Player(1)));
        priority_to(&mut g, 1);
        act(&mut g, Action::Cast(palm));
        let before = life(&g);
        let mut chosen = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            let source = Action::Pick(rage);
            if l.contains(&source) {
                chosen = true;
                source
            } else {
                l[0]
            }
        });
        assert!(chosen);
        let mut want = before;
        want[1] -= 10;
        assert_eq!(life(&g), want, "{n} seats: nothing prevented, nothing dealt back");
        assert_eq!(g.damage_shields.len(), 1, "not used up (CR 615.12)");
    }
}

#[test]
fn sehts_tiger_doesnt_stop_a_red_planeswalkers_emblem() {
    for n in [2, 4] {
        let mut g = multi(n);
        mountains(&mut g, 0);
        // The emblem's trigger, as Chandra's third ability makes it.
        let chandra = graveyard(&mut g, 0, "Chandra, Dressed to Kill");
        let kind = EmblemKind::OnYourColorSpellCast { color: 3, trigger: 0 };
        g.emblems.push((0, kind, chandra));
        let tiger = hand(&mut g, 0, "Seht's Tiger");
        cast_choosing(&mut g, tiger, 0, 3); // red
        let card = hand(&mut g, 0, "Lightning Bolt");
        let before = life(&g);
        act(&mut g, Action::Cast(card));
        let mut asked = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            let you = Action::Target(Target::Player(0));
            asked += 1;
            if asked == 1 {
                assert!(!l.contains(&you), "the Bolt is red");
                Action::Target(Target::Player(1))
            } else {
                assert!(l.contains(&you), "an emblem is colorless");
                you
            }
        });
        assert_eq!(asked, 2);
        let mut want = before;
        want[0] -= 1; // one mana was spent
        want[1] -= 3;
        assert_eq!(life(&g), want, "{n} seats");
    }
}

#[test]
fn chant_of_vitu_ghazi_has_convoke() {
    let mut g = game_with(2, 1); // five lands
    let chant = hand(&mut g, 0, "Chant of Vitu-Ghazi");
    assert!(!g.legal_actions().contains(&Action::Cast(chant)));
    for _ in 0..4 {
        put(&mut g, 0, "Savannah Lions");
    }
    assert!(
        g.legal_actions().contains(&Action::Cast(chant)),
        "{{6}}{{W}}{{W}} with four white creatures"
    );
}

#[test]
fn urzas_rage_kicked_gets_through_prevention() {
    for kicked in [false, true] {
        let mut g = multi(4);
        mountains(&mut g, 0);
        let rage = hand(&mut g, 0, "Urza's Rage");
        let riot = hand(&mut g, 2, "Riot Control");
        let counter = hand(&mut g, 3, "Counterspell");
        let cast = if kicked {
            Action::CastKicked(rage)
        } else {
            Action::Cast(rage)
        };
        cast_only(&mut g, cast, Some(Target::Player(2)));
        priority_to(&mut g, 2);
        act(&mut g, Action::Cast(riot)); // "Prevent all damage that would be dealt to you this turn."
        priority_to(&mut g, 3);
        cast_only(&mut g, Action::Cast(counter), Some(obj(rage)));
        let before = life(&g);
        let gained = g.creatures(0).count() + g.creatures(1).count() + g.creatures(3).count();
        settle(&mut g);
        let mut want = before;
        want[2] += gained as i32 - if kicked { 10 } else { 0 };
        assert_eq!(life(&g), want, "kicked: {kicked}; it can't be countered");
        assert_eq!(
            lost(&mut g, 2, |g| bolt(g, 0, Target::Player(2))),
            0,
            "still prevented"
        );
    }
}

#[test]
fn urzas_rage_deals_three_or_ten() {
    let mut g = game2();
    mountains(&mut g, 0);
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let rage = hand(&mut g, 0, "Urza's Rage");
    cast_with(&mut g, rage, pick(vec![obj(dreadmaw)]));
    assert_eq!(g.obj(dreadmaw).damage, 3);
    let rage = hand(&mut g, 0, "Urza's Rage");
    act(&mut g, Action::CastKicked(rage));
    let dealt = lost(&mut g, 1, |g| run(g, pick(vec![Target::Player(1)])));
    assert_eq!(dealt, 10);
}

#[test]
fn sehts_tiger_gives_you_protection_from_a_color_until_end_of_turn() {
    let mut g = multi(4);
    mountains(&mut g, 0);
    let tiger = hand(&mut g, 0, "Seht's Tiger");
    cast_choosing(&mut g, tiger, 0, 3); // red
    let card = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(card));
    let targets = g.legal_actions();
    assert!(
        !targets.contains(&Action::Target(Target::Player(0))),
        "your own too"
    );
    assert!((1..4).all(|q| targets.contains(&Action::Target(Target::Player(q)))));
    act(&mut g, Action::Target(obj(tiger))); // you have protection, not your creatures
    settle(&mut g);
    assert!(!alive(&g, tiger));
    // Damage that doesn't target: Magma Giant is red.
    let before = life(&g);
    let giant = hand(&mut g, 0, "Magma Giant");
    cast_with(&mut g, giant, first);
    assert_eq!(life(&g), [before[0], before[1] - 2, before[2] - 2, before[3] - 2]);
    // Black isn't red.
    let sign = hand(&mut g, 0, "Sign in Blood");
    assert_eq!(
        lost(&mut g, 0, |g| cast_with(g, sign, pick(vec![Target::Player(0)]))),
        2
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(
        lost(&mut g, 0, |g| bolt(g, 1, Target::Player(0))),
        3,
        "the turn is over"
    );
}

#[test]
fn sehts_tiger_in_response_makes_a_spell_on_you_fizzle() {
    for (k, fizzles) in [(3, true), (0, false)] {
        let mut g = multi(4);
        turn_of(&mut g, 5, 2);
        let tiger = hand(&mut g, 0, "Seht's Tiger");
        let card = hand(&mut g, 2, "Lightning Bolt");
        let before = life(&g);
        cast_only(&mut g, Action::Cast(card), Some(Target::Player(0)));
        priority_to(&mut g, 0);
        cast_choosing(&mut g, tiger, 0, k);
        let mut want = before;
        want[0] -= if fizzles { 0 } else { 3 };
        assert_eq!(life(&g), want, "color {k}");
    }
}

#[test]
fn sehts_tiger_sheds_auras_of_that_color() {
    for (k, falls) in [(2, true), (3, false)] {
        let mut g = multi(4);
        let curse = put(&mut g, 2, "Curse of Disturbance"); // black
        g.objects[curse.0 as usize].enchanted_player = Some(0);
        let other = put(&mut g, 2, "Curse of Disturbance");
        g.objects[other.0 as usize].enchanted_player = Some(1);
        let tiger = hand(&mut g, 0, "Seht's Tiger");
        cast_choosing(&mut g, tiger, 0, k);
        assert_eq!(alive(&g, curse), !falls, "color {k}");
        assert!(alive(&g, other), "on another player");
    }
}

#[test]
fn guard_gomazoa_takes_no_combat_damage() {
    let mut g = game2();
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    let guard = put(&mut g, 1, "Guard Gomazoa");
    fight(&mut g, 1, &[dreadmaw], &[(guard, dreadmaw)], first);
    assert!(alive(&g, guard));
    assert_eq!(g.obj(dreadmaw).damage, 1, "its own damage is dealt");
    bolt(&mut g, 0, obj(guard));
    assert!(!alive(&g, guard), "noncombat damage");
}

#[test]
fn tomik_adds_one_to_noncombat_damage_to_opponents() {
    let mut g = multi(4);
    let tomik = put(&mut g, 0, "Tomik, Izzet Sparkmage");
    assert_eq!(lost(&mut g, 2, |g| bolt(g, 0, Target::Player(2))), 4);
    assert_eq!((g.power(tomik), g.toughness(tomik)), (2, 3), "prowess");
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3, "not you");
    let (theirs, mine) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 0, "Serra Angel"));
    bolt(&mut g, 0, obj(theirs));
    bolt(&mut g, 0, obj(mine));
    assert!(!alive(&g, theirs) && alive(&g, mine));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        lost(&mut g, 2, |g| fight(g, 2, &[bear], &[], first)),
        2,
        "combat damage"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(
        lost(&mut g, 2, |g| bolt(g, 1, Target::Player(2))),
        3,
        "their source"
    );
}

#[test]
fn the_sound_of_drums_doubles_combat_damage_and_comes_back() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let drums = hand(&mut g, 0, "The Sound of Drums");
    cast_with(&mut g, drums, pick(vec![obj(bear)]));
    let zcc = g.obj(bear).zcc;
    assert_eq!(g.obj(drums).attached_to, Some((bear, zcc)));
    assert!(g.is_goaded(bear));
    assert_eq!(lost(&mut g, 2, |g| fight(g, 2, &[bear], &[], first)), 4);
    bolt(&mut g, 0, obj(bear));
    assert_eq!(g.obj(drums).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(drums, 0));
    settle(&mut g);
    assert_eq!(g.obj(drums).zone, Zone::Hand);
}

#[test]
fn impractical_joke_stops_prevention_with_or_without_a_target() {
    for target in [false, true] {
        let mut g = game2();
        let guard = put(&mut g, 1, "Guard Gomazoa");
        let vines = hand(&mut g, 0, "Hindervines");
        cast_with(&mut g, vines, first);
        let joke = hand(&mut g, 0, "Impractical Joke");
        cast_with(&mut g, joke, |g| {
            let l = g.legal_actions();
            let at = Action::Target(obj(guard));
            assert!(l.contains(&at));
            assert!(!l.contains(&Action::Target(Target::Player(1))), "no players");
            if target {
                at
            } else {
                *l.iter()
                    .find(|a| !matches!(a, Action::Target(_)))
                    .expect("up to one")
            }
        });
        assert_eq!(alive(&g, guard), !target);
        let bear = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(lost(&mut g, 1, |g| fight(g, 1, &[bear], &[], first)), 2);
        turn_of(&mut g, 5, 0);
        let vines = hand(&mut g, 0, "Hindervines");
        cast_with(&mut g, vines, first);
        assert_eq!(
            lost(&mut g, 1, |g| fight(g, 1, &[bear], &[], first)),
            0,
            "that turn only"
        );
    }
}

#[test]
fn pyrewood_gearhulk_pumps_others_and_stops_prevention() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let vines = hand(&mut g, 0, "Hindervines");
    cast_with(&mut g, vines, first);
    let hulk = hand(&mut g, 0, "Pyrewood Gearhulk");
    cast_with(&mut g, hulk, first);
    assert_eq!((g.power(bear), g.power(theirs), g.power(hulk)), (4, 2, 7));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE) && g.keywords(bear).has(Keywords::MENACE));
    assert_eq!(lost(&mut g, 2, |g| fight(g, 2, &[bear], &[], first)), 4);
    assert!(!g.obj(bear).tapped);
}

/// Random play with this piece's cards in every deck: there's always a legal action, every one offered
/// is accepted, and nothing panics.
#[test]
fn random_games_with_this_pieces_cards() {
    let filler = [
        "Lightning Bolt",
        "Grizzly Bears",
        "Patrol Hound",
        "Young Pyromancer",
        "Magma Giant",
        "Ajani's Pridemate",
        "Curse of Disturbance",
        "Selfless Squire",
    ];
    let mut deck: Vec<usize> = Vec::new();
    for name in bolt_cards::scripts::W4_C_PREVENT_SCRIPTED.iter().chain(&filler) {
        deck.extend([cid(name); 3]);
    }
    for land in ["Plains", "Mountain", "Forest", "Swamp"] {
        deck.extend([cid(land); 12]);
    }
    let cmd = [cid("Bello, Bard of the Brambles")];
    let mut color_questions = 0;
    for (n, seeds) in [(2, 20), (4, 10)] {
        for seed in 0..seeds {
            let decks = vec![deck.as_slice(); n];
            let cmds = vec![cmd.as_slice(); n];
            let options = CommanderOptions {
                starting_life: 20,
                auto_command_zone: [false; MAX_SEATS],
            };
            let defs = set("CMD").unwrap().defs.clone();
            let mut g = Game::new_commander_seats(defs, &decks, &cmds, options, seed, 0);
            g.multi_combat = n > 2;
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            for _ in 0..2000 {
                if g.is_over() {
                    break;
                }
                let legal = g.legal_actions();
                assert!(!legal.is_empty(), "seed {seed}: {:?} {:?}", g.pending, g.decision);
                if let Some(Decision::LpPbAsk { .. }) = g.decision {
                    assert_eq!(legal, [0, 1, 2, 3, 4].map(Action::Mode));
                    color_questions += 1;
                }
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                act(&mut g, legal[(x >> 8) as usize % legal.len()]);
            }
        }
    }
    assert!(color_questions > 0, "Seht's Tiger resolved in some game");
}
