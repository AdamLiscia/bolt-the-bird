//! Cards push 3, Standard lane S23. Scripts in src/scripts/w3_s23.rs. Helpers copied from tests/w2_l8.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn stat(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Plays out this turn, cleanup included, to seat 1's next main phase.
fn to_seat_one(g: &mut Game) {
    advance(g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
}

/// Untapped lands `p` controls.
fn untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Seat 0 declares `attackers`; their triggers wait on the stack (or for targets).
fn declare(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, resolves the triggers with first answers, then goes to the second main phase.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    settle(g);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn every_lane_w3_s23_card_is_supported() {
    // Parked, one line per card:
    // Virulent Silencer: [needs:other] no combat damage to a player trigger for nontoken artifact creatures you control that gives that player poison
    // Luxknight Breacher: [needs:count][needs:counters] enters with a +1/+1 counter per other creature and/or artifact you control
    // Dark Endurance: [needs:cost] costs less if it targets a blocking creature
    // Insatiable Skittermaw: [needs:branch][needs:keyword-trigger] void: no "nonland permanent left the battlefield or a spell was warped this turn" condition
    // Kav Landseeker: [needs:other] delayed sacrifice of the created token at the end step of your next turn
    // Nibelheim Aflame: [needs:branch] power as damage to each other creature (only the version that also hits opponents); also "if cast from a graveyard" discard and draw
    // Dion, Bahamut's Dominant // Bahamut, Warden of Light: [needs:counters] back face puts a +1/+1 counter on each other creature you control and gives them flying
    // The Darkness Crystal: [needs:other] exile-instead-of-dying linked to its source with life gain, then reanimating a card exiled with it
    // Seifer Almasy: [needs:zone-cast] free graveyard cast of a targeted instant or sorcery on combat damage; also double strike for any creature attacking alone
    // A Realm Reborn: [needs:other] any-colour mana ability granted to all your other permanents
    // Jenova, Ancient Calamity: [needs:counters][needs:count] +1/+1 counters equal to its power on another target that becomes a Mutant; Mutant dies trigger drawing its power
    // The Wandering Minstrel: [needs:token=2/2 all-colours Elemental creature][needs:count] also other creatures get +X/+X by the Towns you control
    // Stolen Uniform: [needs:other] control of target Equipment until end of turn, attached to the chosen creature, unattached when control ends
    // Demon Wall: [needs:branch] can attack as though it didn't have defender while it has a counter
    // Shambling Cie'th: [needs:zone-cast] trigger from the graveyard on casting a noncreature spell
    // Summon: Esper Ramuh: [needs:count] damage equal to the noncreature, nonland cards in your graveyard
    // Summon: Fenrir: [needs:counters] the next creature spell you cast this turn enters with an additional +1/+1 counter
    // Garland, Knight of Cornelia // Chaos, the Endless: [needs:other] returns from the graveyard transformed and untapped (the existing effect enters tapped)
    // Rinoa Heartilly: [needs:token=Angelo, legendary 1/1 green and white Dog creature]
    // Ice Magic: [needs:other] owner shuffles target creature into their library
    // Coalstoke Gearhulk: [needs:counters] reanimates from any graveyard with a finality counter, then exiles it at your next end step
    // Radiant Lotus: [needs:cost] sacrifice one or more artifacts as a cost; target player adds the mana
    // Gas Guzzler: [needs:keyword-trigger] speed: no start your engines or max speed
    // Gastal Thrillroller: [needs:counters] returns itself from the graveyard with a finality counter
    // Zahur, Glory's Past: [needs:keyword-trigger] speed: no start your engines or max speed
    // Gallant Strike: [needs:other] target filter for toughness 4 or greater
    // Unswerving Sloth: [needs:keyword-trigger] attacks-while-saddled trigger (saddle itself exists)
    // Slick Imitator: [needs:keyword-trigger] speed: no start your engines or max speed
    // Hour of Victory: [needs:keyword-trigger] speed: no start your engines or max speed
    // Adrenaline Jockey: [needs:keyword-trigger] trigger on activating an exhaust ability
    // Reckless Velocitaur: [needs:keyword-trigger] trigger on saddling a Mount or crewing a Vehicle
    // Elvish Refueler: [needs:other] activating exhaust abilities as though they haven't been activated
    // Rise from the Wreck: [needs:other] target filter for creature cards with no abilities
    // Dune Drifter: [needs:other] enters trigger targeting by the X paid (the trigger's item always has X 0)
    // Rocketeer Boostbuggy: [needs:other] Vehicle becomes an artifact creature for good keeping its own power and toughness (SourceBecomesCreature pins 3/2 over any later base power and toughness)
    // Amonkhet Raceway: [needs:keyword-trigger] speed: no start your engines or max speed
    // Ride's End: [needs:cost] costs less if it targets a tapped permanent (IfTargetsTapped counts only tapped creatures, so not an uncrewed Vehicle)
    // Guidelight Optimizer: [needs:other] mana for an artifact spell or any ability (only artifact spells or abilities of artifacts)
    // Mutant Surveyor: [needs:keyword-trigger] speed: no start your engines or max speed
    // Kickoff Celebrations: [needs:keyword-trigger] speed: no start your engines or max speed
    // Venomsac Lagac: [needs:keyword-trigger] attacks-while-saddled trigger (saddle itself exists)
    // Walking Sarcophagus: [needs:keyword-trigger] speed: no start your engines or max speed
    // Wildborn Preserver: [needs:counters][needs:cost] may pay {X} as a trigger resolves, then X +1/+1 counters
    // Tempest Djinn: [needs:count] basic Islands you control (the subtype count includes nonbasic Islands)
    // Mindsparker: [needs:other] opponent casts a white or blue instant or sorcery trigger
    // Duress: [needs:other] discard choice limited to noncreature, nonland cards (ChooseDiscard allows any nonland card)
    for name in bolt_cards::scripts::W3_S23_SCRIPTED {
        supported(name);
    }
    // Jibbirik Omnivore: supported without a script (keywords only).
    supported("Jibbirik Omnivore");
    // Raging Redcap: supported without a script (keywords only).
    supported("Raging Redcap");
}

#[test]
fn cryogen_relic_draws_twice_and_stuns_a_tapped_creature() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cryogen Relic");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h, "entered");
    let up = put(&mut g, 1, "Grizzly Bears");
    let down = put(&mut g, 1, "Grizzly Bears");
    g.objects[down.0 as usize].tapped = true;
    act(&mut g, Action::Activate(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&down) && !offered.contains(&up));
    run(&mut g, pick(vec![Target::Object(down)]));
    assert_eq!(hand_len(&g, 0), h + 1, "left");
    assert_eq!(g.obj(down).stun, 1);
    to_seat_one(&mut g);
    assert!(g.obj(down).tapped);
    assert_eq!(g.obj(down).stun, 0);
}

#[test]
fn mechanozoa_stuns_and_warps() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Mechanozoa");
    g.objects[mine.0 as usize].tapped = true;
    let before = untapped(&g, 0);
    act(&mut g, Action::CastAlternative(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        target(ring)
    });
    assert_eq!(offered, vec![ring]);
    assert_eq!(before - untapped(&g, 0), 3);
    assert!(g.obj(ring).tapped);
    assert_eq!(g.obj(ring).stun, 1);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(c).zone, Zone::Exile, "warped");
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn mechanozoa_reaches_seat_two() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Mechanozoa");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered = object_targets(g);
        target(theirs[1])
    });
    assert!(theirs.iter().all(|x| offered.contains(x)) && !offered.contains(&mine));
    let got: Vec<(bool, i32)> = theirs.iter().map(|&x| (g.obj(x).tapped, g.obj(x).stun)).collect();
    assert_eq!(got, [(false, 0), (true, 1), (false, 0)]);
}

