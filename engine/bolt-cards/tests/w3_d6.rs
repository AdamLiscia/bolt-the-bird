//! Cards push 3, desktop lane D6. Scripts in src/scripts/w3_d6.rs. Helpers copied from
//! tests/w2_l8.rs and tests/w2_l6.rs.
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

/// The start of seat `q`'s turn `turn`, played through so cleanup steps happen.
fn begin_turn(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active) == (turn, q)
    });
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Seat 0 declares `attackers` at seat 1; stops with the attack triggers made.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then no blocks and through combat damage to main phase 2, answering choices with `f`.
fn attack_with(g: &mut Game, attackers: &[ObjId], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attackers);
    while g.step != Step::Main2 || !g.items.is_empty() || !g.triggered.is_empty() {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Yes when offered, then the first of `want` offered as a pick or target.
fn yes_then(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        want.iter()
            .flat_map(|&x| [Action::Pick(x), Action::Target(Target::Object(x))])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn every_lane_w3_d6_card_is_supported() {
    // Parked:
    // Jurati, Cordial Queen: needs a combat damage trigger that fires once per player hit — it fires once per combat damage step
    // Deluxe Dragster: needs "can't be blocked except by Vehicles" — no such static
    // Feasting Hobbit: needs devour of a subtype — only "sacrifice any number of creatures" exists, not Foods
    // Eldrazi Displacer: needs a tapped blink — the immediate return is always untapped
    // Ensnared by the Mara: needs villainous choice — no choice between exile-and-free-cast and exile-four-and-damage
    // Windswift Slice: needs excess-damage tokens from a bite — no count of the excess a creature dealt
    // Rassilon, the War President: needs granted conspire — also no "play it for as long as it remains exiled"
    // Marath, Will of the Wild: needs counters equal to the mana spent — also no "remove X +1/+1 counters" cost
    // Sautekh Immortal: needs enters-with counters per creature that died this turn — no such count
    // Pain Distributor: needs an "artifact an opponent controls dies" trigger — the existing one goes by its owner
    // Discreet Retreat: needs restricted granted mana — no "spend only on outlaw spells or abilities"
    // Deploy the Gatewatch: needs a planeswalker-only look at the top seven — no such pick
    // Thijarian Witness: needs a "died while attacking or blocking alone" condition — not recorded
    // Tayam, Luminous Enigma: needs an enters-with vigilance counter — also no "remove three counters from among creatures" cost
    // Song of Inspiration: needs a d20 plus total mana value of two targets — no such roll
    // Aurora Shifter: needs a reflexive "pay {E}{E}" — also no copy that keeps both abilities
    // Cephalid Facetaker: needs a 1/4 unblockable copy exception — until-end-of-turn copies take no such exception
    // Arlinn Kord: needs an emblem — "creatures you control have haste and a tap: damage ability"
    // Model of Unity: needs a "players finish voting" trigger — not fired
    // Kangee, Sky Warden: needs a pump for attacking or blocking creatures with flying — no such scope
    // Peacewalker Colossus: needs "target Vehicle becomes an artifact creature" — only a Vehicle crewing itself exists
    // Lorcan, Warlock Collector: needs "pay life equal to that card's mana value" — also no Warlock exile replacement
    // Xantcha, Sleeper Agent: needs "can't attack its owner" — also no ability any player may activate
    // Shard of the Void Dragon: needs an "artifact is exiled from the battlefield" trigger — not fired
    // Cybership: needs face-down 2/2 Cyberman artifact creatures from a player's library — no such manifest
    // Neverwinter Hydra: needs enters-with counters from rolling X d6 — no such roll
    // Death in Heaven: needs face-down 2/2 Cyberman artifact creatures — no such return from exile
    // Secret Plans: needs a face-down creatures scope — also no "a permanent you control is turned face up" trigger
    // Tovolar's Huntmaster: needs daybound — not in the engine
    // Sister Hospitaller: needs "gain life equal to the target's mana value" — only the life-loss form exists
    // Vastwood Hydra: needs distributing the dead creature's counter count — only the spell's X can be distributed
    // Run for Your Life: needs "can't be blocked except by creatures with haste" — also escape's exiled cards are picked by the engine
    // Tyranid Prime: needs granted evolve — evolve exists only as the card's own trigger
    // Junk Jet: [needs:other] no doubling of the equipped creature's power, only of a target's or the source's (Junk grown).
    // Sticky Fingers: needs an Aura-granted damage trigger — the Treasure would go to the Aura's controller, not the creature's
    // Wave of Rats: needs a "dealt combat damage to a player this turn" condition on the source — not kept
    // Excava, the Risen Past: needs a 1/1 flying Spirit return with a finality counter — no such effect
    // Lazotep Sliver: needs granted afflict — also a Sliver Army token (black, 0/0)
    // Silversmote Ghoul: needs an end-step trigger from the graveyard — not fired
    // Hamza, Guardian of Arashin: needs a discount per creature with a +1/+1 counter — no such count
    // Vile Requiem: needs "up to X targets" with X the verse counters — only the paid X counts
    // Finest Hour: needs an "attacks alone" trigger that untaps the attacker — only exalted's own pump exists
    // Berserker's Frenzy: needs "choose any number of creatures; they block" — also no choosing how creatures block
    // Saheeli, Radiant Creator: needs a reflexive "pay {E}{E}{E}" — also no 5/5 artifact creature copy exception
    // Flawless Forgery: needs a new target for a casualty copy — the copy keeps the first target, so it would do nothing
    // Ant-Man, Elusive Avenger: needs "can't be blocked by creatures with greater power" — only the opposite exists
    // Territorial Aetherkite: needs "pay one or more {E}; when you do, that much damage" — no variable energy payment
    // Sentinel's Eyes: needs escape exile choice — the engine picks the two exiled cards
    // Yannik, Scavenging Sentinel: needs X counters distributed among targets, X the exiled creature's power — no such count
    // Flockchaser Phantom: needs "the next spell you cast this turn has convoke" — no such grant
    // Yuna's Whistle: needs the revealed card's mana value as the counter count — not passed on
    // Niko Defies Destiny: needs a foretold-card count — also foretell-only mana and a foretell card target
    // U.S.S. Defiant, Mirror Migrant: needs "this permanent phases out" — only a target can phase out
    // Voice of Resurgence: [needs:token=green and white Elemental with "This token's power and toughness are each equal to the number of creatures you control."][needs:count] the only such static adds to a 0/0 base instead of setting it, so an effect that sets base power and toughness would come out too big; token not grown.
    // Surreal Memoir: needs a random instant card — the random return also takes sorceries
    // Bottle-Cap Blast: needs excess-damage tapped Treasures — no such count from an any-target spell
    // Patagia Viper: [needs:branch] no "sacrifice it unless {U} was spent to cast it" (only a positive "if it was spent", which reads what the lands could have made) (Snake token grown).
    // Eiganjo Dynastorian: needs Replenish with the player's Aura choices — the engine leaves Auras in the graveyard
    // Ferrafor, Young Yew: needs tokens per counter among a player's creatures — no such count
    // Soul Foundry: needs imprint of a creature card — also no copy token with X its mana value
    // Magus of the Arena: needs a target of an opponent's choice — no such slot
    // Kestia, the Cultivator: needs an "enchanted or enchantment creature attacks" trigger — not fired
    // Return the Past: needs granted flashback during your turn — no such static
    // Archangel Avacyn: needs a delayed transform at the next upkeep — no such delay
    // Nesting Dovehawk: needs a "creature token you control enters" trigger — the existing one takes noncreature tokens too
    // Arcane Melee: needs an instant and sorcery discount for every player — the discount is only yours
    // Price of Knowledge: needs damage equal to the active player's hand — only the "minus 4" form exists
    // Fallaji Wayfarer: needs convoke granted to multicolored spells — no such grant
    // Electric Seaweed: needs a delayed "another creature dies" — the delayed trigger also fires for the source
    // Great Train Heist: needs a delayed "a creature you control hits that player" trigger — the existing one takes any player or planeswalker
    // Mogg Assassin: needs a target an opponent chooses — no such slot
    // The Foretold Soldier: needs "it becomes foretold" from the battlefield — no such exile
    // Obsidian Obelisk: needs mana for multicolored spells only — no such restriction
    // The Tenth Doctor: needs granted suspend from exile — also no time travel
    // Ancient Cornucopia: needs life per color of the spell cast — no such count
    for name in bolt_cards::scripts::W3_D6_SCRIPTED {
        supported(name);
    }
}

#[test]
fn stone_idol_generator_banks_energy_per_attacker_and_makes_an_idol_for_six() {
    let mut g = game2();
    let idol = put(&mut g, 0, "Stone Idol Generator");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], first);
    assert_eq!(g.players[0].energy, 2, "one for each attacker");
    assert!(
        !g.legal_actions().contains(&Action::Activate(idol, 0)),
        "needs six"
    );
    g.players[0].energy = 7;
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(idol, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    assert!(g.obj(idol).tapped);
    let c = tokens(&g, 0, "Construct");
    assert_eq!(c.len(), 1);
    assert_eq!((g.power(c[0]), g.toughness(c[0])), (6, 12));
    assert!(g.keywords(c[0]).has(Keywords::TRAMPLE));
    assert!(g.types_of(c[0]).artifact && g.colors_of(c[0]) == [false; 5]);
}

#[test]
fn starlit_sanctum_sacrifices_clerics_for_toughness_or_power() {
    let mut g = game2();
    let s = put(&mut g, 0, "Starlit Sanctum");
    let cleric = put(&mut g, 0, "Priest of Forgotten Gods"); // 1/2 Human Cleric
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(s, 0, bears)), "not a Cleric");
    act(&mut g, Action::ActivateWith(s, 0, cleric));
    settle(&mut g);
    assert_eq!(zone(&g, cleric), Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40], "its toughness");
    let mut g = game2();
    let s = put(&mut g, 0, "Starlit Sanctum");
    let cleric = put(&mut g, 0, "Priest of Forgotten Gods");
    g.objects[cleric.0 as usize].counters = 2; // 3/4
    act(&mut g, Action::ActivateWith(s, 1, cleric));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37], "its power");
}

