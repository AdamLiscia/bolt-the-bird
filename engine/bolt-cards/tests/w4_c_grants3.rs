//! Cards push 4, lane GRANTS3. Scripts in src/scripts/w4_c_grants3.rs. Helpers copied from w4_c_p2b.rs.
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
    Action, CommanderOptions, Decision, FaceDownSlot, Game, Keywords, ObjId, Pending, Step, Target, When,
    Zone,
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
fn every_lane_w4_c_grants3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GRANTS3_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attackers(g);
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes through combat (no blocks) to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

fn power(g: &Game, c: ObjId) -> i32 {
    g.power(c)
}

/// The activated abilities `c` can use now.
fn usable(g: &Game, c: ObjId) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Passes until seat `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Casts `name` from hand at `at` (each chosen in turn), and resolves everything.
fn cast_at(g: &mut Game, p: usize, name: &str, at: &[ObjId]) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(obj(t)));
    }
    run(g, first);
}

/// Attacks seat `q` with `a`, blocked by `b`, and resolves what that triggers.
fn attack_blocked(g: &mut Game, a: ObjId, q: usize, b: ObjId) {
    attack(g, &[(a, q)]);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    act(
        g,
        Action::Block {
            blocker: b,
            attacker: a,
        },
    );
    act(g, Action::FinishBlocks);
    settle(g);
}

/// Casts the Aura `name` of seat `p` on `at`; the Aura.
fn enchant(g: &mut Game, p: usize, name: &str, at: ObjId) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![obj(at)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(at));
    c
}

/// The first of `want` that's legal, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Adds a card to the top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn face_downs(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.obj(x).face_down).collect()
}

/// CR 708.2a: "If a face-up permanent is turned face down by a spell or ability that doesn't list any
/// characteristics for that object, it becomes a 2/2 face-down creature with no text, no name, no
/// subtypes, and no mana cost. A permanent that enters the battlefield face down also has these
/// characteristics unless otherwise specified by the effect".
/// Whether `id` is a face-down 2/2 creature without the other's artifact type and subtype.
fn plain_face_down(g: &Game, id: ObjId) -> bool {
    let (o, t) = (g.obj(id), g.types_of(id));
    o.zone == Zone::Battlefield
        && o.face_down
        && t.creature
        && !t.artifact
        && !t.enchantment
        && !g.has_subtype(id, "Cyberman")
}

/// Whether `id` is a face-down Cyberman artifact creature with no name, color or keywords.
fn cyberman(g: &Game, id: ObjId) -> bool {
    let (o, t) = (g.obj(id), g.types_of(id));
    o.zone == Zone::Battlefield
        && o.face_down
        && t.creature
        && t.artifact
        && !t.legendary
        && g.has_subtype(id, "Cyberman")
        && g.def_of(id).name.is_empty()
        && g.colors_of(id) == [false; 5]
        && g.def_of(id).triggers.is_empty()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Whether `id` can be turned face up now.
fn can_turn_up(g: &Game, id: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateX { id: x, .. } if x == id))
}

fn to_end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && !(g.items.is_empty() && g.triggered.is_empty())
    });
}

// ---- Abilities given to groups ----

#[test]
fn dead_before_sunrise_arms_your_outlaws_this_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let siren = put(&mut g, 0, "Siren Stormtamer"); // a Pirate
        let assassin = put(&mut g, 0, "Silumgar Assassin");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Fanatical Firebrand");
        let target = put(&mut g, q, "Fire Elemental");
        let shots = |g: &Game, x: ObjId| -> Vec<usize> {
            let l = usable(g, x).into_iter();
            l.filter(|&k| g.activated_of(x, k).tap).collect()
        };
        let before = (pt(&g, siren), pt(&g, theirs));
        assert_eq!(before, ((1, 1), (1, 1)));
        let c = hand(&mut g, 0, "Dead Before Sunrise");
        cast_with(&mut g, c, first);
        assert_eq!((pt(&g, siren), pt(&g, assassin)), ((2, 1), (3, 1)));
        assert_eq!((pt(&g, bears), pt(&g, theirs)), ((2, 2), (1, 1)));
        assert_eq!((shots(&g, siren).len(), shots(&g, bears).len()), (1, 0));
        // CR 611.2c: "the set of objects it affects is determined when that continuous effect begins. After
        // that point, the set won't change."
        let late = put(&mut g, 0, "Fanatical Firebrand");
        assert_eq!(pt(&g, late), (1, 1));
        let k = shots(&g, siren)[0];
        act(&mut g, Action::Activate(siren, k));
        run(&mut g, pick(vec![obj(target)]));
        assert_eq!((g.obj(target).damage, g.obj(siren).tapped), (2, true));
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(pt(&g, siren), (1, 1));
        assert!(shots(&g, siren).is_empty() && shots(&g, assassin).is_empty());
    }
}

#[test]
fn jo_grant_gives_historic_cards_cycling() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ring = hand(&mut g, 0, "Sol Ring");
        assert!(usable(&g, ring).is_empty());
        let jo = put(&mut g, 0, "Jo Grant");
        let kari = hand(&mut g, 0, "Kari Zev, Skyship Raider");
        let saga = hand(&mut g, 0, "Death in Heaven");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let theirs = hand(&mut g, q, "Sol Ring");
        for c in [ring, kari, saga] {
            assert_eq!(usable(&g, c).len(), 1, "{}", g.def_of(c).name);
        }
        assert!(usable(&g, bears).is_empty() && g.def_of(theirs).activated.is_empty());
        let cards = g.players[0].hand.len();
        for (k, c) in [ring, kari].into_iter().enumerate() {
            let a = usable(&g, c)[0];
            act(&mut g, Action::Activate(c, a));
            settle(&mut g);
            assert_eq!((zone(&g, c), g.obj(jo).counters), (Zone::Graveyard, k as i32 + 1));
            assert_eq!(g.players[0].hand.len(), cards, "discarded, and drew");
        }
        // Without her there's no cycling.
        cast_at(&mut g, 0, "Lightning Bolt", &[jo]);
        cast_at(&mut g, 0, "Shock", &[jo]);
        assert_eq!(zone(&g, jo), Zone::Graveyard);
        assert!(usable(&g, saga).is_empty());
    }
}

#[test]
fn karvanista_and_lupari_shield() {
    let name = "Karvanista, Loyal Lupari // Lupari Shield";
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let human = put(&mut g, 0, "Thalia's Lieutenant");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Thalia's Lieutenant");
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::CastOmen(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");
        let hard = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::INDESTRUCTIBLE);
        let late = put(&mut g, 0, "Imperial Recruiter");
        assert!(hard(&g, human) && !hard(&g, bears) && !hard(&g, theirs) && !hard(&g, late));
        // Still in the last opponent's turn, over yours next.
        let last = g.turn + n as u32 - 1;
        turn_of(&mut g, last, n - 1);
        assert!(hard(&g, human));
        turn_of(&mut g, last + 1, 0);
        assert!(!hard(&g, human));
        // From exile, and it attacks next turn cycle.
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        attack(&mut g, &[(c, q)]); // haste
        settle(&mut g);
        assert_eq!((g.obj(human).counters, g.obj(late).counters), (1, 1));
        assert_eq!((g.obj(bears).counters, g.obj(theirs).counters), (0, 0));
    }
}

#[test]
fn summoning_materia_works_while_attached_to_a_creature() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let materia = put(&mut g, 0, "Summoning Materia");
        let top = on_top(&mut g, 0, "Llanowar Elves");
        assert!(!can(&g, Action::Cast(top)), "not attached");
        let k = usable(&g, materia)[0];
        act(&mut g, Action::Activate(materia, k));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(materia).attached_to.map(|a| a.0), Some(bears));
        assert_eq!(pt(&g, bears), (4, 4));
        assert!(g.keywords(bears).has(Keywords::VIGILANCE));
        assert!(g.mana_sources(0).iter().any(|s| s.0 == bears), "taps for green");
        act(&mut g, Action::Cast(top));
        settle(&mut g);
        assert_eq!(zone(&g, top), Zone::Battlefield);
        // Only creature spells, only yours.
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        let elves = on_top(&mut g, q, "Llanowar Elves");
        assert!(!can(&g, Action::Cast(bolt)) && !can(&g, Action::Cast(elves)));
        let mystic = on_top(&mut g, 0, "Elvish Mystic");
        assert!(can(&g, Action::Cast(mystic)));
        cast_at(&mut g, 0, "Murder", &[bears]);
        assert!(!can(&g, Action::Cast(mystic)), "it came off");
    }
}

// ---- Mass effects ----

#[test]
fn swift_demise_destroys_what_was_dealt_damage() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Fire Elemental");
        let hurt = put(&mut g, q, "Fire Elemental");
        let target = put(&mut g, 1, "Colossal Dreadmaw");
        let whole = put(&mut g, q, "Grizzly Bears");
        // Damage from before Swift Demise was cast counts.
        let demise = hand(&mut g, 0, "Swift Demise");
        cast_at(&mut g, 0, "Shock", &[mine]);
        cast_at(&mut g, 0, "Shock", &[hurt]);
        cast_with(&mut g, demise, pick(vec![obj(target)]));
        assert_eq!(
            (zone(&g, hurt), zone(&g, target)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(
            (zone(&g, mine), zone(&g, whole)),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn leonin_bladetrap_hits_attackers_without_flying() {
    for n in [2, 4] {
        let mut g = multi(n);
        let trap = put(&mut g, 0, "Leonin Bladetrap");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let angel = put(&mut g, 1, "Serra Angel");
        let home = put(&mut g, 1, "Grizzly Bears");
        let next = g.turn + 1;
        turn_of(&mut g, next, 1);
        attack(&mut g, &[(bears, 0), (angel, 0)]);
        until_priority(&mut g, 0);
        act(&mut g, Action::Activate(trap, 0));
        assert_eq!(zone(&g, trap), Zone::Graveyard);
        settle(&mut g);
        assert_eq!(
            (zone(&g, bears), zone(&g, home)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!((zone(&g, angel), g.obj(angel).damage), (Zone::Battlefield, 0));
    }
}

// ---- Face down ----

#[test]
fn obscuring_aether() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        g.multi_combat = n > 2;
        for _ in 0..2 {
            put(&mut g, 0, "Forest");
        }
        let hydra = hand(&mut g, 0, "Hooded Hydra");
        let bears = hand(&mut g, 0, "Fire Elemental");
        assert!(!can(&g, Action::CastAlternative(hydra)));
        let aether = put(&mut g, 0, "Obscuring Aether");
        assert!(
            can(&g, Action::CastAlternative(hydra)),
            "{{2}} for a face-down spell"
        );
        assert!(!can(&g, Action::Cast(bears)));
        // "Turn this enchantment face down", twice: the second does nothing.
        for _ in 0..2 {
            put(&mut g, 0, "Forest");
        }
        act(&mut g, Action::Activate(aether, 0));
        act(&mut g, Action::Activate(aether, 0));
        settle(&mut g);
        assert!(plain_face_down(&g, aether) && pt(&g, aether) == (2, 2));
        for _ in 0..5 {
            put(&mut g, 0, "Forest");
        }
        assert!(!can_turn_up(&g, aether), "not manifested, and no morph");
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        cast_at(&mut g, 0, "Murder", &[aether]);
        assert_eq!(
            (zone(&g, aether), g.obj(aether).face_down),
            (Zone::Graveyard, false)
        );
    }
}

#[test]
fn primordial_mist() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mist = put(&mut g, 0, "Primordial Mist");
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        to_end_step(&mut g);
        run(&mut g, yes_or_first);
        assert!(plain_face_down(&g, bolt), "manifested");
        assert!(!can(&g, Action::Cast(bolt)));
        until_priority(&mut g, 0);
        act(&mut g, Action::ActivateWith(mist, 0, bolt));
        assert_eq!(
            (zone(&g, bolt), g.obj(bolt).face_down),
            (Zone::Exile, false),
            "a cost"
        );
        settle(&mut g);
        assert!(g.step == Step::End && can(&g, Action::Cast(bolt)), "this turn");
        let mut h = g.clone();
        act(&mut h, Action::Cast(bolt));
        run(&mut h, pick(vec![Target::Player(1)]));
        assert_eq!(life(&h)[1], 37);
        // Not next turn.
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert!(!can(&g, Action::Cast(bolt)));
        // "You may": declined, the card stays where it is.
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        to_end_step(&mut g);
        run(&mut g, no_or_first);
        assert_eq!(zone(&g, bears), Zone::Library);
    }
}

#[test]
fn ixidron_turns_the_others_face_down() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let haruspex = put(&mut g, 0, "Grim Haruspex");
        let angel = put(&mut g, q, "Serra Angel");
        let ring = put(&mut g, q, "Sol Ring");
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        cast_with(&mut g, fodder, first);
        let ix = hand(&mut g, 0, "Ixidron");
        cast_with(&mut g, ix, first);
        for x in [bears, haruspex, angel] {
            assert!(plain_face_down(&g, x) && pt(&g, x) == (2, 2));
        }
        assert!(!g.keywords(angel).has(Keywords::FLYING));
        assert_eq!(face_downs(&g, 0).len() + face_downs(&g, q).len(), 3, "no tokens");
        assert!(!g.obj(ring).face_down && !g.obj(ix).face_down);
        assert_eq!(pt(&g, ix), (3, 3));
        // Everybody saw what they are.
        for viewer in 0..n {
            assert!(g.hidden_face_down(viewer).is_empty());
        }
        // Only a morph cost turns one up.
        assert!(!can_turn_up(&g, bears) && can_turn_up(&g, haruspex));
        act(&mut g, Action::Activate(haruspex, 0));
        settle(&mut g);
        assert!(!g.obj(haruspex).face_down);
        assert_eq!((pt(&g, haruspex), pt(&g, ix)), ((3, 2), (2, 2)));
        // A copy of it does the same as it enters, the first Ixidron included.
        let image = hand(&mut g, 0, "Phantasmal Image");
        cast_with(&mut g, image, choose(vec![Action::Pick(ix)]));
        assert!(plain_face_down(&g, ix) && g.obj(haruspex).face_down);
        assert_eq!(pt(&g, image), (4, 4));
    }
}

/// CR 614.12: "check the characteristics of the permanent as it would exist on the battlefield, taking
/// into account ... continuous effects that already exist and would apply to the permanent." A creature
/// that enters under Dress Down has no "as this enters" ability.
#[test]
fn dress_down_stops_what_happens_as_a_creature_enters() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        cast_at(&mut g, 0, "Dress Down", &[]);
        let dress = named(&g, 0, "Dress Down")[0];
        let nothing = |g: &Game| -> Action { panic!("asked {:?}", g.decision) };
        let mut h = g.clone();
        let ix = hand(&mut h, 0, "Ixidron");
        cast_with(&mut h, ix, nothing);
        assert!(!h.obj(bears).face_down && !h.obj(angel).face_down);

        let archon = hand(&mut g, 0, "Guardian Archon");
        cast_with(&mut g, archon, nothing);
        assert_eq!(zone(&g, archon), Zone::Battlefield);
        // It has its abilities back, but no player was chosen.
        advance(&mut g, |g| {
            g.step == Step::End
                && zone(g, dress) == Zone::Graveyard
                && g.items.is_empty()
                && g.pending == Pending::Priority(0)
        });
        assert!(!g.obj(angel).face_down && g.keywords(angel).has(Keywords::FLYING));
        assert!(!can(&g, Action::Activate(archon, 0)), "nobody to reveal");
    }
}

#[test]
fn dress_down_stops_a_creatures_own_unleash() {
    // With a card of this lane in the game and without: two places ask.
    for (n, bystander) in [
        (2, "Sol Ring"),
        (4, "Sol Ring"),
        (2, "Cyber Conversion"),
        (4, "Cyber Conversion"),
    ] {
        let mut g = multi(n);
        g.add_card(1, cid(bystander), Zone::Exile);
        assert_eq!(g.w4g3.on, bystander == "Cyber Conversion");
        for dressed in [false, true] {
            let mut h = g.clone();
            if dressed {
                cast_at(&mut h, 0, "Dress Down", &[]);
            }
            let imps = hand(&mut h, 0, "Chaos Imps");
            let mut asked = 0;
            cast_with(&mut h, imps, |g: &Game| {
                assert!(matches!(g.decision, Some(Decision::Unleash { .. })));
                asked += 1;
                Action::Yes
            });
            assert_eq!(zone(&h, imps), Zone::Battlefield);
            let want = i32::from(!dressed);
            assert_eq!((asked, h.obj(imps).counters), (want, want), "{bystander} {n}");
        }
    }
}

#[test]
fn ashcloud_phoenix_returns_face_down() {
    for n in [2, 4] {
        let mut g = multi(n);
        let phoenix = put(&mut g, 0, "Ashcloud Phoenix");
        cast_at(&mut g, 0, "Murder", &[phoenix]);
        assert!(plain_face_down(&g, phoenix) && pt(&g, phoenix) == (2, 2));
        assert_eq!(life(&g), vec![40; n]);
        // Face down it has no such ability.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Shock", &[phoenix]);
        assert_eq!(zone(&h, phoenix), Zone::Graveyard);
        act(&mut g, Action::Activate(phoenix, 0)); // its morph cost
        settle(&mut g);
        assert_eq!((g.obj(phoenix).face_down, pt(&g, phoenix)), (false, (4, 1)));
        assert_eq!(life(&g), vec![38; n]);
    }
}

#[test]
fn ugins_mastery() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Ugin's Mastery");
        let elemental = on_top(&mut g, 0, "Fire Elemental");
        cast_at(&mut g, 0, "Grizzly Bears", &[]);
        cast_at(&mut g, 0, "Sol Ring", &[]);
        assert!(face_downs(&g, 0).is_empty(), "not colorless; not a creature");
        cast_at(&mut g, 0, "Ornithopter", &[]);
        assert_eq!(face_downs(&g, 0), [elemental]);
        // CR 708.4: a spell cast face down has no color, whatever its card is.
        let mut h = g.clone();
        let next = on_top(&mut h, 0, "Fire Elemental");
        let haruspex = hand(&mut h, 0, "Grim Haruspex");
        act(&mut h, Action::CastAlternative(haruspex));
        settle(&mut h);
        let mut down = face_downs(&h, 0);
        down.sort_unstable();
        let mut want = vec![elemental, next, haruspex];
        want.sort_unstable();
        assert_eq!(down, want);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        let small = put(&mut g, 0, "Fire Elemental");
        let mut h = g.clone();
        attack(&mut h, &[(small, q)]);
        assert!(h.items.is_empty() && h.triggered.is_empty(), "total power 5");
        attack(&mut g, &[(dreadmaw, q)]);
        let mut h = g.clone();
        run(&mut h, no_or_first);
        assert!(h.obj(elemental).face_down);
        run(&mut g, choose(vec![Action::Pick(elemental)]));
        assert_eq!((g.obj(elemental).face_down, pt(&g, elemental)), (false, (5, 4)));
    }
}

#[test]
fn unexplained_absence_cloaks_for_each_controller() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Sol Ring");
        let angel = put(&mut g, q, "Serra Angel");
        let mine = on_top(&mut g, 0, "Grizzly Bears");
        let theirs = on_top(&mut g, q, "Lightning Bolt");
        let c = hand(&mut g, 0, "Unexplained Absence");
        let mut want = vec![obj(ring), obj(angel)];
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            if let Some(i) = want.iter().position(|&t| l.contains(&Action::Target(t))) {
                return Action::Target(want.remove(i));
            }
            no_or_first(g)
        });
        assert_eq!((zone(&g, ring), zone(&g, angel)), (Zone::Exile, Zone::Exile));
        assert_eq!((face_downs(&g, 0), face_downs(&g, q)), (vec![mine], vec![theirs]));
        assert!(plain_face_down(&g, mine) && pt(&g, theirs) == (2, 2));
        // Cloaked: ward {2}, and turned up for its mana cost if it's a creature card.
        assert!(can_turn_up(&g, mine));
        for pays in [true, false] {
            let mut h = g.clone();
            until_priority(&mut h, q);
            let murder = hand(&mut h, q, "Murder");
            act(&mut h, Action::Cast(murder));
            act(&mut h, Action::Target(obj(mine)));
            let mut asked = 0;
            run(&mut h, |g: &Game| {
                assert!(matches!(g.decision, Some(Decision::PayWard { .. })));
                assert_eq!(g.pending, Pending::Decide(q));
                asked += 1;
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!((asked, zone(&h, mine) == Zone::Graveyard), (1, pays));
            let spent = h.permanents(q).filter(|&x| h.obj(x).tapped).count();
            assert_eq!(spent, if pays { 5 } else { 3 }, "{{2}} more than Murder");
        }
        assert_eq!(g.hidden_face_down(0), [(theirs, FaceDownSlot::Any)]);
        assert_eq!(g.hidden_face_down(q), [(mine, FaceDownSlot::Any)]);
    }
}

// ---- Cybermen ----

#[test]
fn cyber_controller_converts_what_opponents_mill() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ornithopter = put(&mut g, 0, "Ornithopter");
        let bolt = on_top(&mut g, q, "Lightning Bolt");
        let angel = on_top(&mut g, q, "Serra Angel");
        let libraries: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        let c = hand(&mut g, 0, "The Cyber-Controller");
        act(&mut g, Action::CastX(c, 2));
        // CR 107.3m: "the value of X for that ability is the same as the value of X for that spell,
        // although the value of X for that permanent is 0." It dies with its trigger on the stack.
        let mut h = g.clone();
        while h.obj(c).zone == Zone::Stack {
            act(&mut h, Action::PassPriority);
        }
        until_priority(&mut h, 0);
        let murder = hand(&mut h, 0, "Murder");
        act(&mut h, Action::Cast(murder));
        run(&mut h, pick(vec![obj(c)]));
        assert_eq!(zone(&h, c), Zone::Graveyard);
        assert!(cyberman(&h, angel) && pt(&h, angel) == (2, 2));

        settle(&mut g);
        for p in 0..n {
            let milled = if p == 0 { 0 } else { 2 };
            assert_eq!(libraries[p] - g.players[p].library.len(), milled);
        }
        assert_eq!((zone(&g, bolt), g.obj(angel).controller), (Zone::Graveyard, 0));
        assert!(cyberman(&g, angel) && !g.keywords(angel).has(Keywords::FLYING));
        assert_eq!(
            (pt(&g, angel), pt(&g, ornithopter), pt(&g, c)),
            ((3, 3), (1, 3), (3, 3))
        );
        assert!(!can_turn_up(&g, angel), "not manifested");
        assert!(g.hidden_face_down(q).is_empty(), "everybody saw it milled");
        // It goes to its owner's graveyard, face up.
        cast_at(&mut g, 0, "Lightning Bolt", &[angel]);
        assert!(g.players[q].graveyard.contains(&angel) && !g.obj(angel).face_down);
    }
}

#[test]
fn cyber_conversion() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let angel = put(&mut g, q, "Serra Angel");
        let haruspex = put(&mut g, 0, "Grim Haruspex");
        cast_at(&mut g, 0, "Cyber Conversion", &[angel]);
        assert!(cyberman(&g, angel) && pt(&g, angel) == (2, 2));
        assert!(!g.keywords(angel).has(Keywords::FLYING));
        assert_eq!(g.obj(angel).controller, q);
        // CR 702.37e: "you may turn a face-down permanent you control with a morph ability face up."
        cast_at(&mut g, 0, "Cyber Conversion", &[haruspex]);
        let mut h = g.clone();
        act(&mut h, Action::Activate(haruspex, 0));
        settle(&mut h);
        assert_eq!(
            (h.obj(haruspex).face_down, h.types_of(haruspex).artifact),
            (false, false)
        );
        // Turned face down again some other way, it's no Cyberman.
        cast_at(&mut h, 0, "Ixidron", &[]);
        assert!(plain_face_down(&h, haruspex) && cyberman(&h, angel));
        // It's an artifact.
        cast_at(&mut g, 0, "Naturalize", &[angel]);
        assert_eq!(
            (zone(&g, angel), g.obj(angel).face_down),
            (Zone::Graveyard, false)
        );
    }
}

#[test]
fn cyber_conversion_leaves_effects_and_abilities_on_the_stack() {
    let mut g = multi(2);
    // Effects made it a 3/2 Human Faerie Rogue with double strike: those go on applying.
    let kellan = put(&mut g, 0, "Kellan, Planar Trailblazer");
    for k in 0..2 {
        act(&mut g, Action::Activate(kellan, k));
        settle(&mut g);
    }
    assert_eq!(pt(&g, kellan), (3, 2));
    cast_at(&mut g, 0, "Cyber Conversion", &[kellan]);
    assert!(g.obj(kellan).face_down && g.types_of(kellan).artifact);
    assert_eq!(pt(&g, kellan), (3, 2));
    assert!(g.has_subtype(kellan, "Rogue") && g.keywords(kellan).has(Keywords::DOUBLE_STRIKE));
    // A trigger already on the stack still resolves.
    let wall = hand(&mut g, 0, "Wall of Omens");
    act(&mut g, Action::Cast(wall));
    while g.obj(wall).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    until_priority(&mut g, 0);
    assert!(!g.items.is_empty());
    let c = hand(&mut g, 0, "Cyber Conversion");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(wall)]));
    assert!(cyberman(&g, wall));
    assert_eq!(g.players[0].hand.len(), cards, "cast one, drew one");
}

#[test]
fn a_card_with_two_faces_cant_be_turned_face_down() {
    // CR 712.13: "Double-faced permanents can't be turned face down. If a spell or ability tries to turn
    // a double-faced permanent face down, nothing happens".
    let mut g = multi(2);
    let it = put(&mut g, 1, "Kytheon, Hero of Akros");
    cast_at(&mut g, 0, "Cyber Conversion", &[it]);
    assert!(!g.obj(it).face_down && !g.types_of(it).artifact);
    assert_eq!(pt(&g, it), (2, 1));
    // CR 708.2b: "A face-down permanent can't be turned face down. If a spell or ability attempts to turn
    // a face-down permanent face down, nothing happens".
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, 0, "Ixidron", &[]);
    cast_at(&mut g, 0, "Cyber Conversion", &[bears]);
    assert!(plain_face_down(&g, bears));
}

#[test]
fn kellan_keeps_the_trigger_he_gained() {
    // CR 611.2a: "If no duration is stated, it lasts until the end of the game." What the effect gave him
    // stays; his own text is gone.
    for n in [2, 4] {
        let q = far(n);
        for (name, detective) in [
            ("Cyber Conversion", true),
            ("Cyber Conversion", false),
            ("Ixidron", true),
        ] {
            let mut g = multi(n);
            let kellan = put(&mut g, 0, "Kellan, Planar Trailblazer");
            if detective {
                act(&mut g, Action::Activate(kellan, 0));
                settle(&mut g);
            }
            let at: &[ObjId] = if name == "Ixidron" { &[] } else { &[kellan] };
            cast_at(&mut g, 0, name, at);
            assert!(g.obj(kellan).face_down);
            assert_eq!(g.types_of(kellan).artifact, name == "Cyber Conversion");
            assert_eq!(pt(&g, kellan), (2, 2));
            assert_eq!(g.has_subtype(kellan, "Detective"), detective);
            assert!(usable(&g, kellan).is_empty(), "his own abilities are gone");
            let bolt = on_top(&mut g, 0, "Lightning Bolt");
            attack(&mut g, &[(kellan, q)]);
            finish_combat(&mut g);
            assert_eq!(life(&g)[q], 38);
            let there = if detective { Zone::Exile } else { Zone::Library };
            assert_eq!(zone(&g, bolt), there, "{name}, a Detective: {detective}");
            assert_eq!(can(&g, Action::Cast(bolt)), detective);
        }
    }
}

#[test]
fn a_copy_turned_face_down_isnt_the_copy() {
    let mut g = multi(2);
    let angel = put(&mut g, 1, "Serra Angel");
    let sakashima = hand(&mut g, 0, "Sakashima the Impostor");
    cast_with(&mut g, sakashima, choose(vec![Action::Pick(angel)]));
    assert_eq!(pt(&g, sakashima), (4, 4));
    assert!(g.types_of(sakashima).legendary);
    cast_at(&mut g, 0, "Cyber Conversion", &[sakashima]);
    assert!(cyberman(&g, sakashima) && pt(&g, sakashima) == (2, 2));
}

#[test]
fn cybership_takes_two_cards_nobody_has_seen() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ship = put(&mut g, 0, "Cybership");
        let crew = put(&mut g, 0, "Fire Elemental");
        let bolt = on_top(&mut g, q, "Lightning Bolt");
        let assassin = on_top(&mut g, q, "Silumgar Assassin");
        act(&mut g, Action::ActivateWith(ship, 0, crew));
        settle(&mut g);
        attack(&mut g, &[(ship, q)]);
        finish_combat(&mut g);
        assert_eq!(life(&g)[q], 32);
        assert_eq!(face_downs(&g, 0).len(), 2);
        for x in [bolt, assassin] {
            assert!(cyberman(&g, x) && g.obj(x).controller == 0);
        }
        assert!(can_turn_up(&g, assassin) && !can_turn_up(&g, bolt));
        // Its controller may look; the others know nothing, not even that one has morph.
        assert!(g.hidden_face_down(0).is_empty());
        for viewer in 1..n {
            let mut slots = g.hidden_face_down(viewer);
            slots.sort_by_key(|s| s.0 .0);
            assert_eq!(slots, [(bolt, FaceDownSlot::Any), (assassin, FaceDownSlot::Any)]);
        }
    }
}

#[test]
fn death_in_heaven() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let angel = graveyard(&mut g, q, "Serra Angel");
        let bolt = graveyard(&mut g, q, "Lightning Bolt");
        let saga = hand(&mut g, 0, "Death in Heaven");
        let library = g.players[q].library.len();
        cast_with(&mut g, saga, choose(vec![Action::Target(Target::Player(q))]));
        assert_eq!(library - g.players[q].library.len(), 2);
        assert!(g.players[q].graveyard.is_empty());
        assert_eq!((zone(&g, angel), zone(&g, bolt)), (Zone::Exile, Zone::Exile));
        // A creature card exiled some other way isn't one of them.
        let other = g.add_card(q, cid("Grizzly Bears"), Zone::Exile);
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(zone(&g, angel), Zone::Exile);
        turn_of(&mut g, next + n as u32, 0);
        assert!(cyberman(&g, angel) && g.obj(angel).controller == 0);
        assert_eq!((zone(&g, bolt), zone(&g, other)), (Zone::Exile, Zone::Exile));
        assert_eq!(
            (face_downs(&g, 0), zone(&g, saga)),
            (vec![angel], Zone::Graveyard)
        );
    }
}

#[test]
fn missy_converts_the_dead_and_offers_a_choice() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let missy = put(&mut g, 0, "Missy");
        let bears = put(&mut g, q, "Grizzly Bears");
        let ornithopter = put(&mut g, q, "Ornithopter");
        let mine = put(&mut g, 0, "Ornithopter");
        cast_at(&mut g, 0, "Lightning Bolt", &[bears]);
        assert!(cyberman(&g, bears) && g.obj(bears).tapped && g.obj(bears).controller == 0);
        cast_at(&mut g, 0, "Lightning Bolt", &[ornithopter]);
        assert_eq!(zone(&g, ornithopter), Zone::Graveyard, "an artifact");
        // A Cyberman is one too.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Lightning Bolt", &[bears]);
        assert_eq!(zone(&h, bears), Zone::Graveyard);
        // Nor does it return itself.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Murder", &[missy]);
        assert_eq!(zone(&h, missy), Zone::Graveyard);
        // CR 701.55d: "the entire process described in rule 701.55a is performed for each of those
        // players one at a time in APNAP order."
        // Seat 1 takes 1 damage from each of two artifact creatures, the others let you draw.
        let cards = g.players[0].hand.len();
        to_end_step(&mut g);
        let mut asked = 0;
        run(&mut g, |g: &Game| {
            assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
            asked += 1;
            if asked == 1 {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, n - 1);
        let mut want = vec![40; n];
        want[1] -= 2;
        assert_eq!((life(&g), g.players[0].hand.len()), (want, cards + n - 2));
        assert_eq!(zone(&g, mine), Zone::Battlefield);
    }
}

// ---- Without these cards ----

/// Plays older face-down cards and writes down every offer and result; `bystander` sits in exile.
fn older_cards(bystander: &str) -> (bool, Vec<String>) {
    let mut g = multi(2);
    g.add_card(1, cid(bystander), Zone::Exile);
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let board: Vec<_> = g
            .permanents(0)
            .filter(|&x| !g.types_of(x).land)
            .map(|x| (x, g.def_of(x).name.clone(), pt(g, x), g.obj(x).face_down))
            .collect();
        log.push(format!(
            "{:?} {:?} {board:?} {:?} {:?} {:?}",
            g.pending,
            g.legal_actions(),
            life(g),
            g.hidden_face_down(1),
            g.items
        ));
    };
    for name in ["Rattleclaw Mystic", "Grim Haruspex", "Silumgar Assassin"] {
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::CastAlternative(c));
        settle(&mut g);
        note(&g);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        note(&g);
        let next = g.turn + 2;
        turn_of(&mut g, next, 0);
    }
    put(&mut g, 0, "Scroll of Fate");
    put(&mut g, 0, "Zimone, Mystery Unraveler");
    for name in ["Hunted Bonebrute", "Savannah Lions", "Lightning Bolt"] {
        let c = on_top(&mut g, 0, name);
        let land = hand(&mut g, 0, "Plains");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, choose(vec![Action::Pick(c)]));
        note(&g);
        let attackers: Vec<(ObjId, usize)> = g
            .creatures(0)
            .filter(|&x| g.obj(x).since_turn != g.turn && !g.obj(x).tapped)
            .map(|x| (x, 1))
            .take(1)
            .collect();
        attack(&mut g, &attackers);
        note(&g);
        let next = g.turn + 2;
        turn_of(&mut g, next, 0);
    }
    (g.w4g3.on, log)
}

#[test]
fn games_without_these_cards_are_unchanged() {
    let (off, before) = older_cards("Sol Ring");
    let (on, after) = older_cards("Cyber Conversion");
    assert!(!off && on, "the hooks run only with a card of this lane");
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a, b);
    }
}

// ---- Protection from a new quality ----

fn shock_a_player(g: &mut Game) {
    let c = hand(g, 0, "Shock");
    cast_with(g, c, pick(vec![Target::Player(1)]));
}

/// `c` is `p`'s Ring-bearer.
fn names_the_bearer(g: &mut Game, p: usize, c: ObjId) {
    g.ring_bearer[p] = Some((c, g.obj(c).zcc));
}

#[test]
fn lord_of_the_nazgul() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let lord = put(&mut g, 0, "Lord of the Nazgûl");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Street Wraith");
        let fanatic = put(&mut g, q, "Mogg Fanatic");
        shock_a_player(&mut g);
        let wraith = tokens(&g, 0, "Wraith")[0];
        assert_eq!(pt(&g, wraith), (3, 3));
        assert!(g.keywords(wraith).has(Keywords::MENACE));
        assert_eq!(g.colors_of(wraith), [false, false, true, false, false]);
        cast_at(&mut g, 0, "Ornithopter", &[]);
        assert_eq!(tokens(&g, 0, "Wraith").len(), 1, "not an instant or sorcery");
        // The Fanatic's ability can target your Wraiths until it's a Ring-bearer.
        until_priority(&mut g, q);
        let options = |g: &Game| {
            let mut h = g.clone();
            act(&mut h, Action::Activate(fanatic, 0));
            object_targets(&h)
        };
        let l = options(&g);
        assert!(l.contains(&wraith) && l.contains(&lord));
        names_the_bearer(&mut g, q, fanatic);
        let l = options(&g);
        assert!(!l.contains(&wraith) && !l.contains(&lord));
        assert!(
            l.contains(&bears) && l.contains(&theirs),
            "only Wraiths you control"
        );
        // Without the Lord there's no protection.
        cast_at(&mut g, q, "Murder", &[lord]);
        until_priority(&mut g, q);
        assert!(options(&g).contains(&wraith));
    }
}

#[test]
fn nine_wraiths_are_nine_nines() {
    for n in [2, 4] {
        let mut g = multi(n);
        let lord = put(&mut g, 0, "Lord of the Nazgûl");
        let theirs = put(&mut g, 1, "Street Wraith");
        let nazgul: Vec<ObjId> = (0..6).map(|_| put(&mut g, 0, "Nazgûl")).collect();
        let size = pt(&g, nazgul[0]);
        shock_a_player(&mut g);
        assert_eq!(pt(&g, nazgul[0]), size, "eight");
        shock_a_player(&mut g);
        let wraiths = tokens(&g, 0, "Wraith");
        assert_eq!(wraiths.len(), 2);
        for &x in nazgul.iter().chain(&wraiths).chain([&lord]) {
            assert_eq!(pt(&g, x), (9, 9));
        }
        assert_eq!(pt(&g, theirs), (3, 4));
        // One that comes later isn't.
        let late = put(&mut g, 0, "Nazgûl");
        assert_eq!(pt(&g, late), size);
        let next = g.turn + 1;
        turn_of(&mut g, next, 1);
        assert_eq!((pt(&g, lord), pt(&g, wraiths[0])), ((4, 3), (3, 3)));
    }
}

#[test]
fn guardian_archon_names_an_opponent_secretly() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Sol Ring");
        let fanatic = put(&mut g, q, "Mogg Fanatic");
        let other = put(&mut g, n - 1, "Mogg Fanatic");
        let archon = hand(&mut g, 0, "Guardian Archon");
        let mut asked = 0;
        cast_with(&mut g, archon, |g: &Game| {
            assert_eq!(g.pending, Pending::Decide(0));
            asked += 1;
            Action::ChoosePlayer(q)
        });
        assert_eq!(asked, usize::from(n > 2), "one opponent is no choice");
        let mut events = act(&mut g, Action::Activate(archon, 0));
        assert!(object_targets(&g).iter().all(|&x| g.obj(x).controller == 0));
        events.extend(act(&mut g, Action::Target(obj(ring))));
        let told = events
            .iter()
            .any(|e| matches!(e, bolt_core::Event::SecretChoiceRevealed { source, player: 0, .. } if *source == archon));
        assert!(told, "revealed as a cost");
        settle(&mut g);
        assert!(!can(&g, Action::Activate(archon, 0)), "only once");
        // CR 702.16k: "Such a permanent or player can't be targeted by spells or abilities the specified
        // player controls".
        // Nothing that player controls can target you or the Ring; other players' things can.
        let targets = |g: &Game, p: usize, c: ObjId| {
            let mut h = g.clone();
            until_priority(&mut h, p);
            act(&mut h, Action::Activate(c, 0));
            h.legal_actions()
        };
        let you = Action::Target(Target::Player(0));
        assert!(!targets(&g, q, fanatic).contains(&you));
        assert!(targets(&g, q, fanatic).contains(&Action::Target(obj(archon))));
        if n > 2 {
            assert!(targets(&g, n - 1, other).contains(&you));
        }
        until_priority(&mut g, q);
        let naturalize = hand(&mut g, q, "Naturalize");
        assert!(
            !can(&g, Action::Cast(naturalize)),
            "the Ring is the only artifact"
        );
        // Until end of turn.
        let next = g.turn + 1;
        turn_of(&mut g, next, 1);
        assert!(targets(&g, q, fanatic).contains(&you));
    }
}

/// Seat 0 casts Guardian Archon, chooses `q`, and gives itself and `guarded` protection from `q`.
fn guard_from(g: &mut Game, q: usize, guarded: ObjId) {
    let archon = hand(g, 0, "Guardian Archon");
    cast_with(g, archon, |_| Action::ChoosePlayer(q));
    act(g, Action::Activate(archon, 0));
    act(g, Action::Target(obj(guarded)));
    settle(g);
}

/// CR 702.16k: "can't be enchanted by Auras that player controls", and damage from what they control is
/// prevented, with a target or without.
#[test]
fn guardian_archon_stops_damage_and_auras_of_the_chosen_player() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let elves = put(&mut g, 0, "Llanowar Elves");
        // "{T}: This creature deals 1 damage to each opponent."
        let crews: Vec<(usize, ObjId)> = (1..n).map(|p| (p, put(&mut g, p, "Lobber Crew"))).collect();
        let curses: Vec<(usize, ObjId)> = (1..n)
            .map(|p| {
                let c = put(&mut g, p, "Curse of Opulence");
                g.objects[c.0 as usize].enchanted_player = Some(0);
                (p, c)
            })
            .collect();
        let hit = |g: &Game, p: usize, crew: ObjId| {
            let mut h = g.clone();
            until_priority(&mut h, p);
            act(&mut h, Action::Activate(crew, 0));
            settle(&mut h);
            life(g)[0] - life(&h)[0]
        };
        for &(p, crew) in &crews {
            assert_eq!(hit(&g, p, crew), 1, "seat {p} of {n}, before");
        }
        assert!(curses.iter().all(|&(_, c)| zone(&g, c) == Zone::Battlefield));
        guard_from(&mut g, q, elves);
        for &(p, crew) in &crews {
            assert_eq!(hit(&g, p, crew), i32::from(p != q), "seat {p} of {n}");
        }
        for &(p, c) in &curses {
            let want = if p == q {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(zone(&g, c), want, "seat {p} of {n}");
        }
    }
}

/// CR 702.16k: "All damage that would be dealt to such a permanent or player by sources controlled by
/// the specified player or owned by that player but not controlled by another player is prevented." A
/// source that has left the battlefield is judged as it last existed there (CR 608.2h).
#[test]
fn guardian_archon_asks_who_controlled_a_source_that_left() {
    for n in [2, 4] {
        let q = far(n);
        let w = if n == 2 { 0 } else { 3 }; // neither q nor, with four players, you
        let mut g = multi(n);
        let elves = put(&mut g, 0, "Llanowar Elves");
        // "When this creature dies, it deals 1 damage to each creature and each player."
        let theirs = put(&mut g, w, "Plague Spitter");
        let owned = put(&mut g, q, "Plague Spitter");
        g.objects[theirs.0 as usize].controller = q;
        g.objects[owned.0 as usize].controller = w;
        guard_from(&mut g, q, elves);
        // q controlled it as it died, and w owns it.
        let mut h = g.clone();
        cast_at(&mut h, 0, "Murder", &[theirs]);
        assert_eq!(zone(&h, theirs), Zone::Graveyard);
        assert_eq!((life(&h)[0], life(&h)[1]), (40, 39));
        assert_eq!(zone(&h, elves), Zone::Battlefield);
        // q owns it, and w controlled it.
        cast_at(&mut g, 0, "Murder", &[owned]);
        assert_eq!(zone(&g, owned), Zone::Graveyard);
        assert_eq!((life(&g)[0], life(&g)[1]), (39, 39));
        assert_eq!(zone(&g, elves), Zone::Graveyard);
    }
}

/// CR 702.16k: "can't be targeted by spells or abilities the specified player controls".
#[test]
fn guardian_archon_asks_who_controls_a_dead_creatures_trigger() {
    for n in [2, 4] {
        let q = far(n);
        let w = if n == 2 { 0 } else { 3 };
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        // "When this creature dies, it deals 1 damage to any target."
        let theirs = put(&mut g, w, "Munitions Enthusiast");
        let owned = put(&mut g, q, "Munitions Enthusiast");
        g.objects[theirs.0 as usize].controller = q;
        g.objects[owned.0 as usize].controller = w;
        guard_from(&mut g, q, bears);
        for (x, chooser) in [(theirs, q), (owned, w)] {
            let mut h = g.clone();
            let murder = hand(&mut h, 0, "Murder");
            act(&mut h, Action::Cast(murder));
            act(&mut h, Action::Target(obj(x)));
            while h.pending != Pending::ChooseTarget(chooser) {
                act(&mut h, Action::PassPriority);
            }
            for t in [obj(bears), Target::Player(0)] {
                assert_eq!(
                    can(&h, Action::Target(t)),
                    chooser == w,
                    "seat {chooser} of {n}: {t:?}"
                );
            }
        }
    }
}

#[test]
fn guardian_archon_chooses_however_it_enters() {
    let mut g = multi(4);
    let archon = put(&mut g, 0, "Guardian Archon");
    let c = hand(&mut g, 0, "Cloudshift");
    let mut asked = 0;
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::ChoosePlayer(3)) {
            asked += 1;
            return Action::ChoosePlayer(3);
        }
        let it = Action::Target(obj(archon));
        if l.contains(&it) {
            it
        } else {
            l[0]
        }
    });
    assert!(asked >= 1);
    assert!(can(&g, Action::Activate(archon, 0)), "a new object");
}

/// Equips `at`, naming the color `c` (WUBRG) when asked; how often it was asked.
fn equip_naming(g: &mut Game, blade: ObjId, at: ObjId, c: u8) -> usize {
    let k = usable(g, blade)[0];
    act(g, Action::Activate(blade, k));
    let mut asked = 0;
    run(g, |g: &Game| {
        if matches!(g.decision, Some(Decision::ChooseColor { .. })) {
            asked += 1;
            return Action::Mode(c);
        }
        Action::Target(obj(at))
    });
    asked
}

#[test]
fn sanctuary_blade_asks_for_a_color_each_time() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let blade = put(&mut g, 0, "Sanctuary Blade");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let elemental = put(&mut g, 0, "Fire Elemental");
        assert_eq!(equip_naming(&mut g, blade, bears, 2), 1);
        assert_eq!(
            (pt(&g, bears), g.protection(bears)),
            ((4, 2), [false, false, true, false, false])
        );
        until_priority(&mut g, q);
        let murder = hand(&mut g, q, "Murder");
        let mut h = g.clone();
        act(&mut h, Action::Cast(murder));
        let l = object_targets(&h);
        assert!(!l.contains(&bears) && l.contains(&elemental));
        // Moved: the color is chosen again, and the first creature has nothing.
        until_priority(&mut g, 0);
        assert_eq!(equip_naming(&mut g, blade, elemental, 3), 1);
        assert_eq!(g.protection(elemental), [false, false, false, true, false]);
        assert_eq!((g.protection(bears), pt(&g, bears)), ([false; 5], (2, 2)));
        // CR 701.3b: "If an effect tries to attach an Aura, Equipment, or Fortification to the object or
        // player it's already attached to, the effect does nothing."
        assert_eq!(equip_naming(&mut g, blade, elemental, 0), 0);
        assert_eq!(g.protection(elemental), [false, false, false, true, false]);
    }
}

// ---- Keywords from cards in graveyards or exile ----

#[test]
fn cairn_wanderer_reads_every_graveyard() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let it = put(&mut g, 0, "Cairn Wanderer");
        assert!(g.has_subtype(it, "Dog") && g.has_subtype(it, "Wraith"));
        assert_eq!(g.keywords(it), Keywords::NONE);
        graveyard(&mut g, 0, "Ornithopter");
        graveyard(&mut g, 0, "Sheoldred, Whispering One");
        graveyard(&mut g, 0, "Darksteel Colossus"); // indestructible isn't on the list
        let want = Keywords::FLYING.with(Keywords::SWAMPWALK).with(Keywords::TRAMPLE);
        assert_eq!(g.keywords(it), want);
        assert_eq!(g.protection(it), [false; 5]);
        graveyard(&mut g, q, "Akroma, Angel of Wrath");
        for k in [Keywords::FIRST_STRIKE, Keywords::VIGILANCE, Keywords::HASTE] {
            assert!(g.keywords(it).has(k));
        }
        assert_eq!(g.protection(it), [false, false, true, true, false]);
        until_priority(&mut g, q);
        let fanatic = put(&mut g, q, "Mogg Fanatic");
        let mystic = put(&mut g, 0, "Grizzly Bears");
        let mut h = g.clone();
        act(&mut h, Action::Activate(fanatic, 0));
        let l = object_targets(&h);
        assert!(!l.contains(&it) && l.contains(&mystic), "a red source");
        // Another creature takes nothing.
        assert!(!g.keywords(mystic).has(Keywords::FLYING));
    }
}

#[test]
fn cairn_wanderer_takes_protection_from_everything() {
    let mut g = multi(2);
    let it = put(&mut g, 0, "Cairn Wanderer");
    let blade = put(&mut g, 0, "Bonesplitter");
    let k = usable(&g, blade)[0];
    act(&mut g, Action::Activate(blade, k));
    run(&mut g, pick(vec![obj(it)]));
    assert_eq!(pt(&g, it), (6, 4));
    graveyard(&mut g, 1, "Progenitus");
    act(&mut g, Action::PassPriority);
    until_priority(&mut g, 0);
    // CR 702.16d: "Such Equipment or Fortifications become unattached from that permanent as a
    // state-based action, but remain on the battlefield."
    assert_eq!((pt(&g, it), zone(&g, blade)), ((4, 4), Zone::Battlefield));
}

/// Casts `name` from hand with as much delve as possible, exiling the cards in `want` first.
fn cast_delving(g: &mut Game, name: &str, want: &[ObjId]) -> ObjId {
    let c = hand(g, 0, name);
    let n = want.len() as u8;
    let mut picks: Vec<Action> = want.iter().map(|&x| Action::Pick(x)).collect();
    cast_with(g, c, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::ChooseDelve { .. })) {
            return Action::Amount(n);
        }
        if let Some(i) = picks.iter().position(|a| l.contains(a)) {
            return picks.remove(i);
        }
        yes_or_first(g)
    });
    assert_eq!(zone(g, c), Zone::Battlefield, "{name}");
    for &x in want {
        assert_eq!(zone(g, x), Zone::Exile);
    }
    c
}

#[test]
fn soulflayer_keeps_the_keywords_it_delved() {
    for n in [2, 4] {
        let mut g = multi(n);
        let akroma = graveyard(&mut g, 0, "Akroma, Angel of Wrath");
        let colossus = graveyard(&mut g, 0, "Darksteel Colossus");
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let bird = graveyard(&mut g, 0, "Goldhound"); // menace isn't on the list
        let left = graveyard(&mut g, 0, "Dross Harvester");
        let it = cast_delving(&mut g, "Soulflayer", &[akroma, colossus, bolt, bird]);
        let want = [
            Keywords::FLYING,
            Keywords::FIRST_STRIKE,
            Keywords::VIGILANCE,
            Keywords::TRAMPLE,
            Keywords::HASTE,
            Keywords::INDESTRUCTIBLE,
        ];
        let want = want.iter().fold(Keywords::NONE, |k, &w| k.with(w));
        assert_eq!(g.keywords(it), want);
        assert_eq!((g.protection(it), zone(&g, left)), ([false; 5], Zone::Graveyard));
        // Another Soulflayer has nothing of it, and neither has this one as a new object.
        let other = put(&mut g, 0, "Soulflayer");
        assert_eq!(g.keywords(other), Keywords::NONE);
        cast_at(&mut g, 0, "Cloudshift", &[it]);
        assert_eq!(
            (zone(&g, it), g.keywords(it)),
            (Zone::Battlefield, Keywords::NONE)
        );
    }
}

#[test]
fn ethereal_forager_returns_what_it_delved() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        let shock = graveyard(&mut g, 0, "Shock");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let opt = g.add_card(0, cid("Opt"), Zone::Exile);
        let it = cast_delving(&mut g, "Ethereal Forager", &[bolt, shock, bears]);
        let next = g.turn + n as u32;
        turn_of(&mut g, next, 0);
        attack(&mut g, &[(it, q)]);
        let mut offered = Vec::new();
        run(&mut g, |g: &Game| {
            offered = g.legal_actions();
            Action::Pick(shock)
        });
        assert!(offered.contains(&Action::Pick(bolt)) && offered.contains(&Action::No));
        assert!(!offered.contains(&Action::Pick(bears)) && !offered.contains(&Action::Pick(opt)));
        assert_eq!((zone(&g, shock), zone(&g, bolt)), (Zone::Hand, Zone::Exile));
        // One that was put onto the battlefield has nothing to return, and doesn't ask.
        let other = put(&mut g, 0, "Ethereal Forager");
        turn_of(&mut g, next + n as u32, 0);
        attack(&mut g, &[(other, q)]);
        run(&mut g, |g: &Game| panic!("asked {:?}", g.decision));
    }
}

#[test]
fn tesak_gives_dogs_unleash() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        // CR 702.98a: "You may have this permanent enter with an additional +1/+1 counter on it" and
        // "This permanent can't block as long as it has a +1/+1 counter on it."
        let c = hand(&mut g, 0, "Tesak, Judith's Hellhound");
        let mut asked = 0;
        cast_with(&mut g, c, |g: &Game| {
            assert!(matches!(g.decision, Some(Decision::Unleash { .. })));
            asked += 1;
            Action::Yes
        });
        assert_eq!((asked, g.obj(c).counters, pt(&g, c)), (1, 1, (4, 4)));
        let k = g.keywords(c);
        assert!(k.has(Keywords::HASTE) && k.has(Keywords::CANT_BLOCK));
        assert_eq!(g.keywords(bears), Keywords::NONE);
        // Another Dog, with the counter or without; not a Bear.
        for (answer, counters) in [(Action::Yes, 1), (Action::No, 0)] {
            let mut h = g.clone();
            let dog = hand(&mut h, 0, "Loyal Warhound");
            cast_with(&mut h, dog, choose(vec![answer]));
            assert_eq!(h.obj(dog).counters, counters);
            let k = h.keywords(dog);
            assert_eq!(k.has(Keywords::HASTE), counters > 0);
            assert_eq!(k.has(Keywords::CANT_BLOCK), counters > 0);
        }
        // It has haste; {R} for each attacking creature.
        attack(&mut g, &[(c, q), (bears, 1)]);
        settle(&mut g);
        let pool = &g.players[0].pool;
        assert_eq!(pool.len(), 2);
        assert!(pool
            .iter()
            .all(|m| m.colors == [false, false, false, true, false]));
    }
}

#[test]
fn unleash_is_asked_however_a_dog_enters() {
    let mut g = multi(2);
    put(&mut g, 0, "Tesak, Judith's Hellhound");
    let dog = put(&mut g, 0, "Loyal Warhound");
    let c = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let it = Action::Target(obj(dog));
        if l.contains(&it) {
            it
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!((zone(&g, dog), g.obj(dog).counters), (Zone::Battlefield, 1));
}

// ---- A planeswalker that becomes a creature ----

#[test]
fn kytheon_becomes_gideon() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let it = put(&mut g, 0, "Kytheon, Hero of Akros");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Fire Elemental");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, q, "Fire Elemental");
        // Two others have to attack with him.
        let mut h = g.clone();
        attack(&mut h, &[(it, q), (a, q)]);
        finish_combat(&mut h);
        assert!(h.types_of(it).creature && !h.obj(it).transformed);
        let mut h = g.clone();
        let c = put(&mut h, 0, "Grizzly Bears");
        attack(&mut h, &[(c, q), (a, q), (b, q)]);
        finish_combat(&mut h);
        assert!(!h.obj(it).transformed, "he didn't attack");
        // CR 511.2: "Abilities that trigger "at end of combat" trigger as the end of combat step begins."

        attack(&mut g, &[(it, q), (a, 1), (b, q)]);
        finish_combat(&mut g);
        let t = g.types_of(it);
        assert!(t.planeswalker && !t.creature && g.obj(it).transformed);
        assert_eq!((zone(&g, it), g.obj(it).loyalty), (Zone::Battlefield, 3));
        // +2: that creature attacks Gideon on its controller's next turn; the other needn't.
        act(&mut g, Action::Loyalty(it, 0));
        assert!(can(&g, Action::No), "up to one");
        run(&mut g, pick(vec![obj(theirs)]));
        assert_eq!(g.obj(it).loyalty, 5);
        let turn = g.turn + q as u32;
        turn_of(&mut g, turn, q);
        to_attackers(&mut g);
        let l = g.legal_actions();
        assert!(l.contains(&Action::AttackPlaneswalker(theirs, it)) && !l.contains(&Action::FinishAttacks));
        assert!(!l.contains(&Action::Attack(theirs)) && !l.contains(&Action::AttackPlayer(theirs, 0)));
        act(&mut g, Action::AttackPlaneswalker(theirs, it));
        assert!(can(&g, Action::FinishAttacks));
        act(&mut g, Action::FinishAttacks);
        // +1 next turn: indestructible until your next turn, and untapped.
        let next = turn + (n - q) as u32;
        turn_of(&mut g, next, 0);
        assert_eq!(g.obj(it).loyalty, 3);
        g.objects[a.0 as usize].tapped = true;
        act(&mut g, Action::Loyalty(it, 1));
        run(&mut g, pick(vec![obj(a)]));
        assert_eq!((g.obj(it).loyalty, g.obj(a).tapped), (4, false));
        let hard = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::INDESTRUCTIBLE);
        turn_of(&mut g, next + 1, 1);
        assert!(hard(&g, a));
        turn_of(&mut g, next + n as u32, 0);
        assert!(!hard(&g, a));
        // 0: a 4/4 with indestructible that attacks, and takes no damage.
        act(&mut g, Action::Loyalty(it, 2));
        settle(&mut g);
        let t = g.types_of(it);
        assert!(t.planeswalker && t.creature && hard(&g, it));
        assert_eq!(pt(&g, it), (4, 4));
        assert!(g.has_subtype(it, "Human") && g.has_subtype(it, "Soldier"));
        attack_blocked(&mut g, it, q, mine);
        finish_combat(&mut g);
        assert_eq!((zone(&g, mine), g.obj(it).loyalty), (Zone::Graveyard, 4));
        turn_of(&mut g, next + n as u32 + 1, 1);
        assert!(!g.types_of(it).creature);
    }
}

#[test]
fn kytheon_forgets_the_attackers_of_a_combat_that_was_cut_short() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let it = put(&mut g, 0, "Kytheon, Hero of Akros");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Fire Elemental");
        put(&mut g, 1, "Grizzly Bears"); // seat 1 could attack, and doesn't
        let three = [(it, q), (a, 1), (b, q)];
        attack(&mut g, &three);
        until_priority(&mut g, 0);
        cast_at(&mut g, 0, "Time Stop", &[]);
        assert!(!g.obj(it).transformed, "no end of combat step");
        // The next combat has no attackers.
        let turn = g.turn.max(4);
        advance(&mut g, |g| {
            assert!(g.turn <= turn);
            (g.turn, g.active, g.step) == (turn, 1, Step::Main2) && g.pending == Pending::Priority(1)
        });
        assert!(!g.obj(it).transformed && g.types_of(it).creature);
        // They count again when they attack again.
        turn_of(&mut g, 3 + n as u32, 0);
        attack(&mut g, &three);
        finish_combat(&mut g);
        assert!(g.obj(it).transformed);
    }
}

#[test]
fn kytheon_gains_indestructible() {
    let mut g = multi(4);
    let it = put(&mut g, 0, "Kytheon, Hero of Akros");
    act(&mut g, Action::Activate(it, 0));
    settle(&mut g);
    cast_at(&mut g, 0, "Murder", &[it]);
    assert_eq!(zone(&g, it), Zone::Battlefield);
}
