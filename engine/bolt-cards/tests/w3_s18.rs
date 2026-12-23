//! Cards push 3, Standard lane S18. Scripts in src/scripts/w3_s18.rs. Helpers copied from tests/w2_l8.rs.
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

#[test]
fn every_lane_w3_s18_card_is_supported() {
    // Parked, one line per card:
    // Spider-Slayer, Hatred Honed: [needs:other][needs:token=1/1 colorless Robot artifact creature with flying, two tapped] trigger: this deals damage to a Spider (that creature is destroyed)
    // Pumpkin Bombardment: [needs:cost] additional cost: discard a card or pay {2}
    // Quantum Riddler: [needs:other] draw replacement: with one or fewer cards in hand, draw that many plus one
    // The Endstone: [needs:count] your life total becomes half your starting life total, rounded up
    // Pinnacle Starcage: [needs:other] exile all artifacts and creatures with mana value 2 or less until this leaves, then put those cards into graveyards (robot_2_2_artifact exists)
    // Zero Point Ballad: [needs:branch] destroy all creatures with toughness X or less; if X is 6 or more, return a creature card put into a graveyard this way
    // Weapons Manufacturing: [needs:token=colorless artifact named Munitions, "When this token leaves the battlefield, it deals 2 damage to any target."] the leaves trigger goes to the token's owner instead of its last controller (When::LeavesBattlefield)
    // Mutinous Massacre: [needs:branch] choose odd or even, destroy each creature with mana value of that quality, then gain control of all creatures until end of turn
    // Rayblade Trooper: [needs:token=1/1 white Human Soldier][needs:counters] trigger: a nontoken creature you control with a +1/+1 counter on it dies
    // Mouth of the Storm: [needs:multiplayer] creatures your opponents control get -3/-0 until your next turn (only one target creature can)
    // Blade of the Swarm: [needs:other] filter: target exiled card with warp
    // Broodguard Elite: [needs:counters] as this leaves the battlefield, put its counters (every kind) on a target creature
    // Larval Scoutlander: [needs:branch] you may sacrifice a land or Lander; if you do
    // Alpharael, Dreaming Acolyte: [needs:branch] discard two cards unless you discard an artifact card (only the creature-card version exists)
    // Dockworker Drone: [needs:counters] as this dies, put its counters (every kind) on a target creature
    // Selfcraft Mechan: [needs:branch] you may sacrifice an artifact; when you do
    // Embrace Oblivion: [needs:other] filter: target creature or Spacecraft
    // Temporal Intervention: [needs:cost] void: {2} less if a nonland permanent left the battlefield or a spell was warped this turn
    // Kefka, Court Mage // Kefka, Ruler of Ruin: [needs:count] draw a card for each card type among the cards discarded this way
    // Memories Returning: [needs:choice] you and a chosen opponent alternately take cards from your revealed top five
    // Ninja's Blades: [needs:count] the damaged player loses life equal to the discarded card's mana value, in the same granted ability
    // Triple Triad: [needs:zone-cast] each player exiles their top card; play yours and each one with lesser mana value free this turn
    // Summoner's Grimoire: [needs:branch] put a creature card from hand onto the battlefield, tapped and attacking if it's an enchantment card
    // Noctis, Prince of Lucis: [needs:zone-cast] artifact spells from your graveyard for 3 more life, entering with a finality counter
    // Clive's Hideaway: [needs:zone-cast] hideaway's free play if you control four or more legendary creatures
    // Sidequest: Catch a Fish // Cooking Campsite: [needs:branch] look at the top card, you may take an artifact or creature card; if you do, a Food and transform
    // The Final Days: [needs:token=2/2 black Horror, tapped][needs:branch] cast from a graveyard: X of them instead, X the creature cards in your graveyard
    // Tonberry: [needs:counters] enters tapped with a stun counter on it
    // Shantotto, Tactician Magician: [needs:count] this gets +X/+0, X the mana spent to cast that spell
    // Rook Turret: [needs:other] trigger: another artifact you control enters (the engine's trigger also counts the source entering)
    // Chocobo Kick: [needs:cost] kicker: return a land you control to its owner's hand; also damage equal to twice its power
    // The Speed Demon: [needs:keyword-trigger] speed (start your engines): draw X and lose X life, X your speed
    // Mimeoplasm, Revered One: [needs:copy] as it enters, exile up to X creature cards from your graveyard; later become a copy of one, except 0/0 with this ability
    // Guardian Sunmare: [needs:keyword-trigger] attacks while saddled
    // Boommobile: [needs:other] four mana of any one color, spent only to activate abilities
    // Kolodin, Triumph Caster: [needs:keyword-trigger] an entering Mount becomes saddled, an entering Vehicle becomes an artifact creature; also haste for Mounts and Vehicles
    // Nesting Bot: [needs:keyword-trigger] speed (start your engines, max speed)
    // Ancient Vendetta: [needs:choice] choose a card name, then exile up to four cards with it from target opponent's graveyard, hand and library
    // Momentum Breaker: [needs:keyword-trigger] speed (start your engines); also each opponent sacrifices a creature or Vehicle, or discards if they can't
    // Spire Mechcycle: [needs:other] this becomes an artifact creature with no end (crew's effect ends at end of turn)
    // Guidelight Pathmaker: [needs:branch] search for an artifact card: onto the battlefield if its mana value is 2 or less, otherwise to hand
    // Interface Ace: [needs:other] crews and saddles using its toughness; also untap it once each turn when tapped during your turn
    // Guidelight Matrix: [needs:other] a target Mount becomes saddled; a target Vehicle becomes an artifact creature until end of turn
    // Finale of Revelation: [needs:branch] shuffle your graveyard into your library before the draw only if X is 10 or more (draw X, untap up to five lands, no maximum hand size and the exile all exist)
    // Ovika, Enigma Goliath: [needs:token=1/1 red Phyrexian Goblin][needs:count] X tokens with haste until end of turn, X that spell's mana value; also ward with both mana and life
    // Knight of Grace: [needs:other][needs:count] hexproof from black; also +1/+0 as long as any player controls a black permanent
    // Deathmark: [needs:other] filter: target green or white creature
    // Sorcerous Spyglass: [needs:choice] look at an opponent's hand, then choose any card name; nonmana abilities of that name can't be activated
    // Diamond Mare: [needs:other] trigger: you cast a spell of the chosen color
    for name in bolt_cards::scripts::W3_S18_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

/// Declines optional targets and questions.
fn none(g: &Game) -> Action {
    let l = g.legal_actions();
    for a in [Action::No, Action::PassPriority] {
        if l.contains(&a) {
            return a;
        }
    }
    panic!("nothing to decline: {l:?}")
}

fn crew_with(g: &mut Game, vehicle: ObjId, ability: usize, c: ObjId) {
    act(g, Action::ActivateWith(vehicle, ability, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert!(g.types_of(vehicle).creature && g.types_of(vehicle).artifact);
}

fn station_with(g: &mut Game, craft: ObjId, c: ObjId, n: i32) {
    act(g, Action::ActivateWith(craft, 0, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(craft).kind_counters, n);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

#[test]
fn spdr_puts_a_counter_and_draws_for_modified_creatures_at_four_seats() {
    let mut g = multi(4);
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let s = hand(&mut g, 0, "SP//dr, Piloted by Peni");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        assert!(object_targets(g).contains(&theirs), "any creature");
        Action::Target(Target::Object(a))
    });
    assert_eq!(counters(&g, a), 1);
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack(&mut g, &[(a, 2), (b, 2)], first);
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0] + 1, n[1], n[2], n[3]], "only the modified one");
}