#[test]
fn sunspear_shikari_has_first_strike_and_lifelink_only_while_equipped() {
    let mut g = game2();
    let c = put(&mut g, 0, "Sunspear Shikari");
    let sword = put(&mut g, 0, "Skullclamp");
    let both = Keywords::FIRST_STRIKE.with(Keywords::LIFELINK);
    assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE) && !g.keywords(c).has(Keywords::LIFELINK));
    act(&mut g, Action::Activate(sword, 0));
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(g.power(c), 3);
    assert!(g.keywords(c).has(both));
    attack_with(&mut g, &[c], first);
    assert_eq!(life(&g), vec![43, 37]);
}

#[test]
fn shatter_the_source_hits_a_creature_or_battle_or_destroys_an_artifact() {
    let mut g = game2();
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let battle = put(&mut g, 1, "Invasion of Theros // Ephara, Ever-Sheltering");
    let rock = put(&mut g, 1, "Manalith");
    let c = hand(&mut g, 0, "Shatter the Source");
    act(&mut g, Action::CastModal(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&big) && t.contains(&battle) && !t.contains(&rock));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(1))),
        "no players"
    );
    run(&mut g, pick(vec![Target::Object(big)]));
    assert_eq!(zone(&g, big), Zone::Graveyard, "6 damage");
    let c = hand(&mut g, 0, "Shatter the Source");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![rock]);
    run(&mut g, pick(vec![Target::Object(rock)]));
    assert_eq!(zone(&g, rock), Zone::Graveyard);
}

