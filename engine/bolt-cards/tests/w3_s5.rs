//! Cards push 3, Standard lane S5. Scripts in src/scripts/w3_s5.rs. Helpers copied from tests/w2_l8.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_w3_s5_card_is_supported() {
    // Parked, one line per card:
    // Lieutenant Commander Data: needs counter-removal cost — remove three counters from among creatures you control
    // Captain James T. Kirk: needs modal one-or-more — choose one or more if you have no cards in hand
    // Borg Cube: needs assimilate — no assimilate mechanic
    // H.M.S. Bounty, Unlikely Timeship: needs extra-turn condition — no check for having taken an extra turn this game
    // The Destruction of Praxis: needs strange new worlds — no such mechanic
    // U.S.S. Reliant, From Hell's Heart: needs finality counter — no reanimation with a finality counter
    // Will Riker, First in the Field: needs reveal until lands — no reveal until that many land cards
    // Holo-Engineer: [needs:other] every token you would create is an Illusion instead (only artifact tokens can be replaced; the Illusion token now exists)
    // Engineered Explosives: needs sunburst — no charge counters by colors of mana spent
    // The Measure of a Man: needs linked exile return — the saga's later chapter returns the exiled card
    // Anthropological Mission: needs discard-unless-counters rider — "discard a card unless" the source has three quest counters
    // Hoshi Sato, Exolinguist: needs creature-type count — no count of creature types among your creatures
    // Academy Instructor: needs Officer token scale — nontoken Officers would count too
    // Adversary by Algorithm: [needs:zone-cast] beam me up — cast from the graveyard also returning a creature you control to hand (the Illusion token now exists)
    // Kirk, Commanding Officer: needs total power attack condition — "whenever you attack while" your creatures have total power 8
    // Worf, Honor-Bound Warrior: needs total power attack condition — "whenever you attack while" your creatures have total power 8
    // Federation Field Medic: needs permanent-with-counter condition — no check for a permanent with a counter
    // Tactical Officer: needs total power attack condition — "whenever you attack while" your creatures have total power 8
    // Suus Mahna Practitioner: needs strange new worlds — no such mechanic
    // Obsidian Order Operative: needs dilemma trigger — no trigger on choosing modes
    // Cantankerous Captain: needs total power condition — menace only if your creatures have total power 8
    // Temporal Conqueror: needs if-you-can't rider — no else branch
    // Enlightened Confidant: needs surveil rider — no effect that reads the surveilled card
    // Omnipresence: needs free cast permission — no such static for spells from hand
    // Guiding Hydra: needs may remove counter — no optional removal of its own +1/+1 counter with a rider
    // Ajani's Anguish: needs source's X damage — a permanent's enters trigger can't read the X it was cast with as damage
    // Proctor of Potential: needs scried-this-turn condition — no such check
    // Theorist's Sanctum: needs behold choice (engine beholds by itself)
    // Karn, Gilded Guardian: needs colors among other artifacts — no such count
    // Countersculpt: needs behold choice (engine beholds by itself)
    // Essence Burn: needs black-or-green target filter — no two-color filter
    // Clash of Elements: needs owner's library choice rider — no top-or-bottom rider in this spell
    // Warrior's Blades: needs equip discount per counter — no such equip cost
    // Yuriko, Blade of the Mighty: needs combat cast lock — players can't cast spells or activate abilities during combat
    // Way of the Mind Sculptor: needs loyalty cost trigger — no trigger on a loyalty ability by its cost
    // Proft, Sinister Mastermind: needs threshold cast restriction — no "can't cast unless seven cards in graveyard"
    // Jiang Yanggu, Alone: needs attacks-alone trigger — no such trigger
    // Kiora of Salt and Sand: [needs:branch][needs:token=8/8 U Leviathan with hexproof] "if you've activated a loyalty ability this turn"
    // Infinite Coursework: needs unprepare — no way to make a creature unprepared
    // Solve for Disappointment: needs choose nonland permanent card — no such choice from a revealed hand
    // Budding Insurgent: needs legendary enchantment rider — no such check in the effect
    // Twinned Vision: needs flashback discard cost — flashback with a discard
    // Kíli the Resourceful: needs storied — no such mechanic
    // Azog, Moria's Ruin: needs amass Army choice (engine picks first Army)
    // Desert Were-Worm: needs total power attack condition — "whenever you attack with" total power 12, first time each turn
    // Lake-town Mariners // Gone Fishing: needs two-target simultaneous blink — Gone Fishing's two targets leave and return together
    // Gathering of Darkness: needs amass Army choice (engine picks first Army)
    // The Black Arrow: needs destroy-if-Dragon rider — no such check in the effect
    // Óin the Brave: needs storied — no such mechanic
    // Duskwatch Hunter: needs block restriction by tokens — can't be blocked by creature tokens
    // Namor the Sub-Mariner: [needs:count][needs:token=1/1 U Merfolk] tokens equal to the blue mana symbols in a spell's cost, and power equal to the Merfolk you control
    // Shang-Chi, Master of Kung Fu: needs restricted mana — mana only for creature sources' abilities
    // Baron Helmut Zemo: needs boast copies — no boast copy effect
    // Hawkeye, Master Marksman: needs repeated payment — pay up to three times with a choice each time
    // Alien Invasion: [needs:count][needs:token=1/1 R Alien with haste and "This token attacks each combat if able."] a +1/+1 counter on the token for each invasion counter
    // The Mighty Thor, Jane Foster: needs blink tapped — the exiled card returns tapped
    // Vision Quest: needs X counters on a searched card — X additional +1/+1 counters and haste if X is 4 or greater
    // Castle Doom: [needs:other] mana only for artifact spells (the existing restriction also allows artifact abilities), on one of two mana abilities (the Doombot token now exists)
    // Colleen Wing, Street Samurai: needs cast-targeting trigger — no trigger on a spell that targets your creature
    // Red Guardian, Super-Soldier: needs dealt-damage-this-turn target — no such filter
    // Justice, Vance Astrovik: needs returned-to-hand trigger — no trigger on your permanents returned to hand
    // Ronin, Shadow Stalker: needs restricted mana — mana only for equip abilities
    // Human Torch, Johnny Storm: needs power-up — no such mechanic
    // Punishing Punch: needs graveyard creature-count reduction — no such cost reduction
    // Abomination, Terrifying Titan: needs power-up — no such mechanic
    // Iron Man, Master of Machines: needs other artifacts scale — +1/+0 for each other artifact you control
    // War Machine, Legacy of Iron: needs source power pump — +X/+0 with X the source's power
    // Crowd of True Believers: needs attacking-alone target — no such filter
    // Depower: needs attacking-target reduction — no reduction if it targets an attacking creature
    // We Say Thee Nay!: needs teamwork — no such mechanic
    // Ninja of the Hand: needs power-up — no such mechanic
    // Repulsor Blast: needs teamwork — no such mechanic
    // Mathemagics: needs 2^X draw — no such draw amount
    // Antiquities on the Loose: [needs:branch] "if this spell was cast from anywhere other than your hand" (the red and white Spirit token now exists)
    // Applied Geometry: needs Fractal copy token — a token copy that is a 0/0 Fractal with counters
    // Zaffai and the Tempests: needs once-per-turn free cast — no such permission from hand each turn
    // Group Project: [needs:cost] flashback — tap three untapped creatures you control (the red and white Spirit token now exists)
    // Brush Off: needs colored reduction — no reduction of colored mana by target
    // Matterbending Mage: needs X spell trigger — no trigger on casting a spell with X
    // Lumaret's Favor: needs copy if life gained — an on-cast copy that checks life gained only as it resolves
    // Mind Roots: needs discarded land rider — no effect that reads the discarded card
    // Sanar, Unfinished Genius // Wild Idea: needs prepared half counted as a sorcery — casting Wild Idea isn't counted as an instant or sorcery spell cast this turn
    // Rehearsed Debater: needs repartee — no such trigger
    // Muse's Encouragement: needs surveil order choice
    // Expressive Firedancer: needs opus rider — no "instead" by mana spent
    // Triceraton Commander: [needs:other][needs:token=2/2 W Dinosaur Soldier] other Dinosaurs you control get +1/+1 and gain flying (the existing pump by creature type includes the source)
    // Dark Leo & Shredder: [needs:other][needs:token=1/1 B Ninja] sneak on a permanent, which enters tapped and attacking
    // Sally Pride, Lioness Leader: needs per nontoken creature tokens — no such token count
    // Krang, Master Mind: needs other artifacts scale — +1/+0 for each other artifact you control
    // Michelangelo's Technique: needs total mana value look — no choice of cards by total mana value (also sneak)
    // Mikey & Don, Party Planners: needs top-of-library cast with counter — no counter on a creature cast from the library top
    // Northampton Farm: needs linked exile return — no return of the card it exiled
    // Courier of Comestibles: needs else token — no search with an else branch that makes a token
    // Putrid Pals: needs disappear — no enters-with counters if a permanent left
    // Oko, Lorwyn Liege // Oko, Shadowmoor Scion: [needs:other][needs:token=3/3 G Elk] an emblem for a chosen creature type, and gaining all creature types for good
    // Champion of the Weird: needs opponent blight — no blight chosen by an opponent
    // Figure of Fable: needs protection from each opponent — no such protection
    // Emptiness: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {W}{W}{B}{B} can't be paid to get both effects
    // Pigment Wrangler // Striking Palette: [needs:other] omen/prepared spells counted as instants and sorceries — the copy misses a spell cast from an omen or prepared half
    for name in bolt_cards::scripts::W3_S5_SCRIPTED {
        supported(name);
    }
}