#[test]
fn starling_gives_another_creature_of_yours_flying() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Starling, Aerial Ally");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&b) && !o.contains(&theirs) && !o.contains(&s));
        Action::Target(Target::Object(b))
    });
    assert!(g.keywords(b).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::FLYING), "until end of turn");
}

#[test]
fn oscorp_research_team_draws_two() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oscorp Research Team");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn scorpions_sting_shrinks() {
    let mut g = game2();
    let (b, big) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Aggressive Mammoth"),
    );
    let c = hand(&mut g, 0, "Scorpion's Sting");
    cast_with(&mut g, c, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Scorpion's Sting");
    cast_with(&mut g, c, pick(t(big)));
    assert_eq!(pt(&g, big), (5, 5));
}

#[test]
fn romantic_rendezvous_discards_then_draws_two() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Romantic Rendezvous");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert_eq!(hand_len(g, 0), n - 1, "the discard comes first");
        Action::Discard(b)
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn kravens_cats_pump_once_a_turn() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kraven's Cats");
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!(pt(&g, k), (4, 4));
    assert!(!can(&g, Action::Activate(k, 0)));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, k), (2, 2));
    assert!(can(&g, Action::Activate(k, 0)));
}

#[test]
fn spider_bot_may_put_a_basic_on_top() {
    for yes in [true, false] {
        let mut g = game2();
        let forest = top(&mut g, 0, "Forest");
        top(&mut g, 0, "Grizzly Bears");
        let s = hand(&mut g, 0, "Spider-Bot");
        act(&mut g, Action::Cast(s));
        run(&mut g, |g: &Game| {
            if !yes {
                no_or_first(g)
            } else if can(g, Action::Pick(forest)) {
                Action::Pick(forest)
            } else {
                yes_or_first(g)
            }
        });
        let on_top = *g.players[0].library.last().unwrap();
        assert_eq!(on_top == forest, yes);
    }
}

#[test]
fn starwinder_may_draw_the_damage_at_four_seats_and_warps() {
    for yes in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Starwinder");
        let b = put(&mut g, 0, "Grizzly Bears");
        let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        attack(&mut g, &[(b, 2)], if yes { yes_or_first } else { no_or_first });
        assert_eq!(life(&g), vec![40, 40, 38, 40]);
        let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        assert_eq!(after, vec![n[0] + if yes { 2 } else { 0 }, n[1], n[2], n[3]]);
    }
    let mut g = game2();
    let s = hand(&mut g, 0, "Starwinder");
    act(&mut g, Action::CastAlternative(s));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    end_step(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(s)), "castable from exile on a later turn");
}