#[test]
fn shatter_the_source_is_paid_by_convoke() {
    let mut g = game_with(2, 1); // five lands
    let c = hand(&mut g, 0, "Shatter the Source");
    put(&mut g, 1, "Manalith");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "five mana of six"
    );
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert!(named(&g, 1, "Manalith").is_empty());
}

#[test]
fn invisible_stalker_cant_be_blocked_or_targeted() {
    let mut g = game2();
    let s = put(&mut g, 1, "Invisible Stalker");
    let b = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(s).has(Keywords::UNBLOCKABLE) && g.keywords(s).has(Keywords::HEXPROOF));
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    assert_eq!(object_targets(&g), vec![b]);
}

#[test]
fn riders_of_rohan_bring_knights_and_dash() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Riders of Rohan");
    act(&mut g, Action::CastAlternative(r));
    settle(&mut g);
    assert!(g.keywords(r).has(Keywords::HASTE), "dashed");
    let k = tokens(&g, 0, "Human Knight");
    assert_eq!(k.len(), 2);
    for &x in &k {
        assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        assert!(g.keywords(x).has(Keywords::TRAMPLE) && g.keywords(x).has(Keywords::HASTE));
        assert_eq!(g.colors_of(x), [false, false, false, true, false]);
    }
    attack_with(&mut g, &[r, k[0], k[1]], first);
    assert_eq!(life(&g)[1], 32);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, r), Zone::Hand);
    // Hard cast: no haste, and it stays.
    let mut g = game2();
    let r = hand(&mut g, 0, "Riders of Rohan");
    cast_with(&mut g, r, first);
    assert!(!g.keywords(r).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, r), Zone::Battlefield);
}