// ---- behaviour, card by card ----

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Takes the first wanted action that's legal now (else the first legal action).
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn plus(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// Attacks with `who` (one opponent) and stops with the attack triggers waiting.
fn attack(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

fn pool_total(g: &Game, p: usize) -> usize {
    g.players[p].pool.len()
}

/// Taps every land of `p` with this name for `color` (WUBRG) by hand.
fn float(g: &mut Game, p: usize, land: &str, color: u8) {
    g.manual_mana[p] = true;
    for l in named(g, p, land) {
        act(g, Action::TapForMana(l, color));
    }
}

#[test]
fn needs_of_the_many_sacrifices_and_protects() {
    let mut g = game2();
    let c = hand(&mut g, 0, "The Needs of the Many");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(x) | Action::CastWith(x, _) if *x == c)),
        "no creature to sacrifice"
    );
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Birds of Paradise");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastWith(c, b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard, "the one named");
    assert_eq!(zone(&g, c), Zone::Exile);
    assert!(g.keywords(a).has(Keywords::HEXPROOF) && g.keywords(a).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(theirs).has(Keywords::HEXPROOF));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, want(vec![face(0)]));
    assert_eq!(life(&g), vec![40, 40], "all damage to you is prevented");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    assert!(!can(&g, face(0)) && can(&g, face(1)), "you have hexproof");
}

#[test]
fn hit_it_puts_a_land_and_gives_haste() {
    let mut g = game2();
    for n in ["Grizzly Bears", "Forest", "Island", "Sol Ring", "Shock"] {
        library(&mut g, 0, n);
    }
    let (n, y) = (g.permanents(0).count(), g.players[0].graveyard.len());
    let c = hand(&mut g, 0, "Hit It!");
    act(&mut g, Action::Cast(c));
    let mut offered = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered = l.len();
        l[0]
    });
    assert_eq!(offered, 2, "the two lands, and no way to take none");
    assert_eq!(g.permanents(0).count(), n + 2);
    assert_eq!(g.players[0].graveyard.len(), y + 4);
    let land = *g.permanents(0).collect::<Vec<_>>().last().unwrap();
    assert!(g.obj(land).tapped && g.types_of(land).land);
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(b).has(Keywords::HASTE) && !g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn unicomplex_returns_a_creature_only_if_it_enters_untapped() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "The Unicomplex");
    act(&mut g, Action::PlayLand(l));
    assert!(!g.obj(l).tapped);
    run(&mut g, want(vec![Action::Mode(0), at(b)]));
    assert_eq!(g.players[0].library.last(), Some(&b), "on top");
    // The surveil mode.
    let mut g = game2();
    let top = library(&mut g, 0, "Island");
    let l = hand(&mut g, 0, "The Unicomplex");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, want(vec![Action::Mode(1), Action::Yes]));
    assert_eq!(zone(&g, top), Zone::Graveyard, "surveilled away");
    // One other land: tapped, no trigger.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "The Unicomplex");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped && g.triggered.is_empty() && g.items.is_empty());
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn batleth_shrinks_and_equips() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Bat'leth");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        first(g)
    });
    assert_eq!(offered, vec![theirs]);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 2));
}

#[test]
fn impossible_choice_destroys_or_draws() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Impossible Choice");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let o = tokens(&g, 1, "Officer");
    assert_eq!(
        (o.len(), tokens(&g, 0, "Officer").len()),
        (2, 0),
        "its controller's"
    );
    assert_eq!((g.power(o[0]), g.toughness(o[0])), (1, 1));
    let c = hand(&mut g, 0, "Impossible Choice");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(life(&g), vec![38, 38]);
}

#[test]
fn munitions_enthusiast_pings_as_it_dies() {
    let mut g = game2();
    let m = put(&mut g, 0, "Munitions Enthusiast");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(m), face(1)]));
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 39]);
}

#[test]
fn saru_gives_another_creature_hexproof() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Saru, Unthreatened");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let o = object_targets(g);
        assert!(!o.contains(&c) && !o.contains(&theirs));
        at(b)
    });
    assert!(g.keywords(b).has(Keywords::HEXPROOF) && !g.keywords(c).has(Keywords::HEXPROOF));
}