#[test]
fn red_tiger_mechan_warps_for_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Red Tiger Mechan");
    let before = untapped(&g, 0);
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(before - untapped(&g, 0), 2);
    assert!(g.keywords(c).has(Keywords::HASTE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(
        g.obj(c).zone,
        Zone::Battlefield,
        "cast for its mana cost, it stays"
    );
}

#[test]
fn galactic_wayfarer_makes_a_lander() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Galactic Wayfarer");
    cast_with(&mut g, c, first);
    let l = tokens(&g, 0, "Lander");
    assert_eq!(l.len(), 1);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(l[0], 0));
    run(&mut g, |_| Action::Pick(forest));
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
}

#[test]
fn thawbringer_surveils_entering_and_dying() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Thawbringer");
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        asked += 1;
        first(g)
    });
    assert!(asked > 0, "entering");
    let m = hand(&mut g, 0, "Murder");
    let mut asked = 0;
    cast_with(&mut g, m, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return target(c);
        }
        asked += 1;
        first(g)
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(asked > 0, "dying");
}

#[test]
fn jill_bounces_then_becomes_shiva_and_comes_back() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jill, Shiva's Dominant // Shiva, Warden of Ice");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered = object_targets(g);
        target(b)
    });
    assert!(!offered.contains(&c), "another permanent");
    assert_eq!(g.obj(b).zone, Zone::Hand);
    g.objects[c.0 as usize].since_turn = 0;
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert!(g.obj(c).transformed);
    assert_eq!(stat(&g, c), (4, 5));
    assert!(g.keywords(mine).has(Keywords::UNBLOCKABLE), "I");
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && matches!(g.pending, Pending::ChooseTarget(0))
    });
    run(&mut g, pick(vec![Target::Object(c)]));
    assert!(g.keywords(c).has(Keywords::UNBLOCKABLE), "II");
    let keep = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        g.turn == 7 && g.step == Step::Main1 && !g.items.is_empty()
    });
    run(&mut g, no_or_first);
    assert_eq!(untapped(&g, 1), 0, "III");
    assert!(untapped(&g, 0) > 0 && !g.obj(keep).tapped);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(!g.obj(c).transformed, "front face up");
}

