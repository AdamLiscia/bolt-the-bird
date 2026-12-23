//! Push 4, core lane casting. Scripts in src/scripts/w4_c_casting.rs; the engine pieces in
//! bolt-core's game/w4c_casting.rs. Helpers copied from tests/w3_d15.rs and tests/w3_s18.rs.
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
fn every_lane_w4_casting_card_is_supported() {
    // Parked:
    // Kaito, Dancing Shadow: [needs:token=2/2 colorless Drone artifact creature with deathtouch and "When this token leaves the battlefield, each opponent loses 2 life and you gain 2 life."][needs:choice] and picking one of the creatures that dealt the damage
    for name in bolt_cards::scripts::W4_C_CASTING_SCRIPTED {
        supported(name);
    }
}

/// Passes until seat `p` has priority in `active`'s `step`, with the stack empty.
fn priority_at(g: &mut Game, active: usize, step: Step, p: usize) {
    advance(g, |g| {
        g.active == active && g.step == step && g.items.is_empty() && g.pending == Pending::Priority(p)
    });
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn can_cast(g: &Game, c: ObjId) -> bool {
    can(g, Action::Cast(c))
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Attacks with `attackers` (each at its seat) and stops with the attack declared.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    let me = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(me));
    for &(a, q) in attackers {
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
}

// ---- flash ----

#[test]
fn raff_lets_only_you_cast_only_historic_spells_at_instant_speed() {
    let mut g = multi(4);
    let relic = hand(&mut g, 0, "Bonesplitter");
    let legend = hand(&mut g, 0, "Bello, Bard of the Brambles");
    let saga = hand(&mut g, 0, "The Naked Time");
    let morph = hand(&mut g, 0, "Akroma, Angel of Fury");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let sorcery = hand(&mut g, 0, "Divination");
    let theirs = hand(&mut g, 1, "Bonesplitter");
    assert!(
        can(&g, Action::CastAlternative(morph)),
        "your main phase, as before"
    );
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can_cast(&g, relic), "no Raff yet");
    let raff = put(&mut g, 0, "Raff Capashen, Ship's Mage");
    priority_at(&mut g, 2, Step::Main1, 0);
    for c in [relic, legend, saga, morph] {
        assert!(can_cast(&g, c), "{}", g.def_of(c).name);
    }
    for c in [dragon, sorcery] {
        assert!(!can_cast(&g, c), "{}", g.def_of(c).name);
    }
    assert!(
        !can(&g, Action::CastAlternative(morph)),
        "face down it isn't legendary"
    );
    act(&mut g, Action::Cast(relic));
    settle(&mut g);
    assert_eq!((g.obj(relic).zone, g.active), (Zone::Battlefield, 2));
    priority_at(&mut g, 2, Step::Main2, 1);
    assert!(!can_cast(&g, theirs), "only you");
    g.objects[raff.0 as usize].controller = 1;
    assert!(can_cast(&g, theirs));
}

#[test]
fn quick_sliver_lets_any_player_cast_slivers_at_instant_speed() {
    let mut g = multi(4);
    let sliver = hand(&mut g, 2, "Blade Sliver");
    let changeling = hand(&mut g, 2, "Changeling Outcast");
    let dragon = hand(&mut g, 2, "Shivan Dragon");
    let mine = hand(&mut g, 0, "Blade Sliver");
    priority_at(&mut g, 0, Step::Main1, 2);
    assert!(!can_cast(&g, sliver));
    let quick = hand(&mut g, 0, "Quick Sliver");
    priority_at(&mut g, 1, Step::Main1, 0);
    act(&mut g, Action::Cast(quick)); // its own flash
    settle(&mut g);
    priority_at(&mut g, 1, Step::Main2, 2);
    assert!(can_cast(&g, sliver) && can_cast(&g, changeling) && !can_cast(&g, dragon));
    act(&mut g, Action::Cast(sliver));
    settle(&mut g);
    assert_eq!(
        (g.obj(sliver).zone, g.obj(sliver).controller),
        (Zone::Battlefield, 2)
    );
    priority_at(&mut g, 1, Step::End, 0);
    assert!(can_cast(&g, mine));
}

#[test]
fn shimmer_myr_lets_you_cast_artifacts_at_instant_speed() {
    let mut g = game2();
    put(&mut g, 0, "Shimmer Myr");
    let relic = hand(&mut g, 0, "Darksteel Ingot");
    let legend = hand(&mut g, 0, "Bello, Bard of the Brambles");
    let theirs = hand(&mut g, 1, "Darksteel Ingot");
    priority_at(&mut g, 0, Step::End, 1);
    assert!(!can_cast(&g, theirs));
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(can_cast(&g, relic) && !can_cast(&g, legend));
}

#[test]
fn rattlechains_gives_a_spirit_hexproof_and_spirits_flash() {
    let mut g = game2();
    let phantom = put(&mut g, 0, "Supreme Phantom");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = hand(&mut g, 0, "Supreme Phantom");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let chains = hand(&mut g, 0, "Rattlechains");
    act(&mut g, Action::Cast(chains));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&phantom) && offered.contains(&chains) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Object(phantom)]));
    assert!(g.keywords(phantom).has(Keywords::HEXPROOF));
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!g.keywords(phantom).has(Keywords::HEXPROOF), "until end of turn");
    assert!(can_cast(&g, other) && !can_cast(&g, dragon));
}