#[test]
fn constable_odo_stuns_twice_or_investigates_twice() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Constable Odo");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![Action::Mode(0), at(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).stun, 2);
    assert!(tokens(&g, 0, "Clue").is_empty());
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Constable Odo");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![Action::Mode(1)]));
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
    assert!(!g.obj(b).tapped);
}

#[test]
fn humpback_whales_ward_vigilance_and_landcycling() {
    let mut g = game2();
    let w = put(&mut g, 0, "Humpback Whales");
    assert!(g.keywords(w).has(Keywords::VIGILANCE));
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, want(vec![at(w), Action::No]));
    assert_eq!(g.objects[w.0 as usize].damage, 0, "ward unpaid: countered");
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    let mut g = game2();
    let c = hand(&mut g, 0, "Humpback Whales");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "a basic for it");
    assert!(g.players[0].hand.iter().any(|&x| g.def_of(x).name == "Plains"));
}

#[test]
fn plasma_cascade_burns_and_may_rummage() {
    for take in [true, false] {
        let mut g = game2();
        let x = hand(&mut g, 0, "Island");
        let c = hand(&mut g, 0, "Plasma Cascade");
        let h = hand_len(&g, 0);
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            for a in [
                face(1),
                if take { Action::Discard(x) } else { Action::No },
                Action::Yes,
            ] {
                if l.contains(&a) && (take || a != Action::Yes) {
                    return a;
                }
            }
            l[0]
        });
        assert_eq!(life(&g), vec![40, 37]);
        assert_eq!(hand_len(&g, 0), h - 1);
        assert_eq!(zone(&g, x), if take { Zone::Graveyard } else { Zone::Hand });
    }
}

#[test]
fn dominion_assault_force_exiles_a_graveyard_card_or_surveils() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Island");
    let c = hand(&mut g, 0, "Dominion Assault Force");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![Action::Mode(0), at(x)]));
    assert_eq!(zone(&g, x), Zone::Exile);
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Island");
    let c = hand(&mut g, 0, "Dominion Assault Force");
    act(&mut g, Action::Cast(c));
    let top = library(&mut g, 0, "Island");
    run(&mut g, want(vec![Action::Mode(1), Action::Yes]));
    assert_eq!(zone(&g, top), Zone::Graveyard, "surveilled away");
    assert_eq!(zone(&g, x), Zone::Graveyard);
}

#[test]
fn andoria_and_aim_labs_enter_tapped_and_gain() {
    for (name, colors) in [("Andoria", [1u8, 3]), ("A.I.M. Labs", [1, 2])] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped);
        assert_eq!(life(&g), vec![41, 40]);
        g.objects[l.0 as usize].tapped = false;
        g.manual_mana[0] = true;
        for c in 0..5 {
            assert_eq!(
                can(&g, Action::TapForMana(l, c)),
                colors.contains(&c),
                "{name} {c}"
            );
        }
    }
}

#[test]
fn echoverse_fulcrum_loots_then_wipes_as_a_sorcery() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Echoverse Fulcrum");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h - 1, "drew one, discarded one");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Exile, "exiled as a cost");
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    let f = put(&mut g, 1, "The Echoverse Fulcrum");
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Activate(f, 0)), "only as a sorcery");
}

#[test]
fn theorists_proxy_empowers_jace_and_protects_the_next_spell() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Theorist's Proxy");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let j = tokens(&g, 0, "Jace");
    assert_eq!(j.len(), 1);
    assert_eq!(g.obj(j[0]).loyalty, 3);
    assert!(can(&g, Action::Loyalty(j[0], 0)) && can(&g, Action::Loyalty(j[0], 1)));
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    settle(&mut g);
    let b = hand(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(k));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield, "can't be countered");
    // Only the next one.
    let b = hand(&mut g, 0, "Birds of Paradise");
    let k = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(k));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn gardenize_counts_deaths_and_pays_out() {
    let mut g = game2();
    let e = put(&mut g, 0, "Gardenize");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Grizzly Bears");
    for x in [a, b, t] {
        let c = hand(&mut g, 0, "Shock");
        cast_with(&mut g, c, want(vec![at(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(g.objects[e.0 as usize].kind_counters, 2, "not the opponent's");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(pool_total(&g, 0), 2);
    assert!(g.players[0].pool.iter().all(|m| m.colors[4] && !m.colors[0]));
}

#[test]
fn rescue_girl_bounces_your_other_permanent_on_your_turn() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rescue Girl, First Responder");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(r, 0));
    let o = object_targets(&g);
    assert!(o.contains(&ring) && !o.contains(&r) && !o.contains(&theirs));
    assert!(o.iter().any(|&x| g.types_of(x).land), "any permanent");
    run(&mut g, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    let mut g = game2();
    let r = put(&mut g, 1, "Rescue Girl, First Responder");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!can(&g, Action::Activate(r, 0)), "not on another player's turn");
}

#[test]
fn way_of_the_warlord_arms_your_planeswalkers() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Way of the Warlord");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let j = tokens(&g, 0, "Jace")[0];
    assert_eq!(g.obj(j).loyalty, 5);
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, want(vec![face(1), at(b)]));
    assert_eq!(g.obj(j).loyalty, 1);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
    // With no creature to shoot, the player alone.
    let mut g = game2();
    let c = hand(&mut g, 0, "Way of the Warlord");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let j = tokens(&g, 0, "Jace")[0];
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        *[face(1), Action::No, Action::PassPriority]
            .iter()
            .find(|a| l.contains(a))
            .unwrap_or(&l[0])
    });
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn pia_may_discard_to_find_an_enchantment() {
    for take in [true, false] {
        let mut g = game2();
        let e = library(&mut g, 0, "Rancor");
        library(&mut g, 0, "Sol Ring");
        let x = hand(&mut g, 0, "Island");
        let c = hand(&mut g, 0, "Pia, Aether Ascetic");
        act(&mut g, Action::Cast(c));
        run(
            &mut g,
            want(if take {
                vec![Action::Yes, Action::Discard(x), Action::Pick(e)]
            } else {
                vec![Action::No]
            }),
        );
        assert_eq!(zone(&g, x), if take { Zone::Graveyard } else { Zone::Hand });
        assert_eq!(zone(&g, e), if take { Zone::Hand } else { Zone::Library });
    }
}

#[test]
fn memory_trap_exiles_until_it_leaves() {
    let mut g = game2();
    let b = put(&mut g, 1, "Sol Ring");
    put(&mut g, 0, "Manalith");
    let c = hand(&mut g, 0, "Memory Trap");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![b], "only an opponent's nonland permanent");
        at(b)
    });
    assert_eq!(zone(&g, b), Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, want(vec![at(c)]));
    assert_eq!(named(&g, 1, "Sol Ring").len(), 1, "back");
}