#[test]
fn shiva_taps_all_three_opponents_lands() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jill, Shiva's Dominant // Shiva, Warden of Ice");
    cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert!(g.players[2].hand.contains(&theirs), "its owner's hand");
    g.objects[c.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, first);
    assert!(g.obj(c).transformed);
    g.objects[c.0 as usize].lore = 2;
    advance(&mut g, |g| {
        g.turn == 7 && g.active == 0 && g.step == Step::Main1 && !g.items.is_empty()
    });
    assert!((1..4).all(|p| untapped(&g, p) == 25));
    run(&mut g, no_or_first);
    assert!((1..4).all(|p| untapped(&g, p) == 0), "each opponent's lands");
    assert!(untapped(&g, 0) > 0);
    assert!(!g.obj(c).transformed);
}

#[test]
fn rosa_grows_a_creature_each_combat() {
    let mut g = game2();
    put(&mut g, 0, "Rosa, Resolute White Mage");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(g.step, Step::BeginCombat);
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    to_seat_one(&mut g);
    assert!(!g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn adelbert_steiner_counts_your_equipment() {
    let mut g = game2();
    let c = put(&mut g, 0, "Adelbert Steiner");
    put(&mut g, 1, "Bonesplitter");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(stat(&g, c), (2, 1));
    put(&mut g, 0, "Bonesplitter");
    put(&mut g, 0, "Lion Heart");
    assert_eq!(stat(&g, c), (4, 3));
}

#[test]
fn dragoons_lance_arms_a_hero_that_flies_on_your_turn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dragoon's Lance");
    cast_with(&mut g, c, first);
    let h = tokens(&g, 0, "Hero");
    assert_eq!(h.len(), 1);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(h[0]));
    assert_eq!(stat(&g, h[0]), (2, 1));
    assert!(g.has_subtype(h[0], "Knight") && g.has_subtype(h[0], "Hero"));
    assert!(g.keywords(h[0]).has(Keywords::FLYING));
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(before - untapped(&g, 0), 4);
    assert_eq!(stat(&g, b), (3, 2));
    assert!(!g.has_subtype(h[0], "Knight"));
    to_seat_one(&mut g);
    assert!(!g.keywords(b).has(Keywords::FLYING), "only during your turn");
}