#[test]
fn all_fates_stalker_exiles_a_non_assassin_until_it_leaves() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let assassin = put(&mut g, 1, "All-Fates Stalker");
    let s = hand(&mut g, 0, "All-Fates Stalker");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(o.contains(&b) && !o.contains(&assassin) && !o.contains(&s));
        Action::Target(Target::Object(b))
    });
    assert_eq!(g.obj(b).zone, Zone::Exile);
    murder(&mut g, s);
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(b).controller, 1);
    // "Up to one": no target at all. Then the warped Stalker leaves at the end step.
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "All-Fates Stalker");
    cast_with(&mut g, s, none);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    let s = hand(&mut g, 0, "All-Fates Stalker");
    act(&mut g, Action::CastAlternative(s));
    run(&mut g, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    end_step(&mut g);
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn atomic_microsizer_shrinks_an_unblockable_target() {
    let mut g = game2();
    let m = put(&mut g, 0, "Atomic Microsizer");
    let (b, big) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Aggressive Mammoth"),
    );
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(pt(&g, b), (3, 2));
    declare(&mut g, &[(b, 1)]);
    run(&mut g, pick(t(big)));
    assert_eq!(pt(&g, big), (1, 1));
    assert!(g.keywords(big).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(b).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, big), (8, 8));
    assert!(!g.keywords(big).has(Keywords::UNBLOCKABLE));
    declare(&mut g, &[(b, 1)]);
    run(&mut g, none);
    assert_eq!(pt(&g, big), (8, 8), "up to one target");
}

#[test]
fn monoist_sentry_is_a_four_one_defender() {
    let mut g = game2();
    let m = put(&mut g, 0, "Monoist Sentry");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, m), (4, 1));
    advance_to_attacks(&mut g);
    assert!(can(&g, Action::Attack(b)) && !can(&g, Action::Attack(m)));
}

#[test]
fn debris_field_crusher_pings_stations_and_pumps_at_eight() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Debris Field Crusher");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    let (b, big) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Aggressive Mammoth"),
    );
    station_with(&mut g, c, b, 2);
    assert!(!g.types_of(c).creature && !can(&g, Action::Activate(c, 1)));
    station_with(&mut g, c, big, 10);
    assert!(g.types_of(c).creature && g.keywords(c).has(Keywords::FLYING));
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert_eq!(pt(&g, c), (3, 5));
}

#[test]
fn remnant_elemental_grows_on_your_landfall() {
    let mut g = game2();
    let r = put(&mut g, 0, "Remnant Elemental");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(pt(&g, r), (2, 4));
    turn_of(&mut g, 4, 1);
    let l = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(pt(&g, r), (0, 4), "not an opponent's land");
}

#[test]
fn syr_vondam_pumps_others_on_entering_and_attacking() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let v = hand(&mut g, 0, "Syr Vondam, the Lucent");
    cast_with(&mut g, v, first);
    assert_eq!((pt(&g, b), pt(&g, v), pt(&g, theirs)), ((3, 2), (4, 4), (2, 2)));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, b), (2, 2));
    declare(&mut g, &[(v, 1)]);
    settle(&mut g);
    assert_eq!((pt(&g, b), pt(&g, v)), ((3, 2), (4, 4)));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn starfighter_pilot_surveils_when_tapped() {
    let mut binned = 0;
    for answer in [0, 1] {
        let mut g = game2();
        let p = put(&mut g, 0, "Starfighter Pilot");
        let b = top(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[(p, 1)]);
        let mut asked = 0;
        run(&mut g, |g: &Game| {
            asked += 1;
            let l = g.legal_actions();
            assert_eq!(l.len(), 2, "{l:?}");
            l[answer]
        });
        assert_eq!(asked, 1);
        if g.obj(b).zone == Zone::Graveyard {
            binned += 1;
        } else {
            assert_eq!(g.players[0].library.last(), Some(&b));
        }
    }
    assert_eq!(binned, 1, "one answer bins it, the other keeps it");
}

#[test]
fn illvoi_galeblade_cashes_in() {
    let mut g = game2();
    let i = put(&mut g, 0, "Illvoi Galeblade");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    assert_eq!((g.obj(i).zone, hand_len(&g, 0)), (Zone::Graveyard, n + 1));
}

#[test]
fn biosynthic_burst_grows_grants_and_untaps() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Biosynthic Burst");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(t(b)));
    assert_eq!((counters(&g, b), g.obj(b).tapped), (1, false));
    let k = Keywords::REACH
        .with(Keywords::TRAMPLE)
        .with(Keywords::INDESTRUCTIBLE);
    assert!(g.keywords(b).has(k));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::REACH));
    assert_eq!(pt(&g, b), (3, 3));
}

#[test]
fn intrepid_tenderfoot_grows_at_sorcery_speed() {
    let mut g = game2();
    let i = put(&mut g, 0, "Intrepid Tenderfoot");
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    assert_eq!(counters(&g, i), 1);
    declare(&mut g, &[(i, 1)]);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!can(&g, Action::Activate(i, 0)));
}