#[test]
fn apex_witchstalker_gains_twice_and_landcycles() {
    let mut g = game_with(2, 8);
    let c = hand(&mut g, 0, "Apex Witchstalker");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, want(vec![at(c)]));
    assert_eq!(life(&g), vec![44, 40]);
    let c = hand(&mut g, 0, "Apex Witchstalker");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, yes_or_first);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, h));
}

#[test]
fn hallway_heckler_prepared_ping_and_rummage() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hallway Heckler // Vicious Verse");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    assert!(!g.is_prepared(c));
    run(&mut g, |g| {
        assert!(!can(g, face(0)), "an opponent");
        face(1)
    });
    assert_eq!(life(&g), vec![40, 39]);
    assert!(!can(&g, Action::CastOmen(c)));
    let mut g = game2();
    let r = put(&mut g, 0, "Hallway Heckler // Vicious Verse");
    let a = hand(&mut g, 0, "Island");
    let b = hand(&mut g, 0, "Forest");
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(r, 0, b));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), h);
    assert!(g.obj(r).tapped);
}

#[test]
fn blessed_ghoul_returns_from_the_graveyard_only() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Blessed Ghoul");
    let b = put(&mut g, 0, "Blessed Ghoul");
    assert!(!can(&g, Action::Activate(b, 0)));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Hand);
}

#[test]
fn stingerquill_annex_wants_a_planeswalker() {
    for walker in [true, false] {
        let mut g = game2();
        if walker {
            put(&mut g, 0, "Jace Beleren");
        } else {
            put(&mut g, 1, "Jace Beleren");
        }
        let l = hand(&mut g, 0, "Stingerquill Annex");
        act(&mut g, Action::PlayLand(l));
        assert_eq!(g.obj(l).tapped, !walker);
        g.objects[l.0 as usize].tapped = false;
        g.manual_mana[0] = true;
        for c in 0..5 {
            assert_eq!(can(&g, Action::TapForMana(l, c)), c == 2 || c == 3);
        }
    }
}

#[test]
fn bolgs_company_needs_another_goblin() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bolg's Company");
    put(&mut g, 1, "Fanatical Firebrand");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(b).has(Keywords::HASTE));
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == b)));
    let o = put(&mut g, 0, "Fanatical Firebrand");
    assert!(g.keywords(b).has(Keywords::HASTE));
    assert!(!can(&g, Action::ActivateWith(b, 0, bear)) && !can(&g, Action::ActivateWith(b, 0, b)));
    act(&mut g, Action::ActivateWith(b, 0, o));
    assert_eq!(zone(&g, o), Zone::Graveyard);
    assert!(g.items.is_empty(), "a mana ability");
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2);
    assert!(pool.iter().any(|m| m.colors[2]) && pool.iter().any(|m| m.colors[3]));
}

#[test]
fn dwarven_mauler_is_cheap_to_equip() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Dwarven Mauler");
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Bat'leth");
    act(&mut g, Action::Activate(e, 0));
    assert_eq!(object_targets(&g), vec![m], "{{2}} less: free, and only for it");
    assert!(!object_targets(&g).contains(&b));
    run(&mut g, want(vec![at(m)]));
    assert_eq!(g.power(m), 4);
}

#[test]
fn wilderland_scrounger_ferocious() {
    for big in [true, false] {
        let mut g = game2();
        let w = put(&mut g, 0, "Wilderland Scrounger");
        let b = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        let k = big.then(|| put(&mut g, 0, "Serra Angel"));
        attack(&mut g, &[w]);
        settle(&mut g);
        let n = big as i32;
        assert_eq!((plus(&g, w), plus(&g, b), plus(&g, theirs)), (n, n, 0));
        if let Some(k) = k {
            assert_eq!(plus(&g, k), 1);
        }
    }
}

#[test]
fn ravening_warg_ferocious() {
    for big in [true, false] {
        let mut g = game2();
        let w = put(&mut g, 0, "Ravening Warg");
        put(&mut g, if big { 0 } else { 1 }, "Serra Angel");
        attack(&mut g, &[w]);
        settle(&mut g);
        assert_eq!(life(&g)[0], if big { 42 } else { 40 });
    }
}

#[test]
fn magnificent_end_is_cheaper_against_a_tapped_creature() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    let b = put(&mut g, 1, "Serra Angel");
    let u = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Magnificent End");
    assert!(!can(&g, Action::Cast(c)));
    g.objects[b.0 as usize].tapped = true;
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&u), "{{4}}{{W}} for an untapped one");
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn lakeshore_apothecary_grows_on_the_second_draw_only() {
    let mut g = game2();
    let a = put(&mut g, 0, "Lakeshore Apothecary");
    assert_eq!(plus(&g, a), 0, "the turn's first draw doesn't count");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(plus(&g, a), 1, "the second, not the third");
}

#[test]
fn lake_town_trains_a_human() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lake-town");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    g.objects[l.0 as usize].tapped = false;
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Cathar Commando");
    assert!(!can(&g, Action::Activate(l, 0)), "no Human of yours");
    let h = put(&mut g, 0, "Cathar Commando");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![h]);
        at(h)
    });
    assert_eq!((plus(&g, h), zone(&g, l)), (2, Zone::Graveyard));
    let l = put(&mut g, 0, "Lake-town");
    assert!(can(&g, Action::Activate(l, 0)));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, face(1));
    assert!(!can(&g, Action::Activate(l, 0)), "only as a sorcery");
}

#[test]
fn arnim_zola_needs_two_creature_cards() {
    let mut g = game2();
    let z = put(&mut g, 0, "Arnim Zola, Bio-Fanatic");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 1, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(z, 0)));
    graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(z, 0));
    settle(&mut g);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 1);
    assert!(g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::MENACE));
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (2, 1));
}

#[test]
fn truck_toss_is_cheaper_with_a_vehicle() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Truck Toss");
    put(&mut g, 1, "Smuggler's Copter");
    assert!(!can(&g, Action::Cast(c)));
    put(&mut g, 0, "Smuggler's Copter");
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 36]);
}

#[test]
fn take_up_the_shield_counters_and_grants() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Take Up the Shield");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert_eq!(plus(&g, b), 1);
    let k = g.keywords(b);
    assert!(k.has(Keywords::LIFELINK) && k.has(Keywords::INDESTRUCTIBLE));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(b).has(Keywords::LIFELINK) && plus(&g, b) == 1);
}

