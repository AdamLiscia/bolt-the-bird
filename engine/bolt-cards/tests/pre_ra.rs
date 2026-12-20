//! NL Commander precons, lane RA. Scripts in src/scripts/pre_ra.rs. Helpers copied from
//! tests/pre_qa.rs.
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
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

/// A second draw this turn (the draw step was the first), as tests/trc_ta.rs.
fn second_draw(g: &mut Game) {
    let sailor = put(g, 0, "Spectral Sailor");
    act(g, Action::Activate(sailor, 0));
    settle(g);
}

// Lane RA parks (what bolt-core lacks): Titania's Chosen (a trigger on any player's green spell),
// Razorjaw Oni (a static scope for every black creature), Reiver Demon (destroy all nonartifact,
// nonblack creatures, no regeneration), Grim Flowering (draw per creature card in your graveyard),
// Congregate (target player gains per creature on the battlefield), Timberwatch Elf (+X/+X per Elf
// on the battlefield; only "you control" exists), Righteous Cause (any creature attacks), Avatar of
// Woe (cost reduction for ten creature cards in all graveyards), Whirlwind (destroy all fliers),
// Silklash Spider (X damage to each flier), Voice of All (protection from its own chosen color),
// Masked Admirers (a graveyard trigger on casting a creature spell), Fresh Meat (creatures put
// into your graveyard this turn; only "died this turn" exists), Wolfbriar Elemental, Lightkeeper of
// Emeria and Joraga Warcaller (per-kick effects for multikicker), Hunting Triad (reinforce),
// Poison the Cup (an "if foretold" condition), Shared Trauma and Alliance of Arms (join forces
// mill / tokens; only the draw exists), Sulfurous Blast (cast-in-main-phase condition), Corpse
// Augur (X counts creature cards only; the existing effect counts every card), Polymorphist's Jest
// (the existing recipe doesn't make them blue Frogs), Tribute to the Wild (each opponent
// sacrifices an artifact or enchantment). The engine would choose: Nullmage Shepherd, Voice of the
// Woods and Selesnya Evangel (`tap_untapped` taps the first N untapped creatures for the player).
// (Lane RE grew their four tokens and scripted Storm Herd, Penumbra Spider, Gargoyle Castle and
// Gwyllion Hedge-Mage.)
// Lane RE parks (what bolt-core lacks): Dauthi Horror ("can't be blocked by white creatures"),
// Mercurial Chemister (damage equal to the discarded card's mana value), Arashi, the Sky Asunder
// and Tornado Elemental (X / 6 damage to each creature with flying only; Tornado also assigns as
// though unblocked), Dread Cacodemon (destroy all creatures your opponents control, then tap your
// other creatures), Elderfang
// Venom (a scope for attacking Elves you control), Miara, Thorn of the Glade (pay {1} and 1 life as
// one cost), Eyeblight Massacre (non-Elf -2/-2; only the X version exists), Shaman of the Pack
// (target opponent loses life per Elf you control), Rhys the Exiled (life per Elf you control; a
// sacrifice-an-Elf cost), Immaculate Magistrate (counters per Elf you control), Lys Alana Scarblade
// (discard-an-Elf cost; -X/-X per Elf), Stitch Together (threshold changes the destination),
// Golden Ratio (draw per different power), Voice of Many (draw per opponent with fewer
// creatures), Sylvan Messenger (every Elf among the top four to hand), Kaseto, Orochi Archmage
// (can't-be-blocked grant plus a Snake-only pump), Slipstream Eel (attack only if the defender
// controls an Island), Basandra, Battle Seraph (no spells during combat for every player; "attacks
// this turn if able"), Dragon Whelp (sacrifice after four activations this turn), Haunted Fengraf
// (a random creature card from your graveyard), Drove of Elves (P/T per green permanent),
// Praetor's Counsel (whole graveyard to hand; no maximum hand size), Cobra Trap (its trap
// condition), Orim's Thunder (kicked damage equal to the destroyed permanent's mana value), Vish
// Kal (counters equal to the sacrificed creature's power; -1/-1 per counter removed), Grazilaxx
// ("becomes blocked" bounce), Port of Karfell (mill, then a creature card from your graveyard onto
// the battlefield tapped), Forgotten Creation (discard your hand, then draw that many), Guardian
// Augmenter (a commander-creature scope), Wren's Run Packmaster (champion), Sigil Captain (an
// "if it's 1/1" enters trigger), Footbottom Feast (any number of creature cards onto your library),
// Ruthless Winnower (each upkeep, that player sacrifices a non-Elf), Prowess of the Fair (a
// nontoken-Elf-to-your-graveyard trigger), Spawning Kraken (a subtype-list combat-damage trigger
// and a 9/9 Kraken token), Extractor Demon (a trigger on any other creature leaving), Magus of the
// Abyss (each upkeep, that player's chosen nonartifact creature), Desecrator Hag (return the
// greatest-power creature card), Syphon Flesh (a token per creature sacrificed), Abomination of
// Llanowar (a count of Elf cards in your graveyard), Cultivator of Blades (other attackers get +X/+X
// by its power), Brawn (a static from your graveyard), Clone Legion (copy each creature a target
// player controls), Deekah, Fractal Theorist (a Fractal with counters equal to the spell's mana
// value; a creature-token target), Mana-Charged Dragon (join forces mana; only the draw exists),
// Wrexial (cast from the damaged player's graveyard), Svogthos (an animated land with a P/T count),
// Novijen (counters on each creature that entered this turn; only the green version exists),
// Harbinger of the Tides (flash for {2} more), Fertilid (a target player searches for a basic
// land), Roots of Wisdom (a land-or-Elf return, else draw).
// (Kazandu Tuskcaller and Acorn Catapult now make the green `elephant_3_3_green` and
// `squirrel_1_1_green` tokens: cards push 2, lane L1.)