#[test]
fn eject_bounces_and_cant_be_countered() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let land = named(&g, 1, "Forest")[0];
    let cs = hand(&mut g, 1, "Counterspell");
    let c = hand(&mut g, 0, "Eject");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&land));
    act(&mut g, target(b));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(cs));
    run(&mut g, first);
    assert_eq!(g.obj(cs).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn opera_love_song_exiles_two_or_pumps_one_or_two() {
    let mut g = game2();
    let shock = g.add_card(0, cid("Shock"), Zone::Library);
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Opera Love Song");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!((g.obj(shock).zone, g.obj(land).zone), (Zone::Exile, Zone::Exile));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(shock)) && l.contains(&Action::PlayLand(land)));
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(shock)),
        "until your next end step"
    );

    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Opera Love Song");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!g.legal_actions().contains(&Action::No), "at least one");
    act(&mut g, target(a));
    assert!(g.legal_actions().contains(&Action::No), "one is enough");
    assert!(!object_targets(&g).contains(&a), "not the same one twice");
    act(&mut g, target(b));
    settle(&mut g);
    assert_eq!((stat(&g, a), stat(&g, b)), ((4, 2), (4, 2)));
}

#[test]
fn opera_love_song_lasts_to_your_own_end_step_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Opera Love Song");
    advance(&mut g, |g| {
        g.active == 2 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let shock = g.add_card(0, cid("Shock"), Zone::Library);
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(shock).zone, Zone::Exile);
    advance(&mut g, |g| g.active == 3 && g.pending == Pending::Priority(0));
    assert!(
        g.legal_actions().contains(&Action::Cast(shock)),
        "seat 2's end step isn't yours"
    );
    advance(&mut g, |g| {
        g.active == 0 && g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(g.legal_actions().contains(&Action::Cast(shock)), "your turn");
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(shock)),
        "after your end step"
    );
}

#[test]
fn lion_heart_deals_two_and_pumps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g)[1];
    let c = hand(&mut g, 0, "Lion Heart");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 2);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (4, 3));
    let other = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(stat(&g, other), (2, 2));
}

#[test]
fn cloudbound_moogle_grows_a_creature_and_plainscycles() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cloudbound Moogle");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);

    let mut g = game2();
    let c = hand(&mut g, 0, "Cloudbound Moogle");
    let land = g.add_card(0, cid("Plains"), Zone::Library);
    let other = g.add_card(0, cid("Forest"), Zone::Library);
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(land)
    });
    assert!(!offered.contains(&Action::Pick(other)), "{offered:?}");
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(before - untapped(&g, 0), 2);
}

#[test]
fn summon_choco_mog_stampedes_for_four_chapters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Summon: Choco/Mog");
    cast_with(&mut g, c, first);
    assert_eq!(
        (stat(&g, b), stat(&g, c), stat(&g, theirs)),
        ((3, 2), (3, 3), (2, 2)),
        "I"
    );
    for (n, turn) in [(2, 5), (3, 7), (4, 9)] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);

        advance(&mut g, |g| {
            g.turn == turn && g.step == Step::Main1 && !g.items.is_empty()
        });
        assert_eq!(stat(&g, b), (2, 2));
        settle(&mut g);
        assert_eq!(stat(&g, b), (3, 2), "chapter {n}");
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after IV");
}

#[test]
fn ahriman_sacrifices_another_creature_or_artifact() {
    let mut g = game2();
    let c = put(&mut g, 0, "Ahriman");
    let ring = put(&mut g, 0, "Sol Ring");
    let b = put(&mut g, 0, "Grizzly Bears");
    let honden = put(&mut g, 0, "Honden of Cleansing Fire");
    let l = g.legal_actions();
    for (x, ok) in [(c, false), (honden, false), (ring, true), (b, true)] {
        assert_eq!(l.contains(&Action::ActivateWith(c, 0, x)), ok);
    }
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(c, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn undercity_dire_rat_leaves_a_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Undercity Dire Rat");
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let b = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "not for another creature");
}

