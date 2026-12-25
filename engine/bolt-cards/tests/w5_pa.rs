//! Cards push 5, lane PA: Commander precon cards (src/scripts/w5_pa.rs). Helpers from handoff/push4/test_helpers.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

#[test]
fn stitch_together_returns_to_hand_or_with_threshold_to_the_battlefield() {
    for threshold in [false, true] {
        let mut g = game2();
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let filler = if threshold { 6 } else { 5 };
        for _ in 0..filler {
            graveyard(&mut g, 0, "Plains");
        }
        let c = hand(&mut g, 0, "Stitch Together");
        cast_with(&mut g, c, pick(vec![obj(angel)]));
        // Seven cards with the angel (and the spell's not there yet as it resolves).
        let want = if threshold { Zone::Battlefield } else { Zone::Hand };
        assert_eq!(zone(&g, angel), want, "threshold {threshold}");
        if threshold {
            assert_eq!(g.obj(angel).controller, 0);
        }
    }
}

#[test]
fn overseer_of_the_damned_may_destroy_and_makes_zombies_for_opponents_nontoken_deaths() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Llanowar Elves");
    let mine = put(&mut g, 0, "Memnite");
    let c = hand(&mut g, 0, "Overseer of the Damned");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(theirs))) {
            Action::Target(obj(theirs))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(
        zone(&g, theirs),
        Zone::Graveyard,
        "the may destroy, at a non-adjacent opponent"
    );
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1, "seat 2's nontoken creature died");
    assert!(g.obj(z[0]).tapped);
    assert!(g.def_of(z[0]).colors[2] && g.power(z[0]) == 2 && g.toughness(z[0]) == 2);
    // Your own creature dying makes nothing.
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(mine)]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "own creature");
    // An opponent's token dying makes nothing either; their nontoken creature does.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let tok = z[0];
    g.objects[tok.0 as usize].controller = 3;
    cast_with(&mut g, bolt, pick(vec![obj(tok)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 0, "the stolen token died");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(other)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "seat 2's elves");
    assert!(tokens(&g, 1, "Zombie").is_empty() && tokens(&g, 2, "Zombie").is_empty());
}

#[test]
fn overseer_of_the_damned_destroy_is_optional() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Overseer of the Damned");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            asked = true;
            Action::No
        } else if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else {
            l[0]
        }
    });
    assert!(asked, "the destroy is a may");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn devastation_tide_bounces_every_nonland_permanent() {
    let mut g = game_n(3);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let land = g.permanents(1).find(|&x| g.def_of(x).types.land).unwrap();
    let c = hand(&mut g, 0, "Devastation Tide");
    cast_with(&mut g, c, first);
    assert_eq!(
        [zone(&g, bears), zone(&g, ring), zone(&g, land)],
        [Zone::Hand, Zone::Hand, Zone::Battlefield]
    );
    assert_eq!(g.obj(bears).controller, 2, "to its owner's hand");
}

#[test]
fn devastation_tide_has_miracle() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = top(&mut g, 0, "Devastation Tide");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(g.decision, Some(Decision::LpNsMiracleReveal { card: c }));
    act(&mut g, Action::Yes);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::CastAlternative(c));
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 2, "{{1}}{{U}}");
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn clouds_limit_break_cross_slash_takes_only_a_tapped_creature() {
    let mut g = game2();
    let up = put(&mut g, 1, "Grizzly Bears");
    let down = put(&mut g, 1, "Serra Angel");
    tap(&mut g, down);
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&down) && !offered.contains(&up));
    act(&mut g, Action::Target(obj(down)));
    settle(&mut g);
    assert_eq!(
        [zone(&g, up), zone(&g, down)],
        [Zone::Battlefield, Zone::Graveyard]
    );
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 2, "{{1}}{{W}} + {{0}}");
}

#[test]
fn clouds_limit_break_blade_beam_one_tapped_creature_per_controller() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Serra Angel");
    let x = put(&mut g, 3, "Llanowar Elves");
    let untapped = put(&mut g, 1, "Memnite");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for id in [a, b, x, mine] {
        tap(&mut g, id);
    }
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&untapped));
    act(&mut g, Action::Target(obj(a)));
    let next = object_targets(&g);
    assert!(!next.contains(&b), "seat 2 already has a target");
    assert!(next.contains(&x) && next.contains(&mine));
    act(&mut g, Action::Target(obj(x)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        [
            zone(&g, a),
            zone(&g, b),
            zone(&g, x),
            zone(&g, untapped),
            zone(&g, mine)
        ],
        [
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Battlefield
        ]
    );
}

#[test]
fn clouds_limit_break_omnislash_destroys_every_tapped_creature() {
    let mut g = multi(3);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let up = put(&mut g, 2, "Memnite");
    for id in [a, b, mine] {
        tap(&mut g, id);
    }
    let c = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(
        [zone(&g, a), zone(&g, b), zone(&g, mine), zone(&g, up)],
        [
            Zone::Graveyard,
            Zone::Graveyard,
            Zone::Graveyard,
            Zone::Battlefield
        ]
    );
}