#[test]
fn every_lane_pre_ra_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_RA_SCRIPTED {
        supported(name);
    }
    // Keyword-only, supported with no script now that they are in the pool.
    supported("Thornweald Archer");
    supported("Deadly Recluse");
}

#[test]
fn ravenous_chupacabra_destroys_only_an_opponents_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ravenous Chupacabra");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(t.contains(&theirs) && !t.contains(&mine), "{t:?}");
        }
        pick(vec![Target::Object(theirs)])(g)
    });
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    assert_eq!(named(&g, 0, "Grizzly Bears"), vec![mine]);
}

#[test]
fn izzet_chronarch_returns_an_instant_from_your_graveyard() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Izzet Chronarch");
    cast_with(&mut g, c, pick(vec![Target::Object(bolt)]));
    assert!(g.players[0].hand.contains(&bolt));
}

#[test]
fn merchant_of_secrets_draws_a_card() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Merchant of Secrets");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn gravedigger_may_return_a_creature_card() {
    for yes in [true, false] {
        let mut g = game2();
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Gravedigger");
        cast_with(&mut g, c, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.players[0].hand.contains(&bears), yes);
    }
}

#[test]
fn troll_ascetic_has_hexproof_and_regenerates() {
    let mut g = game2();
    let t = put(&mut g, 0, "Troll Ascetic");
    assert!(g.keywords(t).has(Keywords::HEXPROOF));
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    murder(&mut g, t, first);
    assert_eq!(named(&g, 0, "Troll Ascetic"), vec![t], "regenerated");
}

#[test]
fn essence_warden_gains_for_any_other_creature() {
    let mut g = game2();
    put(&mut g, 0, "Essence Warden");
    let a = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, a, first);
    assert_eq!(life(&g)[0], 41);
    turn_of(&mut g, 4, 1);
    let b = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], 42, "an opponent's creature too");
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn moss_diamond_and_foul_orchard_enter_tapped() {
    let set = set("CMD").unwrap();
    let d = &set.defs[cid("Moss Diamond")];
    assert!(d.enters_tapped);
    assert_eq!(
        d.mana.as_ref().map(|m| m.colors),
        Some([false, false, false, false, true])
    );
    let o = &set.defs[cid("Foul Orchard")];
    assert!(o.enters_tapped);
    assert_eq!(
        o.mana.as_ref().map(|m| m.colors),
        Some([false, false, true, false, true])
    );
}

#[test]
fn nantuko_husk_sacrifices_for_two() {
    let mut g = game2();
    let h = put(&mut g, 0, "Nantuko Husk");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(h, 0, bear));
    settle(&mut g);
    assert_eq!(g.power(h), 4);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn elderfang_ritualist_returns_another_elf_when_it_dies() {
    let mut g = game2();
    let r = put(&mut g, 0, "Elderfang Ritualist");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    murder(&mut g, r, pick(vec![Target::Object(elf)]));
    assert!(g.players[0].hand.contains(&elf));
    assert!(!g.players[0].hand.contains(&r));
}

#[test]
fn golgari_findbroker_returns_a_permanent_card() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Golgari Findbroker");
    cast_with(&mut g, c, pick(vec![Target::Object(ring)]));
    assert!(g.players[0].hand.contains(&ring));
}

#[test]
fn monk_realist_destroys_an_enchantment() {
    let mut g = game2();
    let pride = put(&mut g, 1, "Pride of the Perfect");
    let c = hand(&mut g, 0, "Monk Realist");
    cast_with(&mut g, c, pick(vec![Target::Object(pride)]));
    assert_eq!(g.obj(pride).zone, Zone::Graveyard);
}

#[test]
fn shadowmage_infiltrator_may_draw_on_combat_damage() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Shadowmage Infiltrator");
        assert!(g.keywords(s).has(Keywords::FEAR));
        let before = g.players[0].hand.len();
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        act(&mut g, Action::Attack(s));
        act(&mut g, Action::FinishAttacks);
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::Decide(_) => {
                    if yes {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(life(&g)[1], 39);
        assert_eq!(g.players[0].hand.len(), before + usize::from(yes), "yes={yes}");
    }
}

#[test]
fn nephalia_drownyard_mills_three() {
    let mut g = game2();
    let l = put(&mut g, 0, "Nephalia Drownyard");
    let lib = g.players[1].library.len();
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].library.len(), lib - 3);
    assert!(g.obj(l).tapped);
}

#[test]
fn havenwood_battleground_sacrifices_for_two_green() {
    let mut g = game2();
    let l = put(&mut g, 0, "Havenwood Battleground");
    let d = g.def_of(l);
    assert!(d.enters_tapped);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2);
    assert!(pool.iter().all(|m| m.colors[4]));
}