#[test]
fn singer_of_swift_rivers_shields_another_creature_and_gives_merfolk_flash() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let singer = hand(&mut g, 0, "Singer of Swift Rivers");
    let merfolk = hand(&mut g, 0, "Kiora's Follower");
    let changeling = hand(&mut g, 0, "Changeling Outcast");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let not_mine = hand(&mut g, 3, "Kiora's Follower");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can_cast(&g, merfolk) && !can_cast(&g, changeling));
    act(&mut g, Action::Cast(singer)); // its own flash
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && offered.contains(&elves));
    assert!(!offered.contains(&singer) && !offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(
        (g.obj(bears).shield_counters, g.obj(singer).shield_counters),
        (1, 0)
    );

    priority_at(&mut g, 1, Step::Main2, 0);
    assert!(can_cast(&g, merfolk) && can_cast(&g, changeling) && !can_cast(&g, dragon));
    act(&mut g, Action::Cast(merfolk));
    settle(&mut g);
    assert_eq!((g.obj(merfolk).zone, g.active), (Zone::Battlefield, 1));
    priority_at(&mut g, 1, Step::End, 3);
    assert!(!can_cast(&g, not_mine), "only you");

    // CR 122.1c: the counter goes instead of the damage, once.
    for (shields, zone) in [(0, Zone::Battlefield), (0, Zone::Graveyard)] {
        let bolt = hand(&mut g, 3, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![Target::Object(bears)]));
        assert_eq!((g.obj(bears).shield_counters, g.obj(bears).zone), (shields, zone));
        assert_eq!(g.obj(bears).damage, 0);
        if zone == Zone::Battlefield {
            priority_at(&mut g, 2, Step::Main1, 3);
        }
    }
}

#[test]
fn singer_of_swift_rivers_alone_shields_nothing() {
    let mut g = multi(4);
    put(&mut g, 1, "Grizzly Bears");
    let singer = hand(&mut g, 0, "Singer of Swift Rivers");
    act(&mut g, Action::Cast(singer));
    run(&mut g, |g| panic!("no target: {:?}", g.pending));
    assert_eq!(
        (g.obj(singer).zone, g.obj(singer).shield_counters),
        (Zone::Battlefield, 0)
    );
}

#[test]
fn breath_of_the_sleepless_taps_a_creature_on_an_opponents_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Breath of the Sleepless");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let first_phantom = hand(&mut g, 0, "Supreme Phantom");
    let phantom = hand(&mut g, 0, "Supreme Phantom");
    act(&mut g, Action::Cast(first_phantom));
    assert_eq!(g.items.len(), 1, "no trigger on your own turn");
    settle(&mut g);
    priority_at(&mut g, 1, Step::Main1, 0);
    act(&mut g, Action::Cast(phantom));
    let mut declinable = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        declinable |= l.iter().any(|a| !matches!(a, Action::Target(_)));
        Action::Target(Target::Object(bears))
    });
    assert!(declinable, "up to one");
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(phantom).zone, Zone::Battlefield);
}

#[test]
fn illusion_spinners_has_flash_with_a_faerie_and_hexproof_while_untapped() {
    let mut g = game2();
    let spinners = hand(&mut g, 0, "Illusion Spinners");
    let faerie = hand(&mut g, 0, "Faerie Seer");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can_cast(&g, spinners));
    put(&mut g, 0, "Faerie Seer");
    assert!(can_cast(&g, spinners) && !can_cast(&g, faerie), "only this spell");
    act(&mut g, Action::Cast(spinners));
    settle(&mut g);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    priority_at(&mut g, 1, Step::Main2, 1);
    let mut tapped = g.clone();
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&spinners));
    tapped.objects[spinners.0 as usize].tapped = true;
    act(&mut tapped, Action::Cast(bolt));
    assert!(object_targets(&tapped).contains(&spinners));
}

#[test]
fn quicksilver_gives_everything_flash_only_while_tapped() {
    let mut g = game2();
    let q = put(&mut g, 0, "Quicksilver, Speedster");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can_cast(&g, dragon) && !can(&g, Action::Activate(vision, 0)));
    g.objects[q.0 as usize].tapped = true;
    assert!(can_cast(&g, dragon));
    // CR 702.62a: a card can be suspended whenever it could be cast from hand.
    assert!(can(&g, Action::Activate(vision, 0)));
}

#[test]
fn captain_mar_vell_needs_an_opponents_spell_this_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Captain Mar-Vell, Space-Born");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let relic = hand(&mut g, 2, "Bonesplitter");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    priority_at(&mut g, 2, Step::Main1, 0);
    act(&mut g, Action::Cast(mine));
    run(&mut g, pick(vec![Target::Player(3)]));
    priority_at(&mut g, 2, Step::BeginCombat, 0);
    assert!(!can_cast(&g, dragon), "your own spell doesn't count");
    priority_at(&mut g, 2, Step::Main2, 2);
    act(&mut g, Action::Cast(relic));
    settle(&mut g);
    priority_at(&mut g, 2, Step::End, 0);
    assert!(can_cast(&g, dragon));
    priority_at(&mut g, 3, Step::Main1, 0);
    assert!(!can_cast(&g, dragon), "only that turn");
}