#[test]
fn light_of_judgment_burns_and_breaks_one_equipment() {
    let mut g = game2();
    let d = put(&mut g, 1, "Giant Adephage");
    let gear = put(&mut g, 1, "Bonesplitter");
    attach(&mut g, gear, d);
    let loose = put(&mut g, 1, "Lion Heart");
    let c = hand(&mut g, 0, "Light of Judgment");
    act(&mut g, Action::Cast(c));
    act(&mut g, target(d));
    let offered = object_targets(&g);
    assert_eq!(offered, vec![gear], "{loose:?} isn't attached to it");
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    act(&mut g, target(gear));
    settle(&mut g);
    assert_eq!(g.obj(d).damage, 6);
    assert_eq!(g.obj(gear).zone, Zone::Graveyard);
}

#[test]
fn balamb_t_rexaur_gains_three_and_forestcycles() {
    let mut g = game2();
    let l = life(&g)[0];
    let c = hand(&mut g, 0, "Balamb T-Rexaur");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], l + 3);

    let mut g = game2();
    let c = hand(&mut g, 0, "Balamb T-Rexaur");
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let other = g.add_card(0, cid("Plains"), Zone::Library);
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(land)
    });
    assert!(!offered.contains(&Action::Pick(other)), "{offered:?}");
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(before - untapped(&g, 0), 2);
}

#[test]
fn loporrit_scout_grows_with_each_other_creature() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Loporrit Scout");
    cast_with(&mut g, c, first);
    assert_eq!(stat(&g, c), (3, 2), "not for itself");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(stat(&g, c), (4, 3));
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(stat(&g, c), (4, 3), "not a creature");
}

#[test]
fn magic_pot_exiles_graveyard_cards_and_leaves_a_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Magic Pot");
    let x = graveyard(&mut g, 1, "Shock");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Exile);
    assert!(g.obj(c).tapped);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(tokens(&g, 1, "Treasure").len(), 0);
}

#[test]
fn guadosalam_enters_tapped_for_green_or_blue() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Guadosalam, Farplane Gateway");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let l = put(&mut g, 0, "Guadosalam, Farplane Gateway");
    g.manual_mana[0] = true;
    let acts = g.legal_actions();
    let can: Vec<bool> = (0..5).map(|c| acts.contains(&Action::TapForMana(l, c))).collect();
    assert_eq!(can, [false, true, false, false, true]);
}

#[test]
fn valors_flagship_crews_and_cycles_for_pilots() {
    let mut g = game2();
    let c = put(&mut g, 0, "Valor's Flagship");
    let small = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, small)),
        "power 2 for crew 3"
    );
    let big = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(c, 0, big));
    settle(&mut g);
    assert!(g.types_of(c).creature);
    assert_eq!(stat(&g, c), (7, 7));
    let h2 = hand(&mut g, 0, "Valor's Flagship");
    let h = hand_len(&g, 0);
    let before = untapped(&g, 0);
    act(
        &mut g,
        Action::ActivateX {
            id: h2,
            n: 1,
            victim: None,
            x: 2,
        },
    );
    settle(&mut g);
    assert_eq!(before - untapped(&g, 0), 5, "X is 2");
    assert_eq!(g.obj(h2).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "one discarded, one drawn");
    let p = tokens(&g, 0, "Pilot");
    assert_eq!(p.len(), 2);
    assert_eq!(stat(&g, p[0]), (1, 1));
}