#[test]
fn pinnacle_kill_ship_kills_up_to_one_and_stations() {
    let mut g = game2();
    let big = put(&mut g, 1, "Aggressive Mammoth");
    let k = hand(&mut g, 0, "Pinnacle Kill-Ship");
    cast_with(&mut g, k, pick(t(big)));
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    let m = put(&mut g, 0, "Aggressive Mammoth");
    assert!(!g.types_of(k).creature);
    station_with(&mut g, k, m, 8);
    assert!(g.types_of(k).creature && g.keywords(k).has(Keywords::FLYING));
    assert_eq!(pt(&g, k), (7, 7));
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Pinnacle Kill-Ship");
    cast_with(&mut g, k, none);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn minwu_grows_your_clerics_on_lifegain() {
    let mut g = game2();
    let m = put(&mut g, 0, "Minwu, White Mage");
    let (b, theirs) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Minwu, White Mage"),
    );
    let inn = hand(&mut g, 0, "Adventurer's Inn");
    act(&mut g, Action::PlayLand(inn));
    settle(&mut g);
    assert_eq!(
        (counters(&g, m), counters(&g, b), counters(&g, theirs)),
        (1, 0, 0)
    );
}

#[test]
fn seymour_flux_may_pay_a_life_for_a_card_and_a_counter() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Seymour Flux");
        g.start_turn(5, 0);
        advance(&mut g, |g| {
            g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_))
        });
        let n = hand_len(&g, 0);
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        let k = usize::from(yes);
        assert_eq!(hand_len(&g, 0), n + k);
        assert_eq!((life(&g)[0], counters(&g, s)), (40 - k as i32, k as i32));
    }
}

#[test]
fn aurons_inspiration_pumps_attackers_and_flashes_back() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Auron's Inspiration");
    declare(&mut g, &[(a, 1)]);
    cast_with(&mut g, c, first);
    assert_eq!((pt(&g, a), pt(&g, b)), ((4, 2), (2, 2)));
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!((pt(&g, a), g.obj(c).zone), ((6, 2), Zone::Exile));
}

#[test]
fn the_prima_vista_animates_for_four_mana_spells_and_crews() {
    let mut g = game2();
    let v = put(&mut g, 0, "The Prima Vista");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Divination"); // three mana
    cast_with(&mut g, c, first);
    assert!(!g.types_of(v).creature);
    let c = hand(&mut g, 0, "Aggressive Mammoth"); // six, but a creature spell
    cast_with(&mut g, c, first);
    assert!(!g.types_of(v).creature);
    let c = hand(&mut g, 0, "Concentrate"); // four
    cast_with(&mut g, c, first);
    assert!(g.types_of(v).creature && g.types_of(v).artifact);
    assert_eq!(pt(&g, v), (5, 3));
    turn_of(&mut g, 5, 0);
    assert!(!g.types_of(v).creature, "until end of turn");
    crew_with(&mut g, v, 0, b);
}

#[test]
fn thiefs_knife_makes_a_hero_and_draws_on_hits_at_four_seats() {
    let mut g = multi(4);
    let k = hand(&mut g, 0, "Thief's Knife");
    cast_with(&mut g, k, first);
    let hero = tokens(&g, 0, "Hero")[0];
    assert_eq!(pt(&g, hero), (2, 2));
    assert!(g.has_subtype(hero, "Rogue") && g.has_subtype(hero, "Hero"));
    turn_of(&mut g, 7, 0);
    let b = put(&mut g, 0, "Grizzly Bears");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack(&mut g, &[(hero, 2), (b, 2)], first);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        after,
        vec![n[0] + 1, n[1], n[2], n[3]],
        "only the equipped creature"
    );
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(t(b)));
    assert_eq!((pt(&g, b), pt(&g, hero)), ((3, 3), (1, 1)));
}

#[test]
fn samurais_katana_arms_a_hero() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Samurai's Katana");
    cast_with(&mut g, k, first);
    let hero = tokens(&g, 0, "Hero")[0];
    assert_eq!(pt(&g, hero), (3, 3));
    assert!(g.has_subtype(hero, "Samurai"));
    assert!(g.keywords(hero).has(Keywords::TRAMPLE.with(Keywords::HASTE)));
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(t(b)));
    assert_eq!((pt(&g, b), pt(&g, hero)), ((4, 4), (1, 1)));
    assert!(!g.has_subtype(hero, "Samurai"));
}

#[test]
fn coliseum_behemoth_destroys_or_draws() {
    let mut g = game2();
    let (ring, b) = (put(&mut g, 1, "Sol Ring"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Coliseum Behemoth");
    act(&mut g, Action::Cast(c));
    let mut answer = mode_then(0, t(ring));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&b));
        answer(g)
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Coliseum Behemoth");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, mode_then(1, vec![]));
    assert_eq!((hand_len(&g, 0), g.obj(ring).zone), (n, Zone::Battlefield));
}

#[test]
fn black_waltz_burns_each_opponent_for_noncreature_spells() {
    let mut g = game_n(4);
    put(&mut g, 0, "Black Waltz No. 3");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![40; 4]);
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn gladiolus_fetches_a_land_and_pumps_another_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let c = hand(&mut g, 0, "Gladiolus Amicitia");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        assert!(!o.contains(&c) && !o.contains(&theirs));
        if o.contains(&b) {
            Action::Target(Target::Object(b))
        } else {
            first(g)
        }
    });
    let now: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    assert_eq!(now.len(), lands + 1);
    assert_eq!(pt(&g, b), (4, 4));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(g.obj(*now.last().unwrap()).tapped, "the fetched land");
}