#[test]
fn kianne_switches_with_her_power_and_grows_as_you_draw() {
    let mut g = game2();
    let kianne = put(&mut g, 0, "Kianne, Corrupted Memory");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let sorcery = hand(&mut g, 0, "Divination");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(can_cast(&g, sorcery) && !can_cast(&g, dragon), "power 2");
    act(&mut g, Action::Cast(sorcery));
    settle(&mut g);
    assert_eq!(g.obj(kianne).counters, 2);
    g.objects[kianne.0 as usize].counters = 1;
    let sorcery = hand(&mut g, 0, "Divination");
    assert!(!can_cast(&g, sorcery) && can_cast(&g, dragon), "power 3");
}

#[test]
fn final_word_phantom_opens_each_opponents_end_step() {
    let mut g = multi(4);
    put(&mut g, 0, "Final-Word Phantom");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    priority_at(&mut g, 0, Step::End, 0);
    assert!(!can_cast(&g, dragon), "your own end step");
    for q in [1, 2, 3] {
        priority_at(&mut g, q, Step::Main2, 0);
        assert!(!can_cast(&g, dragon));
        priority_at(&mut g, q, Step::End, 0);
        assert!(can_cast(&g, dragon), "seat {q}'s end step");
    }
}

#[test]
fn tidal_barracuda_gives_everyone_flash_but_your_turn_is_yours() {
    let mut g = multi(4);
    put(&mut g, 0, "Tidal Barracuda");
    let dragon = hand(&mut g, 2, "Shivan Dragon");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let mine = hand(&mut g, 0, "Shivan Dragon");
    priority_at(&mut g, 0, Step::Main2, 2);
    assert!(!can_cast(&g, dragon) && !can_cast(&g, bolt));
    priority_at(&mut g, 1, Step::Main1, 2);
    assert!(can_cast(&g, dragon) && can_cast(&g, bolt));
    priority_at(&mut g, 1, Step::End, 0);
    assert!(can_cast(&g, mine));
}

// ---- each way of casting is judged as the spell it makes ----

/// Every way to cast the card `c` from a graveyard or exile.
fn casts_from(g: &Game, c: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::CastFromGraveyard(x) | Action::CastFromGraveyardAs(x, _) if x == c))
}

#[test]
fn a_bestowed_spell_is_an_aura_not_a_spirit_or_a_creature_spell() {
    // CR 702.103d: only its characteristics as modified by bestow count.
    for source in ["Rattlechains", "Breath of the Sleepless"] {
        let mut g = multi(4);
        put(&mut g, 0, source);
        put(&mut g, 0, "Grizzly Bears");
        let eidolon = hand(&mut g, 0, "Ghostblade Eidolon");
        assert!(can(&g, Action::CastAlternative(eidolon)), "at sorcery timing");
        priority_at(&mut g, 1, Step::Main1, 0);
        assert!(can_cast(&g, eidolon), "{source}: a Spirit");
        assert!(!can(&g, Action::CastAlternative(eidolon)), "{source}: an Aura");
    }

    let mut g = multi(4);
    let kianne = put(&mut g, 0, "Kianne, Corrupted Memory");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let howler = hand(&mut g, 0, "Nighthowler");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert_eq!(g.power(kianne), 2);
    assert!(!can_cast(&g, howler), "even: noncreature spells");
    assert!(can(&g, Action::CastAlternative(howler)));
    g.objects[kianne.0 as usize].counters = 1;
    assert!(can_cast(&g, howler), "odd: creature spells");
    assert!(!can(&g, Action::CastAlternative(howler)));
    g.objects[kianne.0 as usize].counters = 0;
    act(&mut g, Action::CastAlternative(howler));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(howler).attached_to.map(|x| x.0), Some(bears));
}

#[test]
fn halves_and_back_faces_have_their_own_flash() {
    let mut g = multi(4);
    let split = hand(&mut g, 0, "Boom // Bust");
    let student = put(&mut g, 0, "Studious First-Year // Rampant Growth");
    g.become_prepared(student);
    let god = hand(&mut g, 0, "Tergrid, God of Fright // Tergrid's Lantern");
    let hermit = graveyard(&mut g, 0, "Malevolent Hermit // Benevolent Geist");
    let disturb = Action::CastFromGraveyardAs(hermit, bolt_core::game::DISTURB_CAST);
    let all = [
        Action::CastOmen(split),
        Action::CastOmen(student),
        Action::CastModal(god, 1),
        disturb,
    ];
    for a in all {
        assert!(can(&g, a), "at sorcery timing: {a:?}");
    }
    priority_at(&mut g, 1, Step::Main1, 0);
    let ok = |g: &Game| all.map(|a| can(g, a));
    assert_eq!(ok(&g), [false; 4]);
    // An artifact back face; a Spirit back face; the halves are neither.
    let with = |g: &Game, source: &str| {
        let mut h = g.clone();
        put(&mut h, 0, source);
        h
    };
    let myr = with(&g, "Shimmer Myr");
    assert_eq!(ok(&myr), [false, false, true, false]);
    assert!(!can_cast(&myr, god), "its front isn't an artifact");
    assert_eq!(ok(&with(&g, "Rattlechains")), [false, false, false, true]);
    // Noncreature spells (power 2): both halves and the Lantern, not the Geist.
    let kianne = with(&g, "Kianne, Corrupted Memory");
    assert_eq!(ok(&kianne), [true, true, true, false]);
}