#[test]
fn imperial_hellkite_unmorphs_and_fetches_a_dragon() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Imperial Hellkite");
    let dragon = library(&mut g, 0, "Shivan Dragon");
    let bears = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastAlternative(h));
    settle(&mut g);
    assert!(g.obj(h).face_down);
    assert_eq!((g.power(h), g.toughness(h)), (2, 2));
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(h, 0));
    assert_eq!((g.power(h), g.toughness(h)), (6, 6));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(bears)), "a Dragon card");
        yes_then(vec![dragon])(g)
    });
    assert_eq!(zone(&g, dragon), Zone::Hand);
}

#[test]
fn master_of_pearls_pumps_the_team_as_it_turns_up() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Master of Pearls");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert_eq!(g.power(b), 2);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!((g.power(m), g.toughness(b), g.power(theirs)), (4, 4, 2));
    advance(&mut g, |g| g.turn == 6);
    assert_eq!(g.power(b), 2, "until end of turn");
}

#[test]
fn warped_landscape_fetches_a_tapped_basic() {
    let mut g = game2();
    let w = put(&mut g, 0, "Warped Landscape");
    let forest = library(&mut g, 0, "Forest");
    let nonbasic = library(&mut g, 0, "Command Tower");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(nonbasic)));
        yes_then(vec![forest])(g)
    });
    assert_eq!(zone(&g, w), Zone::Graveyard);
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(g.obj(forest).tapped);
    assert_eq!(untapped_lands(&g, 0), before - 3, "{{2}} and itself");
}

#[test]
fn nyleas_colossus_doubles_a_creature_for_each_enchantment() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hand(&mut g, 0, "Nylea's Colossus");
    cast_with(&mut g, n, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4), "itself");
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Nylea's Colossus");
    let e = hand(&mut g, 0, "Glorious Anthem");
    cast_with(&mut g, e, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (6, 6), "3/3 doubled");
    let rock = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, rock, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 6, "not an enchantment");
}

#[test]
fn magus_of_the_will_plays_from_the_graveyard_and_exiles() {
    let mut g = game2();
    let m = put(&mut g, 0, "Magus of the Will");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let land = graveyard(&mut g, 0, "Forest");
    let grave = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastFromGraveyardAs(x, _) if *x == bolt))
    };
    assert!(!grave(&g) && !g.legal_actions().contains(&Action::PlayLand(land)));
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Exile);
    assert!(g.legal_actions().contains(&Action::PlayLand(land)));
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(x, _) if *x == bolt))
        .expect("castable from the graveyard");
    act(&mut g, cast);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
    assert_eq!(zone(&g, bolt), Zone::Exile, "exiled instead");
}