#[test]
fn vows_of_flight_and_wildness_pump_grant_and_stop_attacks_on_you() {
    for (name, n, k) in [
        ("Vow of Flight", 4, Keywords::FLYING),
        ("Vow of Wildness", 5, Keywords::TRAMPLE),
    ] {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        let v = hand(&mut g, 0, name);
        cast_with(&mut g, v, pick(vec![Target::Object(bears)]));
        assert_eq!((g.power(bears), g.toughness(bears)), (n, n), "{name}");
        assert!(g.keywords(bears).has(k), "{name}");
        turn_of(&mut g, 4, 1);
        let mut guard = 0;
        while g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 200, "{name}: stuck at {:?}", g.pending);
            if matches!(g.pending, Pending::DeclareAttackers(_)) {
                assert!(!g.legal_actions().contains(&Action::Attack(bears)), "{name}");
            }
            step(&mut g);
        }
        assert_eq!(life(&g)[0], 40, "{name}: never attacked");
    }
}

#[test]
fn celestial_force_gains_three_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Celestial Force");
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g)[0], 43, "an opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g)[0], 46, "your upkeep");
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn unnerve_makes_each_opponent_discard_two() {
    let mut g = game_n(3);
    for p in 1..3 {
        for _ in 0..3 {
            hand(&mut g, p, "Grizzly Bears");
        }
    }
    let before: Vec<usize> = (0..3).map(|p| g.players[p].hand.len()).collect();
    let u = hand(&mut g, 0, "Unnerve");
    cast_with(&mut g, u, first);
    assert_eq!(g.players[0].hand.len(), before[0]);
    assert_eq!(g.players[1].hand.len(), before[1] - 2);
    assert_eq!(g.players[2].hand.len(), before[2] - 2);
}

#[test]
fn grixis_panorama_fetches_a_grixis_basic_tapped() {
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let swamp = g.add_card(0, cid("Swamp"), Zone::Library);
    let l = put(&mut g, 0, "Grixis Panorama");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(forest)));
        if l.contains(&Action::Pick(swamp)) {
            Action::Pick(swamp)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(g.obj(swamp).zone, Zone::Battlefield);
    assert!(g.obj(swamp).tapped);
}

#[test]
fn pride_of_the_perfect_gives_elves_two_power() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Pride of the Perfect");
    assert_eq!((g.power(elf), g.toughness(elf)), (3, 1));
    assert_eq!(g.power(bear), 2);
}

#[test]
fn dark_hatchling_destroys_a_nonblack_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let black = put(&mut g, 1, "Dark Hatchling");
    let c = hand(&mut g, 0, "Dark Hatchling");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&black));
        }
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn fallen_angel_sacrifices_for_two_one() {
    let mut g = game2();
    let a = put(&mut g, 0, "Fallen Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(a, 0, bear));
    settle(&mut g);
    assert_eq!((g.power(a), g.toughness(a)), (5, 4));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn molten_slagheap_stores_and_releases_black_or_red() {
    let mut g = game2();
    let l = put(&mut g, 0, "Molten Slagheap");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    let d = g.def_of(l);
    assert_eq!(d.activated.len(), 11);
    assert_eq!(d.activated[2].remove_kind_counters, 2);
    assert!(d.activated[1]
        .ability
        .effects
        .iter()
        .all(|e| *e == bolt_core::Effect::AddManaEither(bolt_core::Color::Black, bolt_core::Color::Red)));
}

#[test]
fn mind_flayer_steals_a_creature_while_you_control_it() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mind Flayer");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).controller, 0);
    murder(&mut g, c, first);
    assert_eq!(g.obj(bear).controller, 1, "back when the Flayer leaves");
}

#[test]
fn lhurgoyf_counts_creature_cards_in_all_graveyards() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lhurgoyf");
    assert_eq!((g.power(l), g.toughness(l)), (0, 1));
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 1, "Lightning Bolt");
    assert_eq!((g.power(l), g.toughness(l)), (2, 3));
}

#[test]
fn lumbering_falls_becomes_a_hexproof_three_three() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lumbering Falls");
    assert!(g.def_of(l).enters_tapped);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.types_of(l).creature && g.types_of(l).land);
    assert_eq!((g.power(l), g.toughness(l)), (3, 3));
    assert!(g.keywords(l).has(Keywords::HEXPROOF));
}

#[test]
fn nemesis_of_reason_mills_the_defending_player_ten() {
    let mut g = multi(3);
    let n = put(&mut g, 0, "Nemesis of Reason");
    let before: Vec<usize> = (0..3).map(|p| g.players[p].library.len()).collect();
    attack(&mut g, n, 2);
    assert_eq!(g.players[2].library.len(), before[2] - 10);
    assert_eq!(g.players[1].library.len(), before[1]);
    assert_eq!(g.players[0].library.len(), before[0]);
}

#[test]
fn memory_erosion_mills_the_caster_two() {
    let mut g = game2();
    put(&mut g, 0, "Memory Erosion");
    turn_of(&mut g, 4, 1);
    let before = (g.players[0].library.len(), g.players[1].library.len());
    let b = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[1].library.len(), before.1 - 2);
    assert_eq!(g.players[0].library.len(), before.0);
}