#[test]
fn mindspring_merfolk_draws_x_once_and_grows_merfolk() {
    let mut g = game2();
    let c = put(&mut g, 0, "Mindspring Merfolk");
    let m = put(&mut g, 0, "Merfolk Looter");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Merfolk Looter");
    let h = hand_len(&g, 0);
    let a = |x| Action::ActivateX {
        id: c,
        n: 0,
        victim: None,
        x,
    };
    act(&mut g, a(3));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 3);
    let n: Vec<i32> = [c, m, b, theirs].iter().map(|&x| g.obj(x).counters).collect();
    assert_eq!(n, [1, 1, 0, 0]);
    turn_of(&mut g, 5, 0);
    assert!(!g.obj(c).tapped);
    assert!(!g.legal_actions().contains(&a(1)), "exhausted");
}

#[test]
fn explosive_getaway_saves_one_and_burns_the_rest() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Explosive Getaway");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(big).damage, 4);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    // With no target it still burns.
    let c = hand(&mut g, 0, "Explosive Getaway");
    turn_of(&mut g, 5, 0);
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn broadcast_rambler_brings_a_thopter_that_crews_it() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Broadcast Rambler");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert!(g.types_of(t[0]).artifact && g.keywords(t[0]).has(Keywords::FLYING));
    assert!(!g.types_of(c).creature);
    act(&mut g, Action::ActivateWith(c, 0, t[0]));
    settle(&mut g);
    assert!(g.types_of(c).creature && g.obj(t[0]).tapped);
    assert_eq!(stat(&g, c), (5, 4));
}

#[test]
fn stall_out_stuns_three_times_and_cycles() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let car = put(&mut g, 1, "Smuggler's Copter");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Stall Out");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&b) && offered.contains(&car) && !offered.contains(&ring));
    run(&mut g, pick(vec![Target::Object(car)]));
    assert!(g.obj(car).tapped);
    assert_eq!(g.obj(car).stun, 3);
    let c = hand(&mut g, 0, "Stall Out");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn burner_rocket_boosts_a_creature_at_instant_speed() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Burner Rocket");
    declare(&mut g, &[b]);
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (4, 2));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.types_of(c).creature);
    let crew = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(c, 0, crew));
    settle(&mut g);
    assert!(g.types_of(c).creature);
    to_seat_one(&mut g);
    assert_eq!(stat(&g, b), (2, 2));
    assert!(!g.types_of(c).creature && !g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn mystic_archaeologist_draws_two() {
    let mut g = game2();
    let c = put(&mut g, 0, "Mystic Archaeologist");
    let h = hand_len(&g, 0);
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(before - untapped(&g, 0), 5);
}

#[test]
fn eaten_by_piranhas_leaves_a_black_skeleton() {
    let mut g = game2();
    let b = put(&mut g, 1, "Ultron, Artificial Malevolence");
    let c = hand(&mut g, 0, "Eaten by Piranhas");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (1, 1));
    assert_eq!(g.colors_of(b), [false, false, true, false, false]);
    assert!(g.has_subtype(b, "Skeleton") && !g.has_subtype(b, "Robot") && !g.has_subtype(b, "Villain"));
    assert!(g.types_of(b).creature && !g.types_of(b).artifact);
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Eaten by Piranhas");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert!(!g.keywords(a).has(Keywords::FLYING));
}

#[test]
fn archway_angel_gains_two_per_gate() {
    let mut g = game2();
    put(&mut g, 0, "Azorius Guildgate");
    put(&mut g, 0, "Boros Guildgate");
    put(&mut g, 1, "Boros Guildgate");
    let l = life(&g)[0];
    let c = hand(&mut g, 0, "Archway Angel");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], l + 4);
}

#[test]
fn gateway_sneak_slips_past_after_a_gate_and_draws() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gateway Sneak");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(!g.keywords(c).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 5, 0);
    let l = hand(&mut g, 0, "Azorius Guildgate");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.keywords(c).has(Keywords::UNBLOCKABLE));
    let h = hand_len(&g, 0);
    attack(&mut g, &[c]);
    assert_eq!(hand_len(&g, 0), h + 1);
    to_seat_one(&mut g);
    assert!(!g.keywords(c).has(Keywords::UNBLOCKABLE));
}

#[test]
fn gateway_sneak_draws_only_for_you_when_it_hits_seat_two() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Gateway Sneak");
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let l = life(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [l[0], l[1], l[2] - 1, l[3]]);
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(now, [h[0] + 1, h[1], h[2], h[3]]);
}