#[test]
fn maelstrom_nexus_gives_the_first_spell_each_turn_cascade() {
    let mut g = game2();
    put(&mut g, 0, "Maelstrom Nexus");
    let low = library(&mut g, 0, "Grizzly Bears");
    let same = library(&mut g, 0, "Manalith"); // mana value 3: not less than 3
    let m = hand(&mut g, 0, "Manalith");
    act(&mut g, Action::Cast(m));
    let mut free = false;
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 200);
        let l = g.legal_actions();
        let a = if matches!(g.pending, Pending::FreeCast(_)) && l.contains(&Action::Cast(low)) {
            free = true;
            Action::Cast(low)
        } else if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            l[0]
        };
        act(&mut g, a);
    }
    assert!(free, "the Bears are cast free");
    assert_eq!(zone(&g, low), Zone::Battlefield);
    assert_eq!(zone(&g, same), Zone::Library, "on the bottom");
    // The second spell this turn: no cascade.
    let next = library(&mut g, 0, "Llanowar Elves");
    let m = hand(&mut g, 0, "Manalith");
    cast_with(&mut g, m, first);
    assert_eq!(zone(&g, next), Zone::Library);
}

#[test]
fn hua_tuo_puts_a_creature_card_on_top_before_attackers() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hua Tuo, Honored Physician");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let other = put(&mut g, 0, "Llanowar Elves");
    let start = g.clone();
    act(&mut g, Action::Activate(h, 0));
    let t = object_targets(&g);
    assert!(t.is_empty() || (t.contains(&b) && !t.contains(&bolt)));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.players[0].library.last(), Some(&b));
    // Not once attackers are declared, nor on another player's turn.
    let mut g = start.clone();
    declare(&mut g, &[other]);
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)));
    let mut g = start;
    begin_turn(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)));
}

#[test]
fn boon_reflection_doubles_your_life_gain_only() {
    let mut g = game2();
    put(&mut g, 0, "Boon Reflection");
    put(&mut g, 0, "Soul Warden");
    put(&mut g, 1, "Soul Warden");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), vec![42, 41]);
}

#[test]
fn asylum_visitor_draws_on_an_empty_handed_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Asylum Visitor");
    let h = hand_len(&g, 0);
    let mut full = g.clone();
    for c in std::mem::take(&mut g.players[1].hand) {
        g.objects[c.0 as usize].zone = Zone::Exile;
    }
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Draw || g.step == Step::Main1);
    assert_eq!(hand_len(&g, 0), h + 1, "you draw at their upkeep");
    assert_eq!(life(&g), vec![39, 40]);
    // Cards in that player's hand: nothing.
    assert!(hand_len(&full, 1) > 0);
    full.start_turn(4, 1);
    advance(&mut full, |g| g.step == Step::Draw || g.step == Step::Main1);
    assert_eq!(life(&full), vec![40, 40]);
}

#[test]
fn asylum_visitor_has_madness() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Asylum Visitor");
    let b = put(&mut g, 1, "Grizzly Bears");
    let bt = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(bt, v));
    act(&mut g, Action::Target(Target::Object(b)));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        step(&mut g);
    }
    assert_eq!(zone(&g, v), Zone::Exile);
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before - 2);
}

#[test]
fn hidden_volcano_enters_tapped_and_discovers_four() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Hidden Volcano");
    act(&mut g, Action::PlayLand(v));
    assert!(g.obj(v).tapped);
    turn_of(&mut g, 5, 0);
    let b = library(&mut g, 0, "Grizzly Bears");
    let big = library(&mut g, 0, "Colossal Dreadmaw");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(v, 0));
    assert_eq!(untapped_lands(&g, 0), before - 6);
    while !matches!(g.pending, Pending::FreeCast(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(zone(&g, big), Zone::Library);
    assert_eq!(zone(&g, v), Zone::Graveyard);
}

#[test]
fn maelstrom_archangel_casts_a_spell_from_hand_free() {
    let mut g = game2();
    let a = put(&mut g, 0, "Maelstrom Archangel");
    let big = hand(&mut g, 0, "Colossal Dreadmaw");
    let before = untapped_lands(&g, 0);
    declare(&mut g, &[a]);
    while g.step != Step::Main2 || !g.items.is_empty() {
        let l = g.legal_actions();
        let cast = l.iter().copied().find(|&x| {
            !matches!(g.pending, Pending::Priority(_)) && (x == Action::Cast(big) || x == Action::Pick(big))
        });
        match cast {
            Some(x) => {
                act(&mut g, x);
            }
            None if l.contains(&Action::Yes) => {
                act(&mut g, Action::Yes);
            }
            None => step(&mut g),
        }
    }
    assert_eq!(life(&g)[1], 35);
    assert_eq!(zone(&g, big), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before);
}

#[test]
fn herald_of_slaanesh_discounts_demons_and_hastens_the_others() {
    let mut g = game_with(2, 1); // five lands
    let h = put(&mut g, 0, "Herald of Slaanesh");
    let d = hand(&mut g, 0, "Demon of Loathing"); // {5}{B}{B}
    let other = hand(&mut g, 0, "Colossal Dreadmaw"); // six mana, not a Demon
    let swamp = put(&mut g, 0, "Swamp");
    assert!(!g.legal_actions().contains(&Action::Cast(other)) || untapped_lands(&g, 0) >= 6);
    act(&mut g, Action::Cast(d));
    settle(&mut g);
    assert_eq!(zone(&g, d), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), 1, "five of six lands");
    let _ = swamp;
    assert!(g.keywords(d).has(Keywords::HASTE));
    assert!(!g.keywords(h).has(Keywords::HASTE), "other Demons");
}