#[test]
fn symbiotic_wurm_leaves_seven_insects() {
    let mut g = game2();
    let w = put(&mut g, 0, "Symbiotic Wurm");
    murder(&mut g, w, first);
    let insects: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(insects.len(), 7);
    assert!(insects.iter().all(|&x| g.power(x) == 1 && g.toughness(x) == 1));
}

#[test]
fn elven_ambush_and_promenade_make_an_elf_warrior_per_elf() {
    for name in ["Elven Ambush", "Elvish Promenade"] {
        let mut g = game2();
        put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 0, "Elvish Mystic");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Llanowar Elves");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 2, "{name}");
    }
}

#[test]
fn imperious_perfect_pumps_elves_and_makes_elf_warriors() {
    let mut g = game2();
    let p = put(&mut g, 0, "Imperious Perfect");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(g.power(elf), 2);
    assert_eq!(g.power(p), 2, "other Elves only");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let tok: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(tok.len(), 1);
    assert_eq!(g.power(tok[0]), 2, "the lord pumps the token");
}

#[test]
fn eyeblight_cullers_dies_into_three_elf_warriors_and_mills_three() {
    let mut g = game2();
    let c = put(&mut g, 0, "Eyeblight Cullers");
    let lib = g.players[0].library.len();
    murder(&mut g, c, first);
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 3);
    assert_eq!(g.players[0].library.len(), lib - 3);
}

#[test]
fn death_mutation_destroys_and_makes_saprolings_by_mana_value() {
    let mut g = game2();
    let w = put(&mut g, 1, "Symbiotic Wurm");
    let c = hand(&mut g, 0, "Death Mutation");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(w))) {
            Action::Target(Target::Object(w))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 8);
}

#[test]
fn twinblade_assassins_draws_only_if_a_creature_died() {
    for died in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Twinblade Assassins");
        if died {
            let b = put(&mut g, 1, "Grizzly Bears");
            murder(&mut g, b, first);
        }
        let n = g.players[0].hand.len();
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        assert_eq!(g.players[0].hand.len(), n + usize::from(died), "died={died}");
    }
}

#[test]
fn wellwisher_gains_one_per_elf_on_the_battlefield() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wellwisher");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Llanowar Elves");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn oni_of_wild_places_returns_a_red_creature_each_upkeep() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oni of Wild Places");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(o).has(Keywords::HASTE));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "not red");
    assert!(g.players[0].hand.contains(&o), "the only red creature");
}

#[test]
fn creeping_tar_pit_becomes_an_unblockable_three_two() {
    let mut g = game2();
    let l = put(&mut g, 0, "Creeping Tar Pit");
    assert!(g.def_of(l).enters_tapped);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.types_of(l).creature && g.types_of(l).land);
    assert_eq!((g.power(l), g.toughness(l)), (3, 2));
    assert!(g.keywords(l).has(Keywords::UNBLOCKABLE));
}

#[test]
fn quandrix_cultivator_may_fetch_a_forest_or_island_untapped() {
    let mut g = game2();
    let mountain = g.add_card(0, cid("Mountain"), Zone::Library);
    let island = g.add_card(0, cid("Island"), Zone::Library);
    let c = hand(&mut g, 0, "Quandrix Cultivator");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(mountain)));
        if l.contains(&Action::Pick(island)) {
            Action::Pick(island)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(island).zone, Zone::Battlefield);
    assert!(!g.obj(island).tapped);
}

#[test]
fn spawnwrithe_copies_itself_on_combat_damage() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spawnwrithe");
    attack(&mut g, s, 1);
    assert_eq!(life(&g)[1], 38);
    let copies = tokens(&g, 0, "Spawnwrithe");
    assert_eq!(copies.len(), 1);
}

#[test]
fn elvish_skysweeper_destroys_only_a_flier() {
    let mut g = game2();
    let s = put(&mut g, 0, "Elvish Skysweeper");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let bird = put(&mut g, 1, "Fallen Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(s, 0, fodder));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&bear));
        }
        pick(vec![Target::Object(bird)])(g)
    });
    assert_eq!(g.obj(bird).zone, Zone::Graveyard);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
}

#[test]
fn lys_alana_huntmaster_may_make_an_elf_warrior_per_elf_spell() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Lys Alana Huntmaster");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, elf, if yes { yes_or_first } else { no_or_first });
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, yes_or_first);
        assert_eq!(
            g.permanents(0).filter(|&x| g.is_token(x)).count(),
            usize::from(yes)
        );
    }
}

#[test]
fn hornet_nest_makes_an_insect_per_damage() {
    let mut g = game2();
    let n = put(&mut g, 0, "Hornet Nest");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(n)]));
    let ins: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(ins.len(), 3);
    assert!(ins
        .iter()
        .all(|&x| g.keywords(x).has(Keywords::FLYING) && g.keywords(x).has(Keywords::DEATHTOUCH)));
}

#[test]
fn desolation_twin_makes_a_ten_ten_on_cast() {
    let mut g = game_with(2, 3);
    let c = hand(&mut g, 0, "Desolation Twin");
    cast_with(&mut g, c, first);
    let tok: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(tok.len(), 1);
    assert_eq!((g.power(tok[0]), g.toughness(tok[0])), (10, 10));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

/// The cards offered as picks at the first decision after casting `card`.
fn offered_picks(g: &mut Game, card: ObjId) -> Vec<String> {
    act(g, Action::Cast(card));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(g, Action::PassPriority);
    }
    let mut picks: Vec<String> = g
        .legal_actions()
        .iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(g.def_of(*c).name.clone()),
            _ => None,
        })
        .collect();
    picks.sort();
    picks
}