#[test]
fn ring_of_the_lucii_makes_two_and_taps_a_nonland() {
    let mut g = game_with(2, 0);
    let r = put(&mut g, 0, "Ring of the Lucii");
    let ring = hand(&mut g, 0, "Thought Vessel");
    assert!(can(&g, Action::Cast(ring)), "{{C}}{{C}}");
    let mut g2 = game2();
    let r2 = put(&mut g2, 0, "Ring of the Lucii");
    let b = put(&mut g2, 1, "Grizzly Bears");
    let land = named(&g2, 1, "Plains")[0];
    act(&mut g2, Action::Activate(r2, 0));
    let o = object_targets(&g2);
    assert!(o.contains(&b) && !o.contains(&land));
    run(&mut g2, pick(t(b)));
    assert!(g2.obj(b).tapped && g2.obj(r2).tapped);
    assert_eq!(life(&g2), vec![39, 40]);
    assert!(!can(&g, Action::Activate(r, 0)), "it can't pay for itself");
}

#[test]
fn fate_of_the_sun_cryst_is_cheaper_on_a_tapped_creature() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Fate of the Sun-Cryst");
    act(&mut g, Action::Cast(c));
    let land = named(&g, 1, "Plains")[0];
    assert!(!object_targets(&g).contains(&land));
    run(&mut g, pick(t(ring)));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    // Three lands: only the tapped creature is affordable, not a tapped artifact.
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let (b, up, ring) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Sol Ring"),
    );
    let c = hand(&mut g, 0, "Fate of the Sun-Cryst");
    assert!(!can(&g, Action::Cast(c)));
    g.objects[ring.0 as usize].tapped = true;
    assert!(!can(&g, Action::Cast(c)));
    g.objects[b.0 as usize].tapped = true;
    act(&mut g, Action::Cast(c));
    let o = object_targets(&g);
    assert!(!o.contains(&up) && !o.contains(&ring));
    run(&mut g, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn youre_not_alone_doubles_with_three_creatures() {
    for n in [2, 3] {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        for _ in 1..n {
            put(&mut g, 0, "Grizzly Bears");
        }
        for _ in 0..3 {
            put(&mut g, 1, "Grizzly Bears");
        }
        let c = hand(&mut g, 0, "You're Not Alone");
        cast_with(&mut g, c, pick(t(b)));
        let want = if n == 3 { 6 } else { 4 };
        assert_eq!(pt(&g, b), (want, want));
    }
}

#[test]
fn malboro_breathes_on_each_opponent_at_four_seats() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Malboro");
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert_ne!(g.pending, Pending::Decide(0), "each opponent chooses their own");
        first(g)
    });
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert_eq!(hand_len(&g, 0), hands[0] - 1, "just the Malboro");
    assert_eq!(g.players[0].library.len(), libs[0]);
    for p in 1..4 {
        assert_eq!(hand_len(&g, p), hands[p] - 1);
        assert_eq!(g.players[p].library.len(), libs[p] - 3);
        assert_eq!(g.players[p].graveyard.len(), 1);
    }
}

#[test]
fn malboro_swampcycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Malboro");
    let (swamp, plains) = (top(&mut g, 0, "Swamp"), *g.players[0].library.first().unwrap());
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        assert!(!can(g, Action::Pick(plains)));
        if can(g, Action::Pick(swamp)) {
            Action::Pick(swamp)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!((g.obj(c).zone, g.obj(swamp).zone), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn blazing_bomb_grows_on_big_spells_and_blows_up() {
    let mut g = game2();
    let b = put(&mut g, 0, "Blazing Bomb");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(counters(&g, b), 0, "three mana");
    let c = hand(&mut g, 0, "Aggressive Mammoth");
    cast_with(&mut g, c, first);
    assert_eq!(counters(&g, b), 0, "a creature spell");
    let c = hand(&mut g, 0, "Concentrate");
    cast_with(&mut g, c, first);
    assert_eq!(counters(&g, b), 1);
    let (bears, big) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Aggressive Mammoth"),
    );
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(t(bears)));
    assert_eq!(
        (g.obj(b).zone, g.obj(bears).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.obj(big).damage, 0);
    let b = put(&mut g, 0, "Blazing Bomb");
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Activate(b, 0)), "only as a sorcery");
}

#[test]
fn ifrit_rummages_then_makes_red() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Summon: G.F. Ifrit");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick_discard(b));
    assert_eq!((g.obj(b).zone, hand_len(&g, 0)), (Zone::Graveyard, n - 1));
    assert!(g.types_of(c).creature);
    assert_eq!(pt(&g, c), (3, 2));
    // Chapter II, declined.
    g.start_turn(5, 0);
    let mut declined = false;
    while g.step != Step::Main1 || !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        let a = match g.pending {
            Pending::Decide(_) => {
                declined = true;
                none(&g)
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(declined);
    assert_eq!(g.players[0].graveyard.len(), 1);
    for turn in [7, 9] {
        turn_of(&mut g, turn, 0);
        let reds = g.players[0].pool.iter().filter(|m| m.colors[3]).count();
        assert_eq!(reds, 1, "chapter III / IV: {{R}}");
        assert_eq!(g.players[0].pool.len(), 1);
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after IV");
}

/// Discards `c` when asked, else the first action.
fn pick_discard(c: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if can(g, Action::Discard(c)) {
            Action::Discard(c)
        } else {
            first(g)
        }
    }
}

#[test]
fn adventurers_airship_crews_and_loots() {
    let mut g = game2();
    let v = put(&mut g, 0, "Adventurer's Airship");
    let small = put(&mut g, 0, "Illvoi Galeblade");
    assert!(
        !can(&g, Action::ActivateWith(v, 0, small)),
        "power 1 can't crew 2"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    crew_with(&mut g, v, 0, b);
    let n = hand_len(&g, 0);
    declare(&mut g, &[(v, 1)]);
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n, 1));
}