#[test]
fn crimson_operative_prowess_and_impulse() {
    let mut g = game2();
    let top = library(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Crimson Operative");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, top), Zone::Exile);
    let b = hand(&mut g, 0, "Birds of Paradise");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(c), 3, "a creature spell");
    act(&mut g, Action::Cast(top));
    run(&mut g, want(vec![face(1)]));
    assert_eq!((g.power(c), g.toughness(c)), (4, 3));
    assert_eq!(life(&g), vec![40, 37]);
    // Until the end of your next turn.
    let mut g = game2();
    let top = library(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Crimson Operative");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(top)), "your next turn");
    turn_of(&mut g, 7, 0);
    assert!(!can(&g, Action::Cast(top)), "too late");
}

#[test]
fn guerrilla_gorilla_hits_noncreatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Guerrilla Gorilla");
    let ring = put(&mut g, 1, "Sol Ring");
    let robot = put(&mut g, 1, "Ornithopter");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    act(&mut g, Action::Activate(a, 0));
    let o = object_targets(&g);
    assert!(
        o.contains(&ring) && o.contains(&anthem) && !o.contains(&robot) && o.len() == 2,
        "{o:?}"
    );
    run(&mut g, want(vec![at(ring)]));
    assert_eq!((zone(&g, ring), zone(&g, a)), (Zone::Graveyard, Zone::Graveyard));
    let b = put(&mut g, 1, "Guerrilla Gorilla");
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Activate(b, 0)), "only as a sorcery");
}

#[test]
fn super_strength_pumps_and_wards() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Super Strength");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (6, 6));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let m = hand(&mut g, 1, "Murder");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(m));
    let mut asked = false;
    run(&mut g, |g| {
        asked |= matches!(g.pending, Pending::Decide(1)) && can(g, Action::No);
        want(vec![at(b), Action::No])(g)
    });
    assert!(asked, "ward {{1}} is theirs to pay");
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn pensive_professor_increments_and_draws() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pensive Professor");
    let e = hand(&mut g, 0, "Lightning Bolt");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(e));
    run(&mut g, want(vec![face(1)]));
    assert_eq!(
        (plus(&g, p), hand_len(&g, 0)),
        (1, h),
        "1 is more than its power 0"
    );
    let e = hand(&mut g, 0, "Lightning Bolt");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(e));
    run(&mut g, want(vec![face(1)]));
    assert_eq!(
        (plus(&g, p), hand_len(&g, 0)),
        (1, h - 1),
        "1 isn't more than 1 or 3"
    );
}

#[test]
fn flashback_gives_flashback() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Flashback");
    act(&mut g, Action::Cast(c));
    let o = object_targets(&g);
    assert!(o.contains(&b) && !o.contains(&bear));
    run(&mut g, want(vec![at(b)]));
    act(&mut g, Action::CastFlashback(b));
    run(&mut g, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 37]);
    assert_eq!(zone(&g, b), Zone::Exile);
}

#[test]
fn hardened_academic_discards_for_lifelink_and_grows() {
    let mut g = game2();
    let a = put(&mut g, 0, "Hardened Academic");
    let x = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::ActivateWith(a, 0, x));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert!(g.keywords(a).has(Keywords::LIFELINK));
    assert_eq!(plus(&g, a), 0, "nothing left the graveyard");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Flashback");
    cast_with(&mut g, c, want(vec![at(x)]));
    act(&mut g, Action::CastFlashback(x));
    act(&mut g, face(1));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&theirs));
        at(b)
    });
    assert_eq!(plus(&g, b), 1);
}

#[test]
fn colossus_drains_then_cycles_the_hand() {
    let mut g = multi(3);
    let c = hand(&mut g, 0, "Colossus of the Blood Age");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 37, 37]);
    for n in [0usize, 2] {
        let mut g = game2();
        let c = put(&mut g, 0, "Colossus of the Blood Age");
        let keep = hand(&mut g, 0, "Sol Ring");
        let x = [hand(&mut g, 0, "Island"), hand(&mut g, 0, "Forest")];
        let m = hand(&mut g, 0, "Murder");
        let h = hand_len(&g, 0) - 1;
        cast_with(&mut g, m, |g| {
            let l = g.legal_actions();
            let mut w = vec![at(c)];
            w.extend(x.iter().take(n).map(|&x| Action::Discard(x)));
            w.push(Action::No);
            *w.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
        });
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(zone(&g, keep), Zone::Hand);
        assert_eq!(hand_len(&g, 0), h + 1, "{n} discarded, {n} plus one drawn");
        assert_eq!(x.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count(), n);
    }
    // An empty hand still draws the one.
    let mut g = game2();
    let c = put(&mut g, 1, "Colossus of the Blood Age");
    for x in g.players[1].hand.clone() {
        g.move_card(x, Zone::Library);
    }
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, want(vec![at(c)]));
    assert_eq!(hand_len(&g, 1), 1);
}

#[test]
fn stress_dream_burns_and_picks_one_of_two() {
    for shoot in [true, false] {
        let mut g = game2();
        let b = shoot.then(|| put(&mut g, 1, "Serra Angel"));
        let low = library(&mut g, 0, "Island");
        let top = library(&mut g, 0, "Forest");
        let c = hand(&mut g, 0, "Stress Dream");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let mut w = vec![Action::Pick(low)];
            if let Some(b) = b {
                w.insert(0, at(b));
            }
            *w.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
        });
        if let Some(b) = b {
            assert_eq!(zone(&g, b), Zone::Graveyard);
        }
        assert_eq!(zone(&g, low), Zone::Hand);
        assert_eq!(g.players[0].library.first(), Some(&top), "on the bottom");
    }
}

#[test]
fn ascendant_dustspeaker_grows_another_and_exiles() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ascendant Dustspeaker");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![b]);
        at(b)
    });
    assert_eq!(plus(&g, b), 1);
    let x = graveyard(&mut g, 1, "Island");
    let y = graveyard(&mut g, 0, "Island");
    let mut offered = vec![];
    let mut guard = 0;
    while zone(&g, x) != Zone::Exile {
        guard += 1;
        assert!(guard < 50);
        let a = if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(&g);
            at(x)
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    assert!(offered.contains(&y));
    assert_eq!(g.step, Step::BeginCombat);
    assert_eq!(zone(&g, y), Zone::Graveyard);
}

#[test]
fn cost_of_brilliance_draws_drains_and_grows() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Cost of Brilliance");
    cast_with(&mut g, c, want(vec![face(1), at(b)]));
    assert_eq!(hand_len(&g, 1), h + 2);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(plus(&g, b), 1);
    let mut g = game2();
    let c = hand(&mut g, 0, "Cost of Brilliance");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![face(0)]));
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 38), "no creature needed");
}

#[test]
fn unsubtle_mockery_burns_and_surveils() {
    let mut g = game2();
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Unsubtle Mockery");
    act(&mut g, Action::Cast(c));
    let top = library(&mut g, 0, "Island");
    run(&mut g, want(vec![at(b), Action::Yes]));
    assert_eq!(zone(&g, top), Zone::Graveyard, "surveilled away");
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn oracles_restoration_pumps_draws_and_gains() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Oracle's Restoration");
    assert!(!can(&g, Action::Cast(c)), "a creature you control");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(theirs), at(b)]));
    assert_eq!((g.power(b), g.toughness(b), g.power(theirs)), (3, 3, 2));
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h, 41));
}