#[test]
fn flash_covers_spells_cast_from_other_zones_too() {
    // Each permission to cast from a graveyard, in your own combat: only with Tidal Barracuda.
    for (source, card) in [
        ("Muldrotha, the Gravetide", "Grizzly Bears"),
        ("Karador, Ghost Chieftain", "Grizzly Bears"),
        ("Serra Paragon", "Grizzly Bears"),
        ("Rivaz of the Claw", "Shivan Dragon"),
        ("Kess, Dissident Mage", "Divination"),
        ("Underworld Breach", "Grizzly Bears"),
        ("Craterhoof Behemoth", "Quilled Greatwurm"),
        ("Grizzly Bears", "Storied Veteran"),
    ] {
        let mut g = multi(4);
        let x = put(&mut g, 0, source);
        for _ in 0..4 {
            graveyard(&mut g, 0, "Forest"); // to exile for Underworld Breach
        }
        if card == "Quilled Greatwurm" {
            g.objects[x.0 as usize].counters = 6;
        }
        let c = graveyard(&mut g, 0, card);
        assert!(casts_from(&g, c), "{source}: at sorcery timing");
        priority_at(&mut g, 0, Step::BeginCombat, 0);
        assert!(!casts_from(&g, c), "{source}: no flash");
        put(&mut g, 0, "Tidal Barracuda");
        assert!(casts_from(&g, c), "{source}: flash");
    }
}

#[test]
fn flash_covers_yawgmoths_will_the_tomb_and_the_dissident() {
    let mut g = multi(4);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let will = hand(&mut g, 0, "Yawgmoth's Will");
    act(&mut g, Action::Cast(will));
    settle(&mut g);
    priority_at(&mut g, 0, Step::BeginCombat, 0);
    assert!(!casts_from(&g, bears));
    put(&mut g, 0, "Tidal Barracuda");
    assert!(casts_from(&g, bears));

    let mut g = multi(4);
    let journal = put(&mut g, 0, "Tarrian's Journal // The Tomb of Aclazotz");
    act(&mut g, Action::Activate(journal, 1));
    settle(&mut g);
    g.objects[journal.0 as usize].tapped = false;
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(journal, 0));
    settle(&mut g);
    assert!(casts_from(&g, bears));
    priority_at(&mut g, 0, Step::BeginCombat, 0);
    assert!(!casts_from(&g, bears));
    put(&mut g, 0, "Tidal Barracuda");
    assert!(casts_from(&g, bears));

    let mut g = multi(4);
    let dissident = put(&mut g, 0, "Dawnhand Dissident");
    let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Exile);
    let zcc = |g: &Game, x| g.obj(x).zcc;
    g.exiled_with
        .push((dissident, zcc(&g, dissident), elves, zcc(&g, elves)));
    let hoof = put(&mut g, 0, "Craterhoof Behemoth");
    g.objects[hoof.0 as usize].counters = 3;
    assert!(casts_from(&g, elves));
    priority_at(&mut g, 0, Step::BeginCombat, 0);
    assert!(!casts_from(&g, elves));
    put(&mut g, 0, "Tidal Barracuda");
    assert!(casts_from(&g, elves));
}

#[test]
fn flash_covers_web_slinging_and_into_the_pit() {
    let mut g = multi(4);
    let peter = put(&mut g, 0, "Peter Parker // Amazing Spider-Man");
    act(&mut g, Action::Activate(peter, 0));
    settle(&mut g);
    assert_eq!(g.def_of(peter).name, "Amazing Spider-Man");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let legend = hand(&mut g, 0, "Captain Sisay");
    let sling = Action::CastWith(legend, bears);
    assert!(can(&g, sling));
    priority_at(&mut g, 0, Step::BeginCombat, 0);
    assert!(!can(&g, sling));
    put(&mut g, 0, "Raff Capashen, Ship's Mage");
    assert!(can(&g, sling), "legendary: historic");

    let mut g = multi(4);
    put(&mut g, 0, "Into the Pit");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library); // on top
    let pit = Action::CastWith(angel, bears);
    assert!(can(&g, pit));
    priority_at(&mut g, 0, Step::BeginCombat, 0);
    assert!(!can(&g, pit));
    put(&mut g, 0, "Tidal Barracuda");
    assert!(can(&g, pit));
}

#[test]
fn flash_gives_nothing_to_a_player_who_cant_cast() {
    // On its controller's turn, Tidal Barracuda's flash doesn't let the others escape a spell.
    let mut g = multi(4);
    put(&mut g, 2, "Underworld Breach");
    for _ in 0..4 {
        graveyard(&mut g, 2, "Forest");
    }
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let veteran = graveyard(&mut g, 2, "Storied Veteran");
    put(&mut g, 0, "Tidal Barracuda");
    priority_at(&mut g, 0, Step::BeginCombat, 2);
    assert!(!casts_from(&g, bears) && !casts_from(&g, veteran));
    priority_at(&mut g, 1, Step::Upkeep, 2);
    put(&mut g, 2, "Underworld Breach"); // the first was sacrificed
    assert!(casts_from(&g, bears) && casts_from(&g, veteran));
}

// ---- suspending needs the card to be castable (CR 702.62a, 702.62c) ----