#[test]
fn harald_may_take_an_elf_or_warrior_from_the_top_five() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Harald, King of Skemfar");
    for name in [
        "Sol Ring",
        "Eyeblight Cullers",
        "Llanowar Elves",
        "Island",
        "Grizzly Bears",
    ] {
        g.add_card(0, cid(name), Zone::Library);
    }
    assert_eq!(offered_picks(&mut g, h), ["Eyeblight Cullers", "Llanowar Elves"]);
}

#[test]
fn elvish_rejuvenator_may_put_a_land_from_the_top_five_tapped() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Elvish Rejuvenator");
    let mut forest = None;
    for name in [
        "Sol Ring",
        "Forest",
        "Llanowar Elves",
        "Grizzly Bears",
        "Lightning Bolt",
    ] {
        let c = g.add_card(0, cid(name), Zone::Library);
        if name == "Forest" {
            forest = Some(c);
        }
    }
    let forest = forest.unwrap();
    assert_eq!(offered_picks(&mut g, e), ["Forest"]);
    act(&mut g, Action::Pick(forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
}

#[test]
fn arcanis_draws_three_and_returns_to_hand() {
    let mut g = game2();
    let a = put(&mut g, 0, "Arcanis the Omnipotent");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 3);
    act(&mut g, Action::Activate(a, 1));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&a));
}

#[test]
fn orzhov_guildmage_gains_a_target_and_drains_everyone() {
    let mut g = game_n(3);
    let o = put(&mut g, 0, "Orzhov Guildmage");
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 41]);
    act(&mut g, Action::Activate(o, 1));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 39, 40]);
}

#[test]
fn boros_guildmage_grants_haste_and_first_strike() {
    let mut g = game2();
    let m = put(&mut g, 0, "Boros Guildmage");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    act(&mut g, Action::Activate(m, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::HASTE));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
}

#[test]
fn predator_flagship_grants_flying_then_shoots_fliers() {
    let mut g = game2();
    let p = put(&mut g, 0, "Predator, Flagship");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    act(&mut g, Action::Activate(p, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn fists_of_ironwood_makes_two_saprolings_and_grants_trample() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fists of Ironwood");
    cast_with(&mut g, f, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 2);
}

#[test]
fn evincars_justice_hits_each_creature_and_player() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let wurm = put(&mut g, 0, "Symbiotic Wurm");
    let e = hand(&mut g, 0, "Evincar's Justice");
    cast_with(&mut g, e, no_or_first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(g.def_of(e).kicker.map(|c| c.mana_value()), Some(3));
}

#[test]
fn akromas_vengeance_destroys_artifacts_creatures_and_enchantments() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let pride = put(&mut g, 0, "Pride of the Perfect");
    let land = put(&mut g, 1, "Creeping Tar Pit");
    let a = hand(&mut g, 0, "Akroma's Vengeance");
    cast_with(&mut g, a, first);
    for x in [ring, bear, pride] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
}

#[test]
fn tergrids_shadow_makes_each_player_sacrifice_two() {
    let mut g = game2();
    for p in 0..2 {
        for _ in 0..3 {
            put(&mut g, p, "Grizzly Bears");
        }
    }
    let t = hand(&mut g, 0, "Tergrid's Shadow");
    cast_with(&mut g, t, first);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
}

#[test]
fn fractured_sanity_mills_fourteen_or_four_when_cycled() {
    let mut g = game2();
    let lib = g.players[1].library.len();
    let f = hand(&mut g, 0, "Fractured Sanity");
    cast_with(&mut g, f, first);
    assert_eq!(g.players[1].library.len(), lib - 14);
    let c = hand(&mut g, 0, "Fractured Sanity");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.players[1].library.len(), lib - 18);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn dross_harvester_drains_you_and_gains_on_any_death() {
    let mut g = game2();
    let h = put(&mut g, 0, "Dross Harvester");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bear, first);
    assert_eq!(life(&g)[0], 42);
    murder(&mut g, h, first);
    assert_eq!(life(&g)[0], 44, "itself too");
    let mut g = game2();
    put(&mut g, 0, "Dross Harvester");
    advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
    assert_eq!(life(&g)[0], 36);
}

#[test]
fn crosiss_charm_has_three_modes() {
    let mut g = game2();
    let land = put(&mut g, 1, "Creeping Tar Pit");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    for (mode, victim) in [(0, land), (1, bear), (2, ring)] {
        let c = hand(&mut g, 0, "Crosis's Charm");
        act(&mut g, Action::CastModal(c, mode));
        run(&mut g, pick(vec![Target::Object(victim)]));
        assert_ne!(g.obj(victim).zone, Zone::Battlefield, "mode {mode}");
    }
    assert!(g.players[1].hand.contains(&land));
}