#[test]
fn grapple_with_death_destroys_an_artifact_or_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let r = put(&mut g, 1, "Sol Ring");
    let e = put(&mut g, 1, "Glorious Anthem");
    for x in [b, r] {
        let c = hand(&mut g, 0, "Grapple with Death");
        act(&mut g, Action::Cast(c));
        assert!(object_targets(&g).contains(&x) && !object_targets(&g).contains(&e));
        run(&mut g, want(vec![at(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn stadium_tidalmage_may_loot_on_enter_and_attack() {
    for yes in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Stadium Tidalmage");
        let y = g.players[0].graveyard.len();
        act(&mut g, Action::Cast(c));
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.players[0].graveyard.len(), y + yes as usize);
        let mut g = game2();
        let c = put(&mut g, 0, "Stadium Tidalmage");
        let (y, h) = (g.players[0].graveyard.len(), hand_len(&g, 0));
        attack(&mut g, &[c]);
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.players[0].graveyard.len(), y + yes as usize);
        assert_eq!(hand_len(&g, 0), h);
    }
}

#[test]
fn casey_jones_vigilante_draws_now_and_discards_at_your_upkeep() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Casey Jones, Vigilante");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    let y = g.players[0].graveyard.len();
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].graveyard.len(), y, "not at the opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].graveyard.len(), y + 3);
    let y = y + 3;
    turn_of(&mut g, 7, 0);
    assert_eq!(g.players[0].graveyard.len(), y, "once");
}

#[test]
fn april_draws_for_the_damage_then_discards() {
    let mut g = game2();
    let a = put(&mut g, 0, "April, Reporter of the Weird");
    let r = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, r, want(vec![at(a)]));
    let (h, y) = (hand_len(&g, 0), g.players[0].graveyard.len());
    attack(&mut g, &[a]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 36);
    assert_eq!(hand_len(&g, 0), h + 4 - 1);
    assert_eq!(g.players[0].graveyard.len(), y + 1);
}

#[test]
fn death_in_the_family_exiles_a_cheap_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let k = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Death in the Family");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&k));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Exile);
}

#[test]
fn casey_jones_jury_rig_may_take_an_artifact() {
    for take in [true, false] {
        let mut g = game2();
        let deep = library(&mut g, 0, "Sol Ring");
        let bear = library(&mut g, 0, "Grizzly Bears");
        let ring = library(&mut g, 0, "Sol Ring");
        library(&mut g, 0, "Island");
        library(&mut g, 0, "Forest");
        let c = hand(&mut g, 0, "Casey Jones, Jury-Rig Justiciar");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            assert!(!can(g, Action::Pick(bear)) && !can(g, Action::Pick(deep)));
            want(vec![if take { Action::Pick(ring) } else { Action::No }])(g)
        });
        assert_eq!(zone(&g, ring), if take { Zone::Hand } else { Zone::Library });
        assert_eq!(g.players[0].library.last(), Some(&deep), "the rest on the bottom");
    }
}

#[test]
fn skateboard_taps_and_hastens() {
    let mut g = game2();
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Skateboard");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(ring)]));
    assert!(g.obj(ring).tapped);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn jennika_brings_a_mutant_and_plainscycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Jennika, Bad Apple Big Sister");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let m = tokens(&g, 0, "Mutant");
    assert_eq!(m.len(), 1);
    assert_eq!(
        (g.power(m[0]), g.toughness(m[0]), g.colors_of(m[0])),
        (2, 2, [false, false, false, true, false])
    );
    let c = hand(&mut g, 0, "Jennika, Bad Apple Big Sister");
    let island = library(&mut g, 0, "Island");
    let (h, n) = (hand_len(&g, 0), count_in_hand(&g, "Plains"));
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(island)));
        yes_or_first(g)
    });
    assert_eq!((hand_len(&g, 0), count_in_hand(&g, "Plains")), (h, n + 1));
}

fn count_in_hand(g: &Game, name: &str) -> usize {
    g.players[0]
        .hand
        .iter()
        .filter(|&&x| g.def_of(x).name == name)
        .count()
}

#[test]
fn pain_101_returns_the_creature_this_turn() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pain 101");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, want(vec![at(b)]));
    let back = named(&g, 1, "Grizzly Bears");
    assert_eq!(back.len(), 1, "under its owner's control");
    assert!(g.obj(back[0]).tapped && !g.keywords(back[0]).has(Keywords::DEATHTOUCH));
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, want(vec![at(back[0])]));
    assert!(
        named(&g, 1, "Grizzly Bears").is_empty(),
        "a new object: no trigger"
    );
}

#[test]
fn guac_pizza_pumps_untaps_and_feeds() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Guac & Marshmallow Pizza");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b), g.obj(b).tapped), (4, 4, false));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((zone(&g, c), life(&g)[0]), (Zone::Graveyard, 43));
}

#[test]
fn epf_point_squad_grows_with_your_other_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "EPF Point Squad");
    cast_with(&mut g, c, first);
    assert_eq!(plus(&g, c), 0, "not itself");
    let b = hand(&mut g, 0, "Birds of Paradise");
    cast_with(&mut g, b, first);
    assert_eq!(plus(&g, c), 1);
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(plus(&g, c), 1);
}

#[test]
fn clachan_festival_makes_kithkin() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Clachan Festival");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Kithkin").len(), 2);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    let k = tokens(&g, 0, "Kithkin");
    assert_eq!(k.len(), 3);
    assert_eq!(
        (g.power(k[0]), g.toughness(k[0]), g.colors_of(k[0])),
        (1, 1, [true, false, false, false, true])
    );
}