#[test]
fn adventurers_inn_gains_two_and_taps() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Adventurer's Inn");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
    let (ring, vessel) = (hand(&mut g, 0, "Sol Ring"), hand(&mut g, 0, "Thought Vessel"));
    assert!(can(&g, Action::Cast(ring)) && !can(&g, Action::Cast(vessel)));
}

#[test]
fn sharlayan_enters_tapped_and_makes_white_or_blue() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Sharlayan, Nation of Scholars");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    turn_of(&mut g, 5, 0);
    g.manual_mana[0] = true;
    assert!(can(&g, Action::TapForMana(l, 0)) && can(&g, Action::TapForMana(l, 1)));
    assert!((2..5).all(|c| !can(&g, Action::TapForMana(l, c))));
}

#[test]
fn unstoppable_plan_untaps_nonlands() {
    let mut g = game2();
    put(&mut g, 0, "Unstoppable Plan");
    let (b, ring) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Sol Ring"));
    let (land, theirs) = (named(&g, 0, "Plains")[0], put(&mut g, 1, "Grizzly Bears"));
    for x in [b, ring, land, theirs] {
        g.objects[x.0 as usize].tapped = true;
    }
    end_step(&mut g);
    assert!(!g.obj(b).tapped && !g.obj(ring).tapped);
    assert!(g.obj(land).tapped && g.obj(theirs).tapped);
}

#[test]
fn lumbering_worldwagon_counts_lands_and_fetches() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Lumbering Worldwagon");
    cast_with(&mut g, w, no_or_first);
    assert_eq!(pt(&g, w), (25, 4), "declined");
    let small = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !can(&g, Action::ActivateWith(w, 0, small)),
        "power 2 can't crew 4"
    );
    let m = put(&mut g, 0, "Aggressive Mammoth");
    crew_with(&mut g, w, 0, m);
    g.objects[w.0 as usize].since_turn = 0;
    declare(&mut g, &[(w, 1)]);
    run(&mut g, yes_or_first);
    assert_eq!(pt(&g, w), (26, 4));
    let land = g.permanents(0).filter(|&x| g.types_of(x).land).last().unwrap();
    assert!(g.types_of(land).basic && g.obj(land).tapped);
}

#[test]
fn air_response_unit_crews_one() {
    let mut g = game2();
    let v = put(&mut g, 0, "Air Response Unit");
    let c = put(&mut g, 0, "Illvoi Galeblade");
    assert!(!g.types_of(v).creature);
    crew_with(&mut g, v, 0, c);
    declare(&mut g, &[(v, 1)]);
    assert!(!g.obj(v).tapped, "vigilance");
    assert_eq!(pt(&g, v), (3, 3));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(v).creature);
}

#[test]
fn diversion_unit_taxes_an_instant_or_sorcery_at_four_seats() {
    for pays in [true, false] {
        let mut g = game_n(4);
        let d = put(&mut g, 0, "Diversion Unit");
        turn_of(&mut g, 5, 2);
        let bears = hand(&mut g, 2, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        assert!(!can(&g, Action::Activate(d, 0)), "not a creature spell");
        settle(&mut g);
        let c = hand(&mut g, 2, "Divination");
        let n = hand_len(&g, 2);
        act(&mut g, Action::Cast(c));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(d, 0));
        run(&mut g, |g: &Game| {
            if let Pending::Decide(p) = g.pending {
                assert_eq!(p, 2, "the spell's controller decides");
            }
            if pays {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(d).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 2), n - 1 + if pays { 2 } else { 0 });
    }
}

#[test]
fn fuel_the_flames_sweeps_or_cycles() {
    let mut g = game2();
    let (a, b, big) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Aggressive Mammoth"),
    );
    let c = hand(&mut g, 0, "Fuel the Flames");
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!((g.obj(big).damage, life(&g)), (2, vec![40, 40]));
    let c = hand(&mut g, 0, "Fuel the Flames");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn greenbelt_guardian_tramples_and_exhausts_once() {
    let mut g = game2();
    let w = put(&mut g, 0, "Greenbelt Guardian");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(t(b)));
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && !g.keywords(w).has(Keywords::TRAMPLE));
    act(&mut g, Action::Activate(w, 1));
    settle(&mut g);
    assert_eq!(counters(&g, w), 3);
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Activate(w, 0)) && !can(&g, Action::Activate(w, 1)));
}

#[test]
fn boosted_sloop_loots_once_per_attack_at_four_seats() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Boosted Sloop");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let c = put(&mut g, 0, "Illvoi Galeblade");
    let n = hand_len(&g, 0);
    crew_with(&mut g, v, 0, c);
    declare(&mut g, &[(a, 2), (b, 3)]);
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n, 1), "once");
    turn_of(&mut g, 4, 1);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let before = (g.players[0].library.len(), g.players[0].graveyard.len());
    declare(&mut g, &[(theirs, 0)]);
    settle(&mut g);
    let after = (g.players[0].library.len(), g.players[0].graveyard.len());
    assert_eq!(after, before, "only your attacks");
}