#[test]
fn golgari_guildmage_regrows_for_a_sacrifice_and_adds_counters() {
    let mut g = game2();
    let m = put(&mut g, 0, "Golgari Guildmage");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let dead = graveyard(&mut g, 0, "Symbiotic Wurm");
    act(&mut g, Action::ActivateWith(m, 0, fodder));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert!(g.players[0].hand.contains(&dead));
    act(&mut g, Action::Activate(m, 1));
    run(&mut g, pick(vec![Target::Object(m)]));
    assert_eq!(g.power(m), 3);
}

#[test]
fn duergar_hedge_mage_needs_two_mountains_or_two_plains() {
    // Five of each basic: both triggers.
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let pride = put(&mut g, 1, "Pride of the Perfect");
    let c = hand(&mut g, 0, "Duergar Hedge-Mage");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        for t in [ring, pride] {
            if l.contains(&Action::Target(Target::Object(t))) {
                return Action::Target(Target::Object(t));
            }
        }
        yes_or_first(g)
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(pride).zone, Zone::Graveyard);
    // One of each: neither.
    let mut g = game_with(2, 1);
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Duergar Hedge-Mage");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

#[test]
fn vela_grants_intimidate_and_drains_when_your_creatures_leave() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vela the Night-Clad");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(bear).has(Keywords::INTIMIDATE));
    murder(&mut g, bear, first);
    assert_eq!(life(&g)[1], 39);
    murder(&mut g, v, first);
    assert_eq!(life(&g)[1], 38, "Vela herself");
}

#[test]
fn silumgars_command_bounces_and_shrinks() {
    let mut g = game2();
    let land = put(&mut g, 1, "Creeping Tar Pit");
    let bear = put(&mut g, 1, "Symbiotic Wurm");
    let c = hand(&mut g, 0, "Silumgar's Command");
    assert_eq!(g.def_of(c).modes.len(), 6);
    act(&mut g, Action::CastModal(c, 3)); // modes 2 and 3: bounce, -3/-3
    run(&mut g, pick(vec![Target::Object(land), Target::Object(bear)]));
    assert!(g.players[1].hand.contains(&land));
    assert_eq!(g.power(bear), 4);
}

#[test]
fn bestial_menace_makes_a_snake_a_wolf_and_an_elephant() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Bestial Menace");
    cast_with(&mut g, b, first);
    let mut pts: Vec<(i32, i32)> = g
        .permanents(0)
        .filter(|&x| g.is_token(x))
        .map(|x| (g.power(x), g.toughness(x)))
        .collect();
    pts.sort();
    assert_eq!(pts, vec![(1, 1), (2, 2), (3, 3)]);
}

#[test]
fn attrition_sacrifices_to_destroy_a_nonblack_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Attrition");
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let black = put(&mut g, 1, "Dark Hatchling");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(a, 0, fodder));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&black));
        }
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
}

#[test]
fn serendib_sorcerer_makes_another_creature_zero_two() {
    let mut g = game2();
    let s = put(&mut g, 0, "Serendib Sorcerer");
    let w = put(&mut g, 1, "Symbiotic Wurm");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&s));
        }
        pick(vec![Target::Object(w)])(g)
    });
    assert_eq!((g.power(w), g.toughness(w)), (0, 2));
}

#[test]
fn afterlife_destroys_and_gives_its_controller_a_spirit() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Afterlife");
    cast_with(&mut g, a, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let sp: Vec<ObjId> = g.permanents(1).filter(|&x| g.is_token(x)).collect();
    assert_eq!(sp.len(), 1);
    assert!(g.keywords(sp[0]).has(Keywords::FLYING));
    assert_eq!((g.power(sp[0]), g.toughness(sp[0])), (1, 1));
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 0);
}

// ---- lane RE ----

#[test]
fn storm_herd_makes_a_pegasus_per_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Storm Herd");
    cast_with(&mut g, c, first);
    let p = tokens(&g, 0, "Pegasus");
    assert_eq!(p.len(), 40);
    assert_eq!((g.power(p[0]), g.toughness(p[0])), (1, 1));
    assert!(g.keywords(p[0]).has(Keywords::FLYING));
}

#[test]
fn penumbra_spider_leaves_a_two_four_reach_spider() {
    let mut g = game2();
    let s = put(&mut g, 0, "Penumbra Spider");
    assert!(g.keywords(s).has(Keywords::REACH));
    murder(&mut g, s, first);
    let t = tokens(&g, 0, "Spider");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 4));
    assert!(g.keywords(t[0]).has(Keywords::REACH));
    assert!(g.def_of(t[0]).colors[2]);
}

#[test]
fn gargoyle_castle_sacrifices_for_a_flying_gargoyle() {
    let mut g = game2();
    let l = put(&mut g, 0, "Gargoyle Castle");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let t = tokens(&g, 0, "Gargoyle");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (3, 4));
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
    assert!(g.types_of(t[0]).artifact);
}

#[test]
fn gwyllion_hedge_mage_makes_a_kithkin_and_shrinks_a_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gwyllion Hedge-Mage");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bear))) {
            return Action::Target(Target::Object(bear));
        }
        yes_or_first(g)
    });
    assert_eq!(tokens(&g, 0, "Kithkin Soldier").len(), 1);
    assert_eq!((g.power(bear), g.toughness(bear)), (1, 1));
    // One Plains and one Swamp: neither.
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Gwyllion Hedge-Mage");
    cast_with(&mut g, c, yes_or_first);
    assert!(tokens(&g, 0, "Kithkin Soldier").is_empty());
}