#[test]
fn protective_response_destroys_an_attacker_with_convoke() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Angel");
    let idle = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 1, "Protective Response");
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Cast(c)), "nobody attacks");
    let mut g2 = game2();
    let a2 = put(&mut g2, 0, "Serra Angel");
    let idle2 = put(&mut g2, 0, "Grizzly Bears");
    let c2 = hand(&mut g2, 1, "Protective Response");
    attack(&mut g2, &[a2]);
    act(&mut g2, Action::PassPriority);
    act(&mut g2, Action::Cast(c2));
    assert_eq!(object_targets(&g2), vec![a2]);
    run(&mut g2, want(vec![at(a2)]));
    assert_eq!(
        (zone(&g2, a2), zone(&g2, idle2)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(
        (zone(&g, a), zone(&g, idle)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    // Convoke: two creatures and one Plains.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let a = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Protective Response");
    attack(&mut g, &[a]);
    assert!(!can(&g, Action::Cast(c)), "one land isn't enough");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert!(can(&g, Action::Cast(c)), "two creatures help");
}

// Four seats: the choice points at seat 2 from seat 0.

/// Every seat's life is 40 but for these.
fn lives(g: &Game, changed: &[(usize, i32)]) {
    let mut want = vec![40; g.n_players()];
    for &(p, l) in changed {
        want[p] = l;
    }
    assert_eq!(life(g), want);
}

#[test]
fn four_players_impossible_choice() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Impossible Choice");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, want(vec![at(b)]));
    let n: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Officer").len()).collect();
    assert_eq!((zone(&g, b), n), (Zone::Graveyard, vec![0, 0, 2, 0]));
    let c = hand(&mut g, 0, "Impossible Choice");
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(life(&g), vec![38; 4], "each player");
    assert_eq!(
        (0..4).map(|p| hand_len(&g, p)).collect::<Vec<_>>(),
        vec![h[0] + 1, h[1], h[2], h[3]]
    );
}

#[test]
fn four_players_hallway_heckler() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Hallway Heckler // Vicious Verse");
    g.become_prepared(c);
    act(&mut g, Action::CastOmen(c));
    assert!(
        (1..4).all(|p| can(&g, face(p))) && !can(&g, face(0)),
        "any opponent"
    );
    run(&mut g, want(vec![face(2)]));
    lives(&g, &[(2, 39)]);
}

#[test]
fn four_players_way_of_the_warlord() {
    let mut g = multi(4);
    let b = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Way of the Warlord");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let j = tokens(&g, 0, "Jace")[0];
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, want(vec![face(2), at(b)]));
    lives(&g, &[(2, 38)]);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn four_players_colossus() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Colossus of the Blood Age");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 37, 37, 37]);
}

#[test]
fn four_players_cost_of_brilliance() {
    let mut g = multi(4);
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let b = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cost of Brilliance");
    cast_with(&mut g, c, want(vec![face(2), at(b)]));
    lives(&g, &[(2, 38)]);
    assert_eq!(
        (0..4).map(|p| hand_len(&g, p)).collect::<Vec<_>>(),
        vec![h[0], h[1], h[2] + 2, h[3]]
    );
    assert_eq!(plus(&g, b), 1);
}

#[test]
fn four_players_april() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "April, Reporter of the Weird");
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    lives(&g, &[(2, 38)]);
    assert_eq!(
        (0..4).map(|p| hand_len(&g, p)).collect::<Vec<_>>(),
        vec![h[0] + 1, h[1], h[2], h[3]]
    );
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn four_players_crimson_operative() {
    let mut g = multi(4);
    let top = library(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Crimson Operative");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    for turn in 4..8 {
        let seat = (turn as usize - 3) % 4;
        advance(&mut g, |g| {
            g.turn == turn && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.active, seat);
        assert!(can(&g, Action::Cast(top)), "turn {turn}");
    }
    advance(&mut g, |g| {
        g.turn == 8 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::Cast(top)), "your next turn has ended");
}

#[test]
fn four_players_casey_jones_vigilante() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Casey Jones, Vigilante");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    for x in g.players[0].hand.clone().into_iter().skip(5) {
        g.move_card(x, Zone::Library);
    }
    for turn in 4..7 {
        advance(&mut g, |g| g.turn == turn && g.step == Step::Main1);
        assert!(g.players[0].graveyard.is_empty(), "turn {turn} is an opponent's");
        assert_eq!(hand_len(&g, 0), 5);
    }
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    assert_eq!(g.players[0].graveyard.len(), 3);
}

#[test]
fn four_players_opponents_permanents() {
    for name in ["Bat'leth", "Constable Odo", "Memory Trap"] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let b: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                assert!(b.iter().all(|&x| can(g, at(x))) && !can(g, at(mine)), "{name}");
            }
            want(vec![Action::Mode(0), at(b[1])])(g)
        });
        let hit = |x: ObjId| zone(&g, x) != Zone::Battlefield || g.obj(x).stun == 2;
        assert_eq!((hit(b[0]), hit(b[1]), hit(b[2])), (false, true, false), "{name}");
    }
}

#[test]
fn four_players_needs_of_the_many() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Birds of Paradise");
    let c = hand(&mut g, 0, "The Needs of the Many");
    act(&mut g, Action::CastWith(c, b));
    settle(&mut g);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    advance(&mut g, |g| g.pending == Pending::Priority(2));
    act(&mut g, Action::Cast(bolt));
    assert!(!can(&g, face(0)) && can(&g, face(1)) && can(&g, face(3)));
}

// ---- Token sweep Y3 ----

/// Plays on, with no attacks or blocks, to seat `q`'s turn `turn`, at its first main phase. Unlike
/// `turn_of` it plays the turns in between, so "until end of turn" really ends.
fn play_to(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// The only `name` token `p` controls.
fn token_of(g: &Game, p: usize, name: &str) -> ObjId {
    let t = tokens(g, p, name);
    assert_eq!(t.len(), 1, "one {name}");
    t[0]
}

/// Its power, toughness and colours.
fn looks(g: &Game, x: ObjId) -> (i32, i32, [bool; 5]) {
    (g.power(x), g.toughness(x), g.colors_of(x))
}

#[test]
fn gaseous_anomaly_draws_two_and_becomes_a_planet() {
    let mut g = game2();
    let c = put(&mut g, 0, "Gaseous Anomaly");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    let p = token_of(&g, 0, "New Planet");
    assert!(g.obj(p).tapped && g.types_of(p).land && g.has_subtype(p, "Planet"));
}

#[test]
fn prudent_fateseer_reviews_and_pumps_once_a_turn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Prudent Fateseer // Peer Review");
    cast_with(&mut g, c, first);
    assert!(g.is_prepared(c));
    assert_eq!(g.power(c), 1);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert!(!g.is_prepared(c));
    let t = token_of(&g, 0, "Cadet");
    assert_eq!(looks(&g, t), (3, 2, [false; 5]));
    assert_eq!((g.power(c), g.toughness(c)), (2, 4));
    assert_eq!(g.power(theirs), 2);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!((g.power(c), g.power(t)), (2, 3), "only once each turn");
    play_to(&mut g, 4, 1);
    assert_eq!((g.power(c), g.power(t)), (1, 2));
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, opt, first);
    assert_eq!((g.power(c), g.power(t)), (2, 3), "a scry, on another turn");
}