#[test]
fn veteran_beastrider_untaps_and_pumps() {
    let mut g = game2();
    let v = put(&mut g, 0, "Veteran Beastrider");
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!((pt(&g, v), pt(&g, b), pt(&g, theirs)), ((4, 5), (3, 3), (2, 2)));
    for x in [v, b, theirs, ring] {
        g.objects[x.0 as usize].tapped = true;
    }
    end_step(&mut g);
    assert!(!g.obj(v).tapped && !g.obj(b).tapped);
    assert!(g.obj(theirs).tapped && g.obj(ring).tapped);
}

#[test]
fn reef_roads_wants_a_vehicle_and_makes_a_pilot() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Reef Roads");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let mut g = game2();
    let v = put(&mut g, 0, "Boosted Sloop");
    let l = hand(&mut g, 0, "Reef Roads");
    act(&mut g, Action::PlayLand(l));
    assert!(!g.obj(l).tapped);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let p = tokens(&g, 0, "Pilot")[0];
    assert_eq!(pt(&g, p), (1, 1));
    crew_with(&mut g, v, 0, p);
    let l = put(&mut g, 0, "Reef Roads");
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Activate(l, 0)));
}

#[test]
fn voyager_quickwelder_discounts_your_artifacts() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Thought Vessel");
    let b = hand(&mut g, 0, "Savannah Lions");
    assert!(!can(&g, Action::Cast(c)) && can(&g, Action::Cast(b)));
    put(&mut g, 0, "Voyager Quickwelder");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    put(&mut g, 1, "Voyager Quickwelder");
    let c = hand(&mut g, 0, "Thought Vessel");
    assert!(!can(&g, Action::Cast(c)), "an opponent's doesn't help");
}

#[test]
fn keen_buccaneer_exhausts_to_loot_and_grow() {
    let mut g = game2();
    let k = put(&mut g, 0, "Keen Buccaneer");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!(
        (hand_len(&g, 0), g.players[0].graveyard.len(), counters(&g, k)),
        (n, 1, 1)
    );
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Activate(k, 0)));
}

#[test]
fn deathless_pilot_crews_above_its_power_and_returns() {
    let mut g = game2();
    let p = put(&mut g, 0, "Deathless Pilot");
    let v = put(&mut g, 0, "Lumbering Worldwagon"); // crew 4
    crew_with(&mut g, v, 0, p);
    assert!(!can(&g, Action::Activate(p, 0)), "only from the graveyard");
    let p = graveyard(&mut g, 0, "Deathless Pilot");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Hand);
}

#[test]
fn risky_shortcut_draws_two_and_costs_everyone_two() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Risky Shortcut");
    let n: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![38; 4]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![n[0] + 1, n[1], n[2], n[3]]);
}

#[test]
fn dynamite_diver_crews_as_three_and_pings_on_death() {
    let mut g = game_n(4);
    let d = put(&mut g, 0, "Dynamite Diver");
    let v = put(&mut g, 0, "Adventurer's Airship"); // crew 2
    crew_with(&mut g, v, 0, d);
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    let mut want = vec![Target::Object(d)];
    run(&mut g, |g: &Game| {
        let a = pick(want.clone())(g);
        want = vec![Target::Player(2)];
        a
    });
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn thunderhead_gunner_rummages_once_a_turn() {
    let mut g = game2();
    let gunner = put(&mut g, 0, "Thunderhead Gunner");
    let (a, b) = (hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Forest"));
    let n = hand_len(&g, 0);
    assert!(can(&g, Action::ActivateWith(gunner, 0, b)), "any card");
    act(&mut g, Action::ActivateWith(gunner, 0, a));
    settle(&mut g);
    assert_eq!((g.obj(a).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
    assert!(!can(&g, Action::ActivateWith(gunner, 0, b)));
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::ActivateWith(gunner, 0, b)));
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::ActivateWith(gunner, 0, b)), "only as a sorcery");
}

#[test]
fn pothole_mole_mills_and_may_return_a_land() {
    for yes in [true, false] {
        let mut g = game2();
        let forest = top(&mut g, 0, "Forest");
        top(&mut g, 0, "Grizzly Bears");
        let bears = top(&mut g, 0, "Grizzly Bears");
        let old = graveyard(&mut g, 0, "Island");
        let m = hand(&mut g, 0, "Pothole Mole");
        act(&mut g, Action::Cast(m));
        run(&mut g, |g: &Game| {
            assert_eq!(g.players[0].graveyard.len(), 4);
            assert!(can(g, Action::Pick(old)) && !can(g, Action::Pick(bears)));
            if yes {
                Action::Pick(forest)
            } else {
                Action::No
            }
        });
        let want = if yes { Zone::Hand } else { Zone::Graveyard };
        assert_eq!((g.obj(forest).zone, g.obj(old).zone), (want, Zone::Graveyard));
    }
}

#[test]
fn aggressive_mammoth_gives_others_trample() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    assert!(!g.keywords(b).has(Keywords::TRAMPLE));
    let m = put(&mut g, 0, "Aggressive Mammoth");
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && g.keywords(m).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
}