#[test]
fn a_card_you_cant_cast_cant_be_suspended() {
    let cards = [
        "Suspended Sentence",
        "Phthisis",
        "Inspiring Refrain",
        "Ancestral Vision",
    ];
    let mut g = multi(4);
    let held = cards.map(|n| hand(&mut g, 0, n));
    let ok = |g: &Game| held.map(|c| can(g, Action::Activate(c, 0)));
    assert_eq!(
        ok(&g),
        [true; 4],
        "no target, and not the mana to cast it, is needed"
    );
    // One spell each turn, and it was cast.
    let mut law = g.clone();
    put(&mut law, 2, "Rule of Law");
    assert_eq!(ok(&law), [true; 4]);
    let relic = hand(&mut law, 0, "Bonesplitter");
    act(&mut law, Action::Cast(relic));
    settle(&mut law);
    assert_eq!(ok(&law), [false; 4]);
    // No spells with even mana values: 4, 6, 6 and 0.
    let mut even = g.clone();
    put(&mut even, 1, "Void Winnower");
    assert_eq!(ok(&even), [false; 4]);
    // An instant can be suspended on another player's turn, not on the turn of one whose opponents
    // can't cast spells.
    put(&mut g, 1, "Voice of Victory");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert_eq!(ok(&g), [false; 4]);
    priority_at(&mut g, 2, Step::Main1, 0);
    assert_eq!(ok(&g), [true, false, false, false]);
    walker(&mut g, 3, "Teferi, Time Raveler", 4);
    assert_eq!(ok(&g), [false; 4], "only as a sorcery");
}

#[test]
fn any_flash_permission_lets_you_suspend_a_sorcery_at_instant_speed() {
    for source in ["Vedalken Orrery", "Tidal Barracuda", "Valley Floodcaller"] {
        let mut g = multi(4);
        let phthisis = hand(&mut g, 0, "Phthisis");
        priority_at(&mut g, 1, Step::Main1, 0);
        let suspend = Action::Activate(phthisis, 0);
        assert!(!can(&g, suspend));
        put(&mut g, 0, source);
        assert!(can(&g, suspend), "{source}");
        act(&mut g, suspend);
        settle(&mut g);
        assert_eq!(time(&g, phthisis), (Zone::Exile, 5));
    }
}

// ---- equip and activate at another time ----

#[test]
fn leonin_shikari_equips_at_instant_speed() {
    let mut g = multi(4);
    let blade = put(&mut g, 0, "Bonesplitter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let theirs = put(&mut g, 1, "Bonesplitter");
    put(&mut g, 1, "Grizzly Bears");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can(&g, Action::Activate(blade, 0)));
    put(&mut g, 0, "Leonin Shikari");
    priority_at(&mut g, 2, Step::BeginCombat, 0);
    assert!(can(&g, Action::Activate(blade, 0)));
    assert!(!can(&g, Action::Activate(vision, 0)), "equip abilities only");
    act(&mut g, Action::Activate(blade, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(blade).attached_to.map(|a| a.0), Some(bears));
    assert_eq!(g.power(bears), 4);
    priority_at(&mut g, 2, Step::Main2, 1);
    assert!(!can(&g, Action::Activate(theirs, 0)), "only you");
}

#[test]
fn leonin_shikari_covers_equip_commander() {
    let mut g = multi(4);
    let suit = put(&mut g, 0, "Unstable Molecule Suit");
    let a = put(&mut g, 0, "Bello, Bard of the Brambles");
    let b = put(&mut g, 0, "Ms. Bumbleflower");
    g.commanders[0] = Some(a);
    g.partners[0] = Some(b);
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can(&g, Action::Activate(suit, 0)));
    put(&mut g, 0, "Leonin Shikari");
    priority_at(&mut g, 2, Step::BeginCombat, 0);
    act(&mut g, Action::Activate(suit, 0));
    assert!(can(&g, Action::Pick(a)) && can(&g, Action::Pick(b)), "either one");
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!(g.obj(suit).attached_to.map(|x| x.0), Some(b));
}

#[test]
fn desert_hits_an_attacker_only_in_the_end_of_combat_step() {
    let mut g = multi(4);
    let desert = put(&mut g, 1, "Desert");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let home = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(desert, 0)));
    attack(&mut g, &[(bears, 2), (dragon, 3)]);
    priority_at(&mut g, 0, Step::DeclareBlockers, 1);
    assert!(!can(&g, Action::Activate(desert, 0)));
    // With forced passes skipped, as in real games, its controller still gets to act.
    g.auto_pass = true;
    advance(&mut g, |g| {
        g.step == Step::EndCombat && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::Activate(desert, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && offered.contains(&dragon) && !offered.contains(&home));
    g.auto_pass = false;
    run(&mut g, pick(vec![Target::Object(dragon)]));
    assert_eq!((g.obj(dragon).damage, g.obj(bears).damage), (1, 0));
    priority_at(&mut g, 0, Step::Main2, 1);
    assert!(!can(&g, Action::Activate(desert, 0)));
    // Nothing attacks: no target, so it can't be activated.
    priority_at(&mut g, 1, Step::EndCombat, 1);
    assert!(!can(&g, Action::Activate(desert, 0)));
}

#[test]
fn desert_cant_hit_an_attacker_that_regenerated() {
    let mut g = multi(4);
    let deserts = [put(&mut g, 1, "Desert"), put(&mut g, 1, "Desert")];
    let changeling = put(&mut g, 0, "Skeletal Changeling");
    attack(&mut g, &[(changeling, 2)]);
    act(&mut g, Action::Activate(changeling, 0));
    settle(&mut g);
    priority_at(&mut g, 0, Step::EndCombat, 1);
    act(&mut g, Action::Activate(deserts[0], 0));
    assert!(can(&g, Action::Target(Target::Object(changeling))));
    run(&mut g, pick(vec![Target::Object(changeling)]));
    assert_eq!(
        (g.obj(changeling).zone, g.obj(changeling).damage),
        (Zone::Battlefield, 0)
    );
    priority_at(&mut g, 0, Step::EndCombat, 1);
    // CR 506.4: regenerating removed it from combat.
    assert!(!can(&g, Action::Activate(deserts[1], 0)));
}

// ---- planeswalkers ----

#[test]
fn daretti_discards_and_draws_that_many() {
    let mut g = game2();
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    let a = hand(&mut g, 0, "Shivan Dragon");
    let b = hand(&mut g, 0, "Divination");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Loyalty(d, 0));
    let mut left = vec![a, b];
    run(&mut g, |g| {
        assert!(can(g, Action::No), "up to two");
        Action::Discard(left.remove(0))
    });
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!((hand_len(&g, 0), g.obj(d).loyalty), (n, 5));
}