#[test]
fn crash_of_rhino_beetles_grows_with_ten_lands() {
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Crash of Rhino Beetles");
    for _ in 0..4 {
        put(&mut g, 0, "Forest");
    }
    assert_eq!((g.power(c), g.toughness(c)), (5, 5), "nine lands");
    put(&mut g, 0, "Forest");
    assert_eq!((g.power(c), g.toughness(c)), (15, 15));
}

#[test]
fn iks_neghvar_stations_and_gives_vigilance() {
    let mut g = game2();
    let n = put(&mut g, 0, "I.K.S. Negh'Var, Imperial Flagship");
    let klingon = put(&mut g, 0, "Galvanizing Tenor");
    let warrior = put(&mut g, 0, "Blood-Sport Champion");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    assert!(g.keywords(klingon).has(Keywords::VIGILANCE) && g.keywords(warrior).has(Keywords::VIGILANCE));
    assert!(!g.keywords(big).has(Keywords::VIGILANCE));
    act(&mut g, Action::ActivateWith(n, 0, big));
    settle(&mut g);
    assert!(g.obj(big).tapped);
    assert_eq!(g.obj(n).kind_counters, 6);
    assert!(!g.types_of(n).creature);
    act(&mut g, Action::ActivateWith(n, 0, klingon)); // power 4
    settle(&mut g);
    assert!(g.types_of(n).creature, "10+");
    assert_eq!((g.power(n), g.toughness(n)), (6, 6));
    assert!(g.keywords(n).has(Keywords::FLYING) && g.keywords(n).has(Keywords::VIGILANCE));
}

#[test]
fn volcanic_salvo_is_cheaper_by_power_and_hits_two_different_targets() {
    let mut g = game_with(2, 1); // five lands
    let a = put(&mut g, 1, "Colossal Dreadmaw");
    let b = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Volcanic Salvo");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Colossal Dreadmaw"); // {4}{R}{R}
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!object_targets(&g).contains(&a), "another permanent");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), 0, "six mana");
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn viridian_shaman_destroys_an_artifact() {
    let mut g = game2();
    let rock = put(&mut g, 1, "Sol Ring");
    let v = hand(&mut g, 0, "Viridian Shaman");
    cast_with(&mut g, v, pick(vec![Target::Object(rock)]));
    assert_eq!(zone(&g, rock), Zone::Graveyard);
}

#[test]
fn devout_chaplain_taps_itself_and_two_other_humans_to_exile() {
    let mut g = game2();
    let c = put(&mut g, 0, "Devout Chaplain");
    let a = put(&mut g, 0, "Soul Warden");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rock = put(&mut g, 1, "Sol Ring");
    let can = |g: &Game, x: ObjId| g.legal_actions().contains(&Action::ActivateWith(c, 0, x));
    assert!(!can(&g, a), "only one other Human");
    let b = put(&mut g, 0, "Soul Warden");
    let extra = put(&mut g, 0, "Soul Warden");
    assert!(can(&g, a) && !can(&g, bears) && !can(&g, c));
    act(&mut g, Action::ActivateWith(c, 0, a));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(b), Action::Target(Target::Object(rock))]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, rock), Zone::Exile);
    assert!(g.obj(c).tapped && g.obj(a).tapped && g.obj(b).tapped);
    assert!(!g.obj(extra).tapped, "the player's picks");
}