#[test]
fn teach_by_example_copies_the_next_instant_or_sorcery() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Teach by Example");
    cast_with(&mut g, c, first);
    let before = life(&g)[1];
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(
        named(&g, 0, "Grizzly Bears").len(),
        1,
        "a creature spell isn't copied"
    );
    for lost in [6, 9] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
        assert_eq!(life(&g)[1], before - lost, "only the first Bolt is copied");
    }
}

#[test]
fn bloodtithe_collector_needs_an_opponent_to_have_lost_life() {
    for hurt in [false, true] {
        let mut g = game2();
        hand(&mut g, 1, "Shock");
        if hurt {
            let s = hand(&mut g, 0, "Shock");
            cast_with(&mut g, s, pick(vec![Target::Player(1)]));
        }
        let h = hand_len(&g, 1);
        let c = hand(&mut g, 0, "Bloodtithe Collector");
        cast_with(&mut g, c, first);
        assert_eq!(hand_len(&g, 1), h - usize::from(hurt));
    }
}

#[test]
fn bloodtithe_collector_counts_any_opponent_and_hits_each() {
    for (hurt, fires) in [(0, false), (2, true)] {
        let mut g = multi(4);
        let s = hand(&mut g, 0, "Shock");
        cast_with(&mut g, s, pick(vec![Target::Player(hurt)]));
        for p in 0..4 {
            hand(&mut g, p, "Opt");
        }
        let c = hand(&mut g, 0, "Bloodtithe Collector");
        let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        cast_with(&mut g, c, first);
        let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        let n = usize::from(fires);
        assert_eq!(
            now,
            [h[0] - 1, h[1] - n, h[2] - n, h[3] - n],
            "seat {hurt} lost life"
        );
    }
}

#[test]
fn moment_of_triumph_pumps_and_gains_two() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = life(&g)[0];
    let c = hand(&mut g, 0, "Moment of Triumph");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (4, 4));
    assert_eq!(life(&g)[0], l + 2);
    to_seat_one(&mut g);
    assert_eq!(stat(&g, b), (2, 2), "until end of turn");
}

#[test]
fn skeleton_archer_shoots_any_target() {
    let mut g = game2();
    let e = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Skeleton Archer");
    cast_with(&mut g, c, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    let l = life(&g)[1];
    let c = hand(&mut g, 0, "Skeleton Archer");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], l - 1);
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Skeleton Archer");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(
        (g.obj(b).zone, g.obj(b).damage),
        (Zone::Battlefield, 1),
        "only one"
    );
}

#[test]
fn wildheart_invoker_pumps_for_eight() {
    let mut g = game2();
    let c = put(&mut g, 0, "Wildheart Invoker");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(before - untapped(&g, 0), 8);
    assert_eq!(stat(&g, b), (7, 7));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert_eq!(stat(&g, c), (4, 3), "only the target");
    to_seat_one(&mut g);
    assert_eq!(stat(&g, b), (2, 2), "until end of turn");
}

/// A token copy of a Gate is a Gate that enters.
#[test]
fn gateway_sneak_sees_a_token_copy_of_a_gate() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gateway Sneak");
    let forest = named(&g, 0, "Forest")[0];
    let gate = put(&mut g, 1, "Azorius Guildgate");
    let copy = hand(&mut g, 0, "Flash Photography");
    cast_with(&mut g, copy, pick(vec![Target::Object(forest)]));
    assert!(!g.keywords(c).has(Keywords::UNBLOCKABLE), "a copy of a Forest");
    let copy = hand(&mut g, 0, "Flash Photography");
    cast_with(&mut g, copy, pick(vec![Target::Object(gate)]));
    let t = tokens(&g, 0, "Azorius Guildgate");
    assert_eq!(t.len(), 1);
    assert!(g.has_subtype(t[0], "Gate"));
    assert!(g.keywords(c).has(Keywords::UNBLOCKABLE));
}