#[test]
fn daretti_trades_a_chosen_artifact_for_one_in_the_graveyard() {
    let mut g = game2();
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 5);
    let engine = graveyard(&mut g, 0, "Wurmcoil Engine");
    let blade = put(&mut g, 0, "Bonesplitter");
    let ingot = put(&mut g, 0, "Darksteel Ingot");
    act(&mut g, Action::Loyalty(d, 1));
    run(&mut g, |g| {
        if g.decision.is_some() {
            let l = g.legal_actions();
            assert_eq!(l.len(), 2);
            assert!(l.contains(&Action::Pick(blade)));
            Action::Pick(ingot)
        } else {
            Action::Target(Target::Object(engine))
        }
    });
    assert_eq!(
        (g.obj(ingot).zone, g.obj(blade).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(g.obj(engine).zone, Zone::Battlefield);

    // No artifact to sacrifice: nothing comes back.
    let mut g = game2();
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 5);
    let engine = graveyard(&mut g, 0, "Wurmcoil Engine");
    act(&mut g, Action::Loyalty(d, 1));
    run(&mut g, pick(vec![Target::Object(engine)]));
    assert_eq!((g.obj(engine).zone, g.obj(d).loyalty), (Zone::Graveyard, 3));
}

#[test]
fn darettis_emblem_returns_your_artifacts_at_the_next_end_step() {
    let mut g = multi(4);
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 10);
    let mine = put(&mut g, 0, "Universal Automaton");
    let gone = put(&mut g, 0, "Universal Automaton");
    let late = put(&mut g, 0, "Universal Automaton");
    let theirs = put(&mut g, 2, "Universal Automaton");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolts: Vec<ObjId> = (0..5).map(|_| hand(&mut g, 0, "Lightning Bolt")).collect();
    act(&mut g, Action::Loyalty(d, 2));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    for (bolt, at) in [(0, mine), (1, gone), (2, theirs), (3, bears)] {
        cast_with(&mut g, bolts[bolt], pick(vec![Target::Object(at)]));
        assert_eq!(g.obj(at).zone, Zone::Graveyard);
    }
    // A card that left the graveyard and came back is a new object.
    g.objects[gone.0 as usize].zcc += 1;
    priority_at(&mut g, 0, Step::Main2, 0);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "not before the end step");
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(!g.items.is_empty(), "the delayed triggers use the stack");
    settle(&mut g);
    assert_eq!((g.obj(mine).zone, g.obj(mine).controller), (Zone::Battlefield, 0));
    for x in [gone, theirs, bears] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    // During the end step: the next one, which is another player's.
    cast_with(&mut g, bolts[4], pick(vec![Target::Object(late)]));
    priority_at(&mut g, 1, Step::Main2, 0);
    assert_eq!(g.obj(late).zone, Zone::Graveyard);
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    assert_eq!(g.obj(late).zone, Zone::Battlefield);
}

// Official ruling, 2014-07-18, from Scryfall's rulings for the card, supplied by f3:
// "Because the last ability modifies the rules of the game, it affects not only planeswalkers you control
// when it resolves, but also planeswalkers that come under your control later in the turn."
// "After the last ability resolves, you'll essentially be able to activate a loyalty ability of each
// planeswalker you control a total of twice during your turn. The timing rules for when you can activate
// loyalty abilities apply each time; it must be your main phase and the stack must be empty."
// "Each additional time The Chain Veil's last ability resolves will allow you to activate a loyalty ability
// of each planeswalker you control an additional time. For example, if you activate The Chain Veil's last
// ability, untap it, then activate it again, you can activate a loyalty ability of a planeswalker you
// control three times that turn."
#[test]
fn the_chain_veil_gives_each_of_your_planeswalkers_one_more_activation() {
    let mut g = multi(4);
    let veil = put(&mut g, 0, "The Chain Veil");
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    let theirs = walker(&mut g, 2, "Daretti, Scrap Savant", 3);
    let plus = |x| Action::Loyalty(x, 0);
    let use_it = |g: &mut Game, x| {
        act(g, plus(x));
        run(g, no_or_first);
    };
    use_it(&mut g, d);
    assert!(!can(&g, plus(d)));
    act(&mut g, Action::Activate(veil, 0));
    settle(&mut g);
    use_it(&mut g, d);
    assert!(!can(&g, plus(d)), "once more only");
    // One that arrives later this turn is covered too.
    let late = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    let beast = Action::Loyalty(late, 1);
    for _ in 0..2 {
        act(&mut g, beast);
        settle(&mut g);
    }
    assert!(!can(&g, beast) && !can(&g, plus(late)));
    // A second activation adds another for each.
    g.objects[veil.0 as usize].tapped = false;
    act(&mut g, Action::Activate(veil, 0));
    settle(&mut g);
    use_it(&mut g, d);
    assert!(!can(&g, plus(d)) && can(&g, plus(late)));
    assert_eq!(g.obj(d).loyalty, 9);
    // Another player's planeswalkers and later turns get nothing.
    priority_at(&mut g, 2, Step::Main1, 2);
    use_it(&mut g, theirs);
    assert!(!can(&g, plus(theirs)));
    priority_at(&mut g, 0, Step::Main1, 0);
    use_it(&mut g, d);
    assert!(!can(&g, plus(d)));
}