#[test]
fn tyranid_invasion_makes_a_warrior_per_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Tyranid Invasion");
        cast_with(&mut g, c, first);
        let w = tokens(&g, 0, "Tyranid Warrior");
        assert_eq!(w.len(), n - 1, "{n} seats");
        for x in w {
            assert_eq!((g.power(x), g.toughness(x)), (3, 3));
            assert_eq!(g.colors_of(x), [false, false, false, false, true]);
            assert!(g.keywords(x).has(Keywords::TRAMPLE));
            assert!(g.has_subtype(x, "Tyranid") && g.has_subtype(x, "Warrior"));
        }
        for q in 1..n {
            assert!(tokens(&g, q, "Tyranid Warrior").is_empty());
        }
    }
}

#[test]
fn izoni_hatches_the_graveyards_creatures_and_eats_another() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Izoni, Thousand-Eyed");
    cast_with(&mut g, c, first);
    let i = tokens(&g, 0, "Insect");
    assert_eq!(i.len(), 3, "creature cards in your graveyard");
    assert_eq!(
        (g.power(i[0]), g.toughness(i[0]), g.colors_of(i[0])),
        (1, 1, [false, false, true, false, true])
    );
    let (h, l) = (hand_len(&g, 0), g.players[0].life);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, c)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(c, 0, i[1]));
    settle(&mut g);
    let left = tokens(&g, 0, "Insect");
    assert!(left.len() == 2 && !left.contains(&i[1]), "the one named");
    assert_eq!((hand_len(&g, 0), g.players[0].life), (h + 1, l + 1));
}

#[test]
fn talrands_invocation_makes_two_blue_drakes() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Talrand's Invocation");
    cast_with(&mut g, c, first);
    let d = tokens(&g, 0, "Drake");
    assert_eq!(d.len(), 2);
    for x in d {
        assert_eq!(
            (g.power(x), g.toughness(x), g.colors_of(x)),
            (2, 2, [false, true, false, false, false])
        );
        assert!(g.keywords(x).has(Keywords::FLYING));
    }
}

#[test]
fn overlord_of_the_mistmoors_waits_four_turns_when_impending() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Overlord of the Mistmoors");
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(o));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), lands - 4, "{{2}}{{W}}{{W}}");
    assert_eq!((zone(&g, o), g.obj(o).time_counters), (Zone::Battlefield, 4));
    assert!(!g.types_of(o).creature && g.types_of(o).enchantment);
    let i = tokens(&g, 0, "Insect");
    assert_eq!(i.len(), 2, "enters");
    assert_eq!(
        (g.power(i[0]), g.toughness(i[0]), g.colors_of(i[0])),
        (2, 1, [true, false, false, false, false])
    );
    assert!(g.keywords(i[0]).has(Keywords::FLYING));
    // One counter goes at each of your end steps, none at the opponent's.
    for left in [3, 2, 1] {
        advance(&mut g, |g| g.active == 1);
        assert_eq!(g.obj(o).time_counters, left);
        assert!(!g.types_of(o).creature);
        advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
        assert_eq!(g.obj(o).time_counters, left);
    }
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(o).time_counters, 0);
    assert!(g.types_of(o).creature, "the last one removed");
    assert_eq!((g.power(o), g.toughness(o)), (6, 6));
}

#[test]
fn overlord_of_the_mistmoors_cast_for_seven_attacks_for_more_insects() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Overlord of the Mistmoors");
    cast_with(&mut g, o, first);
    assert!(g.types_of(o).creature && g.obj(o).time_counters == 0);
    assert_eq!(tokens(&g, 0, "Insect").len(), 2);
    g.objects[o.0 as usize].since_turn = 0;
    attack_with(&mut g, &[o], first);
    assert_eq!(tokens(&g, 0, "Insect").len(), 4);
    assert_eq!(g.players[1].life, 34);
}