#[test]
fn celebrate_the_mountain_king_four_players_exiles_up_to_one_each() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Serra Angel");
    let [a, b, c] = [1, 2, 3].map(|p| put(&mut g, p, "Serra Angel"));
    let b2 = put(&mut g, 2, "Grizzly Bears");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    let e = hand(&mut g, 0, "Celebrate the Mountain-king");
    let mut after_b = false;
    act(&mut g, Action::Cast(e));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!l.contains(&at(mine)));
            if l.contains(&at(b)) {
                after_b = true;
                return at(b);
            }
            if after_b {
                assert!(!l.contains(&at(b2)), "one for each opponent");
            }
            // Seat 1 keeps everything.
            return *[at(c), Action::No]
                .iter()
                .find(|x| l.contains(x))
                .unwrap_or(&l[0]);
        }
        *l.iter().find(|&&x| x == Action::Pick(elf)).unwrap_or(&l[0])
    });
    assert_eq!([b, c].map(|x| zone(&g, x)), [Zone::Exile; 2]);
    assert_eq!([mine, a, b2].map(|x| zone(&g, x)), [Zone::Battlefield; 3]);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    let t = token_of(&g, 0, "Human Soldier");
    assert_eq!(looks(&g, t), (1, 1, [true, false, false, false, false]));
    let d = hand(&mut g, 0, "Break Down");
    cast_with(&mut g, d, want(vec![at(e)]));
    assert_eq!(zone(&g, e), Zone::Graveyard);
    for (p, x) in [(2, b), (3, c)] {
        assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, p));
    }
}

#[test]
fn celebrate_the_mountain_king_makes_no_soldier_for_a_land() {
    let mut g = game2();
    let land = hand(&mut g, 0, "Island");
    let e = hand(&mut g, 0, "Celebrate the Mountain-king");
    cast_with(&mut g, e, want(vec![Action::Pick(land)]));
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert!(tokens(&g, 0, "Human Soldier").is_empty());
}

#[test]
fn genghis_frog_makes_a_mutagen_for_each_mutant() {
    let mut g = game2();
    let made = |g: &Game| tokens(g, 0, "Mutagen").len();
    let c = hand(&mut g, 0, "Genghis Frog");
    cast_with(&mut g, c, first);
    assert_eq!(made(&g), 1, "itself");
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(made(&g), 1, "not a Mutant");
    // The Commando is a Mutant that makes one of its own.
    let m = hand(&mut g, 0, "Crustacean Commando");
    cast_with(&mut g, m, first);
    assert_eq!(made(&g), 3);
}

#[test]
fn return_to_the_sewers_lets_the_owner_choose_of_4() {
    for top in [true, false] {
        let mut g = multi(4);
        let b = put(&mut g, 2, "Grizzly Bears");
        let c = hand(&mut g, 0, "Return to the Sewers");
        let mut asked = false;
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            if can(g, at(b)) {
                return at(b);
            }
            if format!("{:?}", g.decision).contains("Tuck") {
                assert_eq!(g.pending, Pending::Decide(2), "its owner");
                asked = true;
                return if top { Action::Yes } else { Action::No };
            }
            first(g)
        });
        assert!(asked);
        let lib = &g.players[2].library;
        assert_eq!(if top { lib.last() } else { lib.first() }, Some(&b));
        token_of(&g, 0, "Mutagen");
        for p in 1..4 {
            assert!(tokens(&g, p, "Mutagen").is_empty());
        }
    }
}

#[test]
fn mouser_foundry_makes_robots_coming_and_going() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mouser Foundry");
    cast_with(&mut g, c, first);
    let r = token_of(&g, 0, "Robot");
    assert_eq!(looks(&g, r), (1, 1, [false; 5]));
    assert!(g.types_of(r).artifact);
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(b)]));
    assert_eq!((zone(&g, c), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(tokens(&g, 0, "Robot").len(), 2);
}

// ---- Token lane T4 ----

#[test]
fn the_sentry_gives_a_chosen_opponent_the_void_of_4() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "The Sentry, Golden Guardian");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = g.legal_actions();
            return face(2);
        }
        first(g)
    });
    assert_eq!(offered, vec![face(1), face(2), face(3)]);
    let v = token_of(&g, 2, "The Void");
    for p in [0, 1, 3] {
        assert!(tokens(&g, p, "The Void").is_empty());
    }
    assert_eq!(looks(&g, v), (5, 5, [false, false, true, false, false]));
    let both = Keywords::FLYING.with(Keywords::INDESTRUCTIBLE);
    assert!(g.types_of(v).legendary && g.keywords(v).has(both));
    assert!(g.keywords(c).has(both.with(Keywords::VIGILANCE)));
    play_to(&mut g, 5, 2);
    while g.pending != Pending::DeclareAttackers(2) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::FinishAttacks), "it attacks if able");
    for q in [0, 1, 3] {
        assert!(
            can(&g, Action::AttackPlayer(v, q)),
            "whoever its controller likes"
        );
    }
    act(&mut g, Action::AttackPlayer(v, 3));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 40, 40, 35]);
}

#[test]
fn eternal_student_leaves_two_inklings_at_instant_speed() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Eternal Student");
    let onboard = put(&mut g, 0, "Eternal Student");
    assert!(!can(&g, Action::Activate(onboard, 0)), "from the graveyard only");
    play_to(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(zone(&g, c), Zone::Exile, "part of the cost");
    settle(&mut g);
    let t = tokens(&g, 0, "Inkling");
    assert_eq!(t.len(), 2);
    for x in t {
        assert_eq!(looks(&g, x), (1, 1, [true, false, true, false, false]));
        assert!(g.keywords(x).has(Keywords::FLYING));
    }
}

#[test]
fn artistic_process_modes_of_4() {
    let setup = || {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let angel = put(&mut g, 2, "Serra Angel");
        let c = hand(&mut g, 0, "Artistic Process");
        (g, mine, theirs, angel, c)
    };
    let (mut g, mine, theirs, angel, c) = setup();
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Battlefield));

    let (mut g, _, theirs, angel, c) = setup();
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!((zone(&g, angel), g.obj(angel).damage), (Zone::Battlefield, 2));
    assert_eq!(life(&g), vec![40; 4]);

    let (mut g, _, theirs, _, c) = setup();
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Battlefield));
    let t = token_of(&g, 0, "Elemental");
    assert_eq!(looks(&g, t), (3, 3, [false, true, false, true, false]));
    assert!(g.keywords(t).has(Keywords::FLYING.with(Keywords::HASTE)));
    play_to(&mut g, 4, 1);
    assert!(g.keywords(t).has(Keywords::FLYING) && !g.keywords(t).has(Keywords::HASTE));
}

#[test]
fn mutable_explorer_finds_a_tapped_mutavault() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mutable Explorer");
    cast_with(&mut g, c, first);
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Elf"));
    let m = token_of(&g, 0, "Mutavault");
    assert!(g.obj(m).tapped && g.types_of(m).land && !g.types_of(m).creature);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(looks(&g, m), (2, 2, [false; 5]));
    assert!(g.types_of(m).land && g.has_subtype(m, "Goblin"));
    play_to(&mut g, 4, 1);
    assert!(!g.types_of(m).creature && g.obj(m).tapped);
    play_to(&mut g, 5, 0);
    assert!(!g.obj(m).tapped);
}