// Official ruling, 2014-07-18, from Scryfall's rulings for the card, supplied by f3:
// "Each additional time The Chain Veil's last ability resolves will allow you to activate a loyalty ability
// of each planeswalker you control an additional time. For example, if you activate The Chain Veil's last
// ability, untap it, then activate it again, you can activate a loyalty ability of a planeswalker you
// control three times that turn."
#[test]
fn the_chain_veil_used_twice_in_a_turn_allows_three_activations() {
    let mut g = multi(4);
    let veil = put(&mut g, 0, "The Chain Veil");
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    for _ in 0..2 {
        g.objects[veil.0 as usize].tapped = false; // untapped in between
        act(&mut g, Action::Activate(veil, 0));
        settle(&mut g);
    }
    for _ in 0..3 {
        act(&mut g, Action::Loyalty(d, 0));
        run(&mut g, no_or_first);
    }
    assert!(!can(&g, Action::Loyalty(d, 0)), "not a fourth");
    assert_eq!(g.obj(d).loyalty, 9);
}

// Oath of Teferi's ruling, 2018-04-27 (read 12-23 at https://mtg.wtf/card/dom/200/Oath-of-Teferi):
// "If you somehow control more than one Oath of Teferi, you won't be able to activate abilities of
// planeswalkers you control more than twice in one turn."
#[test]
fn two_oaths_of_teferi_still_allow_only_two_activations() {
    let mut g = multi(4);
    // Oath of Teferi is legendary: Sakashima turns the legend rule off, so both stay.
    put(&mut g, 0, "Sakashima of a Thousand Faces");
    put(&mut g, 0, "Oath of Teferi");
    put(&mut g, 0, "Oath of Teferi");
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    for _ in 0..2 {
        act(&mut g, Action::Loyalty(d, 0));
        run(&mut g, no_or_first);
    }
    assert_eq!(named(&g, 0, "Oath of Teferi").len(), 2, "both still there");
    assert!(!can(&g, Action::Loyalty(d, 0)), "not a third");
    assert_eq!(g.obj(d).loyalty, 7);
}

// There is no official ruling for The Chain Veil with Oath of Teferi. Three activations is f3's own
// reasoning (12-23): the Oath makes the base twice, and each Chain Veil resolution adds one more.
#[test]
fn the_chain_veil_and_oath_of_teferi_make_three() {
    let mut g = game2();
    let veil = put(&mut g, 0, "The Chain Veil");
    put(&mut g, 0, "Oath of Teferi");
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    act(&mut g, Action::Activate(veil, 0));
    settle(&mut g);
    for _ in 0..3 {
        act(&mut g, Action::Loyalty(d, 0));
        run(&mut g, no_or_first);
    }
    assert!(!can(&g, Action::Loyalty(d, 0)));
}

// Gatherer rulings, 7/18/2014 (read 12-23 at https://gatherer.wizards.com/CMM/en-us/943/the-chain-veil):
// "For the first ability, it doesn't matter whether the planeswalker is still on the battlefield as your end
// step begins. If you activated one of its loyalty abilities that turn, The Chain Veil's triggered ability
// won't trigger."
#[test]
fn the_chain_veil_costs_2_life_in_your_end_step_without_a_loyalty_ability() {
    let mut g = multi(4);
    put(&mut g, 0, "The Chain Veil");
    let d = walker(&mut g, 0, "Daretti, Scrap Savant", 3);
    let theirs = walker(&mut g, 1, "Daretti, Scrap Savant", 3);
    act(&mut g, Action::Loyalty(d, 0));
    run(&mut g, no_or_first);
    priority_at(&mut g, 1, Step::Main1, 1);
    assert_eq!(life(&g), vec![40; 4], "activated one");
    act(&mut g, Action::Loyalty(theirs, 0));
    run(&mut g, no_or_first);
    priority_at(&mut g, 0, Step::Main1, 0);
    assert_eq!(life(&g), vec![40; 4], "only your own end step");
    priority_at(&mut g, 1, Step::Main1, 1);
    assert_eq!(life(&g), vec![38, 40, 40, 40], "not activated");
}

// ---- time counters ----

/// Passes until `p` may cast a card for free.
fn free_cast(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::FreeCast(p));
}

fn time(g: &Game, c: ObjId) -> (Zone, u8) {
    (g.obj(c).zone, g.obj(c).time_counters)
}