#[test]
fn ambitions_cost_draws_three_for_three_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ambition's Cost");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(life(&g)[0], 37);
}

#[test]
fn furnace_whelp_firebreathes() {
    let mut g = game2();
    let w = put(&mut g, 0, "Furnace Whelp");
    assert!(g.keywords(w).has(Keywords::FLYING));
    for _ in 0..2 {
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
    }
    assert_eq!((g.power(w), g.toughness(w)), (4, 2));
}

#[test]
fn selesnya_guildmage_makes_saprolings_and_pumps_the_team() {
    let mut g = game2();
    let m = put(&mut g, 0, "Selesnya Guildmage");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
    act(&mut g, Action::Activate(m, 1));
    settle(&mut g);
    assert_eq!((g.power(m), g.toughness(m)), (3, 3));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn nevinyrrals_disk_destroys_artifacts_creatures_and_enchantments() {
    let mut g = game2();
    let disk = put(&mut g, 0, "Nevinyrral's Disk");
    assert!(g.def_of(disk).enters_tapped);
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let pride = put(&mut g, 0, "Pride of the Perfect");
    let land = put(&mut g, 1, "Creeping Tar Pit");
    act(&mut g, Action::Activate(disk, 0));
    settle(&mut g);
    for x in [disk, ring, bear, pride] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
}

#[test]
fn shriekmaw_destroys_a_nonblack_nonartifact_creature_even_evoked() {
    for evoke in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 1, "Grizzly Bears");
        let black = put(&mut g, 1, "Fallen Angel");
        let c = hand(&mut g, 0, "Shriekmaw");
        act(
            &mut g,
            if evoke {
                Action::CastAlternative(c)
            } else {
                Action::Cast(c)
            },
        );
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                assert!(!object_targets(g).contains(&black));
            }
            pick(vec![Target::Object(bear)])(g)
        });
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(g.obj(c).zone == Zone::Graveyard, evoke);
    }
}

#[test]
fn necrogenesis_exiles_a_creature_card_for_a_saproling() {
    let mut g = game2();
    let n = put(&mut g, 0, "Necrogenesis");
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Activate(n, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&bolt));
        }
        pick(vec![Target::Object(bears)])(g)
    });
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn biomathematician_makes_and_grows_fractals() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Biomathematician");
    cast_with(&mut g, c, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 1);
    assert_eq!((g.power(f[0]), g.toughness(f[0])), (1, 1));
    let c = hand(&mut g, 0, "Biomathematician");
    cast_with(&mut g, c, first);
    let f = tokens(&g, 0, "Fractal");
    assert_eq!(f.len(), 2);
    let mut p: Vec<i32> = f.iter().map(|&x| g.power(x)).collect();
    p.sort();
    assert_eq!(p, vec![1, 2]);
}

#[test]
fn spike_feeder_moves_counters_and_gains_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Spike Feeder");
    cast_with(&mut g, c, first);
    let s = named(&g, 0, "Spike Feeder")[0];
    assert_eq!(g.power(s), 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(s), g.power(bear)), (1, 3));
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
}

#[test]
fn creeperhulk_makes_your_creature_a_five_five_trampler() {
    let mut g = game2();
    let h = put(&mut g, 0, "Creeperhulk");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&theirs));
        }
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
}

#[test]
fn skemfar_elderhall_shrinks_up_to_one_and_makes_two_elves() {
    let mut g = game2();
    let l = put(&mut g, 0, "Skemfar Elderhall");
    assert!(g.def_of(l).enters_tapped);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&mine));
        }
        pick(vec![Target::Object(theirs)])(g)
    });
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 2);
    // No creature to target: still two Elves.
    let mut g = game2();
    let l = put(&mut g, 0, "Skemfar Elderhall");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 2);
}

#[test]
fn jagged_scar_archers_counts_elves_and_shoots_a_flier() {
    let mut g = game2();
    let a = put(&mut g, 0, "Jagged-Scar Archers");
    put(&mut g, 0, "Elvish Rejuvenator");
    assert_eq!((g.power(a), g.toughness(a)), (2, 2));
    let bear = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Fallen Angel");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&bear));
        }
        pick(vec![Target::Object(angel)])(g)
    });
    assert_eq!(g.obj(angel).damage, 2);
}