#[test]
fn elspeths_smite_exiles_what_it_kills_in_combat() {
    let mut g = game2();
    let (a, home) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Elspeth's Smite");
    assert!(!can(&g, Action::Cast(c)), "nobody attacks");
    declare(&mut g, &[(a, 1)]);
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&home), "not one that stayed home");
    run(&mut g, pick(t(a)));
    assert_eq!(
        (g.obj(a).zone, g.obj(home).zone),
        (Zone::Exile, Zone::Battlefield)
    );
    // A survivor that dies later this turn is exiled too.
    let mut g = game2();
    let m = put(&mut g, 0, "Aggressive Mammoth");
    let c = hand(&mut g, 0, "Elspeth's Smite");
    declare(&mut g, &[(m, 1)]);
    cast_with(&mut g, c, pick(t(m)));
    assert_eq!((g.obj(m).zone, g.obj(m).damage), (Zone::Battlefield, 3));
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(t(m)));
    assert_eq!(g.obj(m).zone, Zone::Exile);
}

#[test]
fn deadly_plot_kills_or_raises_a_zombie() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Deadly Plot");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let z = graveyard(&mut g, 0, "Deathless Pilot");
    let not = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Deathless Pilot");
    let c = hand(&mut g, 0, "Deadly Plot");
    act(&mut g, Action::CastModal(c, 1));
    let o = object_targets(&g);
    assert!(!o.contains(&not) && !o.contains(&theirs));
    run(&mut g, pick(t(z)));
    assert_eq!((g.obj(z).zone, g.obj(z).tapped), (Zone::Battlefield, true));
}

#[test]
fn gnarlback_rhino_draws_when_you_target_it() {
    let mut g = game2();
    let r = put(&mut g, 0, "Gnarlback Rhino");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giant Growth");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(t(b)));
    assert_eq!(hand_len(&g, 0), n - 1);
    let c = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, c, pick(t(r)));
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 drawn");
    let c = hand(&mut g, 1, "Giant Growth");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, c, pick(t(r)));
    assert_eq!(hand_len(&g, 0), n, "an opponent's spell");
}

#[test]
fn starlight_snare_taps_and_holds() {
    let mut g = game2();
    let (b, free) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Starlight Snare");
    cast_with(&mut g, c, pick(t(b)));
    assert!(g.obj(b).tapped && !g.obj(free).tapped);
    g.objects[free.0 as usize].tapped = true;
    turn_of(&mut g, 4, 1);
    assert!(g.obj(b).tapped && !g.obj(free).tapped);
}

#[test]
fn vampire_neonate_drains_each_opponent() {
    let mut g = game_n(4);
    let v = put(&mut g, 0, "Vampire Neonate");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    assert!(g.obj(v).tapped);
}

#[test]
fn swab_goblin_is_a_vanilla_two_two() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Swab Goblin");
    cast_with(&mut g, s, first);
    assert_eq!((g.obj(s).zone, pt(&g, s)), (Zone::Battlefield, (2, 2)));
}

#[test]
fn uncharted_haven_makes_the_chosen_color() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Uncharted Haven");
    act(&mut g, Action::PlayLand(l));
    assert!(matches!(g.pending, Pending::Decide(0)), "you choose the color");
    assert_eq!(g.legal_actions().len(), 5);
    let blue = g.legal_actions()[1];
    act(&mut g, blue);
    settle(&mut g);
    assert!(g.obj(l).tapped);
    turn_of(&mut g, 5, 0);
    g.manual_mana[0] = true;
    let made: Vec<u8> = (0..5).filter(|&c| can(&g, Action::TapForMana(l, c))).collect();
    assert_eq!(made, vec![1]);
}

#[test]
fn viashino_pyromancer_burns_a_player_or_planeswalker_at_four_seats() {
    let mut g = game_n(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let v = hand(&mut g, 0, "Viashino Pyromancer");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&b));
        assert!((0..4).all(|p| can(g, Action::Target(Target::Player(p)))));
        Action::Target(Target::Player(2))
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let jace = put(&mut g, 2, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    let v = hand(&mut g, 0, "Viashino Pyromancer");
    cast_with(&mut g, v, pick(t(jace)));
    assert_eq!(g.obj(jace).loyalty, 1);
}

#[test]
fn melded_moxite_may_rummage_then_becomes_a_tapped_robot() {
    for discards in [true, false] {
        let mut g = game2();
        let x = hand(&mut g, 0, "Island");
        let m = hand(&mut g, 0, "Melded Moxite");
        let before = hand_len(&g, 0);
        cast_with(&mut g, m, |g| {
            assert!(can(g, Action::Discard(x)) && can(g, Action::No), "may");
            if discards {
                Action::Discard(x)
            } else {
                Action::No
            }
        });
        // The Moxite left; then discard one and draw two, or nothing.
        let after = before - 1 + usize::from(discards);
        assert_eq!(hand_len(&g, 0), after);
        assert_eq!(g.obj(x).zone == Zone::Graveyard, discards);
        act(&mut g, Action::Activate(m, 0));
        assert_eq!(g.obj(m).zone, Zone::Graveyard, "a cost");
        settle(&mut g);
        let r = tokens(&g, 0, "Robot");
        assert_eq!(r.len(), 1);
        assert!(g.obj(r[0]).tapped && g.types_of(r[0]).artifact);
        assert_eq!(pt(&g, r[0]), (2, 2));
    }
}