#[test]
fn inspiring_refrain_comes_back_every_three_upkeeps() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Inspiring Refrain");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!((time(&g, c), hand_len(&g, 0)), ((Zone::Exile, 3), n + 1));
    priority_at(&mut g, 3, Step::Main1, 3);
    assert_eq!(time(&g, c), (Zone::Exile, 3), "only its owner's upkeep");
    priority_at(&mut g, 0, Step::Upkeep, 0);
    assert_eq!(time(&g, c), (Zone::Exile, 2));
    free_cast(&mut g, 0);
    assert_eq!((g.active, g.step), (0, Step::Upkeep));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!((time(&g, c), hand_len(&g, 0)), ((Zone::Exile, 3), n + 2));
    // Declined: it stays in exile for good.
    free_cast(&mut g, 0);
    let decline = g
        .legal_actions()
        .into_iter()
        .find(|&a| a != Action::Cast(c))
        .expect("may");
    act(&mut g, decline);
    priority_at(&mut g, 0, Step::Main1, 0);
    assert_eq!(time(&g, c), (Zone::Exile, 0));
    assert!(!can_cast(&g, c));
}

#[test]
fn a_copy_of_inspiring_refrain_leaves_the_original_alone() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Inspiring Refrain");
    let twin = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Cast(twin));
    act(&mut g, Action::Target(Target::Object(c)));
    let n = hand_len(&g, 0);
    while hand_len(&g, 0) == n {
        act(&mut g, Action::PassPriority); // the copy draws first
    }
    assert_eq!(time(&g, c), (Zone::Stack, 0));
    assert_eq!(g.items.len(), 1);
    settle(&mut g);
    assert_eq!((time(&g, c), hand_len(&g, 0)), ((Zone::Exile, 3), n + 4));
}

#[test]
fn suspended_sentence_hits_the_creatures_controller() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Suspended Sentence");
    let stolen = put(&mut g, 1, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 2;
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&stolen) && !offered.contains(&mine));
    run(&mut g, pick(vec![Target::Object(stolen)]));
    assert_eq!(g.obj(stolen).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 37, 40], "its controller, not its owner");
    assert_eq!(time(&g, c), (Zone::Exile, 3));

    // Its target gone: it doesn't resolve, so it goes to the graveyard.
    let c = hand(&mut g, 0, "Suspended Sentence");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bears = put(&mut g, 3, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    assert_eq!(time(&g, c), (Zone::Graveyard, 0));
    assert_eq!(life(&g)[3], 40);
}

#[test]
fn suspended_sentence_can_be_suspended_at_instant_speed() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Suspended Sentence");
    let sorcery = hand(&mut g, 0, "Inspiring Refrain");
    let bears = put(&mut g, 2, "Grizzly Bears");
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can(&g, Action::Activate(sorcery, 0)));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(time(&g, c), (Zone::Exile, 3));
    free_cast(&mut g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.obj(bears).zone, life(&g)[2]), (Zone::Graveyard, 37));
    assert_eq!(time(&g, c), (Zone::Exile, 3), "and again");
}

#[test]
fn phthisis_drains_power_plus_toughness() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Phthisis");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    g.objects[dragon.0 as usize].controller = 2;
    cast_with(&mut g, c, pick(vec![Target::Object(dragon)]));
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 30, 40]);
    assert_eq!(time(&g, c), (Zone::Graveyard, 0));
    let c = hand(&mut g, 0, "Phthisis");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(time(&g, c), (Zone::Exile, 5));
}

#[test]
fn phthisis_counts_an_indestructible_creature_and_negative_power() {
    let mut g = multi(4);
    let colossus = put(&mut g, 1, "Darksteel Colossus");
    let loot = put(&mut g, 2, "Loot, the Anomaly");
    assert_eq!((g.power(loot), g.toughness(loot)), (-2, 4));
    let third = put(&mut g, 3, "Loot, the Anomaly");
    g.objects[third.0 as usize].counters = -3;
    for c in [colossus, loot, third] {
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = false;
        }
        let phthisis = hand(&mut g, 0, "Phthisis");
        cast_with(&mut g, phthisis, pick(vec![Target::Object(c)]));
    }
    assert_eq!(g.obj(colossus).zone, Zone::Battlefield);
    assert_eq!(
        (g.obj(loot).zone, g.obj(third).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(life(&g), vec![40, 18, 38, 40], "11 + 11; -2 + 4; -5 + 1");
}

#[test]
fn dooms_time_platform_suspends_a_nonland_card_from_your_graveyard() {
    let mut g = multi(4);
    put(&mut g, 0, "Doom's Time Platform");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dragon = graveyard(&mut g, 0, "Shivan Dragon");
    let land = graveyard(&mut g, 0, "Forest");
    let theirs = graveyard(&mut g, 2, "Shivan Dragon");
    attack(&mut g, &[(bears, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    let offered = object_targets(&g);
    assert!(offered.contains(&dragon) && !offered.contains(&land) && !offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(dragon)]));
    assert_eq!(time(&g, dragon), (Zone::Exile, 2));
    priority_at(&mut g, 0, Step::Upkeep, 0);
    assert_eq!(time(&g, dragon), (Zone::Exile, 1));
    free_cast(&mut g, 0);
    act(&mut g, Action::Cast(dragon));
    settle(&mut g);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert!(g.keywords(dragon).has(Keywords::HASTE));
}

#[test]
fn games_without_these_cards_are_unchanged() {
    let mut g = multi(4);
    assert!(!g.w4casting.on);
    let blade = put(&mut g, 0, "Bonesplitter");
    put(&mut g, 0, "Grizzly Bears");
    let legend = hand(&mut g, 0, "Bello, Bard of the Brambles");
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 3);
    act(&mut g, Action::Loyalty(garruk, 1));
    settle(&mut g);
    assert!(!can(&g, Action::Loyalty(garruk, 1)));
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can_cast(&g, legend) && !can(&g, Action::Activate(blade, 0)));
    assert!(!g.w4casting.on);
}