#[test]
fn kazandu_tuskcaller_makes_elephants_by_level() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kazandu Tuskcaller");
    assert!(!g.legal_actions().contains(&Action::Activate(k, 1)), "level 0");
    for _ in 0..2 {
        act(&mut g, Action::Activate(k, 0));
        settle(&mut g);
    }
    assert!(!g.legal_actions().contains(&Action::Activate(k, 2)));
    act(&mut g, Action::Activate(k, 1));
    settle(&mut g);
    let e = tokens(&g, 0, "Elephant");
    assert_eq!(e.len(), 1);
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (3, 3));
    assert_eq!(
        g.def_of(e[0]).colors,
        [false, false, false, false, true],
        "a green Elephant"
    );
    let mut g = game_with(2, 7);
    let k = put(&mut g, 0, "Kazandu Tuskcaller");
    for _ in 0..6 {
        act(&mut g, Action::Activate(k, 0));
        settle(&mut g);
    }
    assert!(!g.legal_actions().contains(&Action::Activate(k, 1)));
    act(&mut g, Action::Activate(k, 2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Elephant").len(), 2);
}

#[test]
fn ezuri_regenerates_another_elf_and_pumps_elves() {
    let mut g = game_with(2, 6);
    let e = put(&mut g, 0, "Ezuri, Renegade Leader");
    let elf = put(&mut g, 0, "Elvish Rejuvenator");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(!t.contains(&e) && !t.contains(&bear), "{t:?}");
        }
        pick(vec![Target::Object(elf)])(g)
    });
    murder(&mut g, elf, first);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    act(&mut g, Action::Activate(e, 1));
    settle(&mut g);
    assert_eq!(g.power(e), 5);
    assert!(g.keywords(e).has(Keywords::TRAMPLE));
    assert_eq!(g.power(bear), 2);
}

#[test]
fn akroma_angel_of_fury_morphs_and_has_her_abilities_face_up() {
    let mut g = game_with(2, 7);
    let a = hand(&mut g, 0, "Akroma, Angel of Fury");
    assert!(g.def_of(a).uncounterable);
    act(&mut g, Action::CastAlternative(a));
    settle(&mut g);
    assert!(g.obj(a).face_down);
    assert_eq!((g.power(a), g.toughness(a)), (2, 2));
    act(&mut g, Action::Activate(a, 0));
    assert!(!g.obj(a).face_down);
    assert!(g.keywords(a).has(Keywords::FLYING) && g.keywords(a).has(Keywords::TRAMPLE));
    assert_eq!(g.protection(a), [true, true, false, false, false]);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.power(a), 7);
}

#[test]
fn nivix_guildmage_loots_and_copies_your_instant() {
    let mut g = game2();
    let m = put(&mut g, 0, "Nivix Guildmage");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(m, 1));
    act(&mut g, Action::Target(obj(bolt)));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn etherium_horn_sorcerer_cascades_and_returns_to_hand() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Etherium-Horn Sorcerer");
    act(&mut g, Action::Cast(c));
    for _ in 0..60 {
        if g.legal_actions().contains(&Action::Cast(bears)) {
            act(&mut g, Action::Cast(bears));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            step(&mut g);
        }
    }
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    let s = named(&g, 0, "Etherium-Horn Sorcerer")[0];
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(named(&g, 0, "Etherium-Horn Sorcerer").is_empty());
    assert!(g.players[0]
        .hand
        .iter()
        .any(|&x| g.def_of(x).name == "Etherium-Horn Sorcerer"));
}

#[test]
fn vorosh_may_pay_for_six_counters_on_combat_damage() {
    for yes in [true, false] {
        let mut g = game2();
        let v = put(&mut g, 0, "Vorosh, the Hunter");
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        act(&mut g, Action::Attack(v));
        act(&mut g, Action::FinishAttacks);
        while g.step != Step::Main2 {
            if matches!(g.pending, Pending::Decide(_)) {
                let a = if yes { yes_or_first(&g) } else { no_or_first(&g) };
                act(&mut g, a);
            } else {
                step(&mut g);
            }
        }
        assert_eq!(life(&g)[1], 34);
        assert_eq!(g.power(v), if yes { 12 } else { 6 });
    }
}

#[test]
fn acorn_catapult_gives_the_damaged_player_or_controller_a_squirrel() {
    let mut g = game2();
    let c = put(&mut g, 0, "Acorn Catapult");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
    let sq = tokens(&g, 1, "Squirrel");
    assert_eq!(sq.len(), 1);
    assert_eq!(
        g.def_of(sq[0]).colors,
        [false, false, false, false, true],
        "a green Squirrel"
    );
    g.objects[c.0 as usize].tapped = false;
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).damage, 1);
    assert_eq!(tokens(&g, 1, "Squirrel").len(), 2);
    assert!(tokens(&g, 0, "Squirrel").is_empty());
}

#[test]
fn squallmonger_pings_fliers_and_players_for_any_activator() {
    let mut g = game2();
    let m = put(&mut g, 0, "Squallmonger");
    let angel = put(&mut g, 0, "Fallen Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::Activate(x, 0) if *x == m))
        .expect("seat 1 may activate");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 39]);
    assert_eq!(g.obj(angel).damage, 1);
    assert_eq!(g.obj(bear).damage, 0);
}

#[test]
fn crown_of_skemfar_grows_per_elf_and_returns_from_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Elvish Rejuvenator");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crown of Skemfar");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert!(g.keywords(bear).has(Keywords::REACH));
    put(&mut g, 0, "Elvish Rejuvenator");
    assert_eq!(g.power(bear), 4);
    let c = graveyard(&mut g, 0, "Crown of Skemfar");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&c));
}

#[test]
fn mystifying_maze_exiles_an_attacker_until_the_end_step() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let maze = put(&mut g, 0, "Mystifying Maze");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        step(&mut g);
    }
    act(&mut g, Action::Activate(maze, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(life(&g)[0], 40);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 4);
    let back = named(&g, 1, "Grizzly Bears");
    assert_eq!(back.len(), 1);
    assert!(g.obj(back[0]).tapped);
}