#[test]
fn phantom_nantuko_prevents_damage_by_losing_a_counter_and_grows_by_tapping() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Phantom Nantuko");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.obj(c).counters, 2);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(
        (g.obj(c).counters, g.obj(c).damage),
        (1, 0),
        "prevented, one counter off"
    );
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "summoning sick"
    );
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(c).counters, 2);
}

#[test]
fn every_lane_w5_pa_card_is_supported() {
    // Parked, one line per card:
    // Anger: [needs:other] no static ability that works from the graveyard ("as long as this card is in your graveyard and you control a Mountain").
    // Bastion Protector: [needs:other] no static scope for "commander creatures you control" (+2/+2 and indestructible).
    // Necromantic Selection: [needs:choice] return one creature card "put into a graveyard this way" of the caster's choice, as a black Zombie.
    // Destroy Evil: [needs:other] no "creature with toughness 4 or greater" target filter.
    // Multani, Yavimaya's Avatar: [needs:cost][needs:count] return two lands you control as a graveyard activation cost; +1/+1 per land you control and land card in your graveyard.
    // Wild Ricochet: [needs:copy] change the targets of target spell, then copy it.
    // Profane Command: [needs:other] "choose two" modes with X, and "up to X target creatures".
    // Shimmer Myr: [needs:other] artifact spells (only) as though they had flash.
    // Liliana, Death's Majesty: [needs:other] −3 reanimates one target as a black Zombie (no colour-adding reanimate; the +1 and −7 alone would fit).
    // Armory Automaton: [needs:other] attach any number of target Equipment, anyone's, to it (AttachSlotToSource is your Equipment only).
    // Witch's Clinic: [needs:other] no "target commander" filter.
    // Verge Rangers: [needs:branch] play lands from the top only while an opponent controls more lands than you.
    // Arbiter of Knollridge: [needs:multiplayer] each player's life total becomes the highest among all players.
    // Curse of Chaos: [needs:multiplayer][needs:branch] the attacking player (not the enchanted one) may discard, and if they do draws.
    // Scourge of Nel Toth: [needs:cost][needs:zone-cast] cast from the graveyard for {B}{B} and sacrificing two creatures.
    // Fumiko the Lowblood: [needs:count][needs:other] bushido X by attackers; opponents' creatures attack each combat if able.
    // Fleecemane Lion: [needs:counters][needs:other] fixed-N monstrosity and "as long as this is monstrous" statics.
    // Ghoulish Impetus: [needs:other] the Aura returns at the next end step and must be attached (owner's choice of what to enchant).
    // Odric, Lunarch Marshal: [needs:other] keyword sharing across creatures you control.
    // Suffer the Past: [needs:count] a target player plus exactly X target cards from their graveyard; drain per card exiled.
    // Thief of Sanity: [needs:zone-cast] look at three, exile one face down, the rest to the graveyard (LookExileOne puts them on the bottom).
    // Ominous Cemetery: [needs:other] the owner of target creature shuffles it into their library.
    // Blitzball Stadium: [needs:counters][needs:count] support X; draw per kind of counter.
    // Endless Detour: [needs:other] one target that is a spell, nonland permanent or graveyard card, put on top or bottom.
    // Ultimate Magic: Meteor: [needs:zone-cast][needs:choice] cast-from-exile rider picks an artifact or land for each opponent.
    // Interceptor, Shadow's Hound: [needs:zone-cast] graveyard trigger "whenever you attack with one or more legendary creatures" (only the Rats hook exists).
    // Reaper's Scythe: [needs:counters][needs:count] soul counters per player who lost life; job select.
    // Hildibrand Manderville // Gentleman's Rise: [needs:zone-cast] cast it from the graveyard as an Adventure until the end of your next turn.
    // Mindblade Render: [needs:keyword-trigger][needs:multiplayer] once per combat damage to opponents if a Warrior dealt any.
    // Leyline Tyrant: [needs:other] red mana kept between steps; pay any amount of {R} on death.
    // Zimone's Hypothesis: [needs:choice] put a counter on a creature (chosen on resolution); odd/even by power (ChosenParity is mana value).
    // Cobra Trap: [needs:cost][needs:branch] trap alternative cost (an opponent destroyed your noncreature permanent this turn).
    // Nezumi Graverobber // Nighteyes the Desecrator: [needs:other] flip cards.
    // Bathe in Light: [needs:other] radiance (each other creature that shares a colour) with protection from a chosen colour.
    // Razorjaw Oni: [needs:other] no static scope for every black creature (anyone's) can't block.
    // Guard Gomazoa: [needs:other] prevent all combat damage that would be dealt to this creature.
    // Leonin Bladetrap: [needs:other] damage to each attacking creature without flying (no attacking test in mass effects).
    // Spawning Grounds: [needs:token=5/5 green Beast creature token with trample] (the granted land ability is as Squirrel Nest's).
    // Wing Shards: [needs:choice] target player sacrifices an attacking creature of their choice.
    // Titania's Chosen: [needs:other] trigger on any player's green spell.
    for name in bolt_cards::scripts::W5_PA_SCRIPTED {
        supported(name);
    }
}
