//! Cards push 3, lane L2. Scripts in src/scripts/w3_l2.rs. Helpers copied from
//! tests/w2_l8.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_lane_w3_l2_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): Indomitable Might (no aura-granted
    // assign-as-though-unblocked), Access Denied (no counter + tokens by that spell's mana value),
    // Xolatoyac (no flood counters), Enter the Avatar State (no until-end-of-turn creature type),
    // Virtue of Strength (mana tripling is every permanent, not basic lands only), Lord of Atlantis
    // (no "other Merfolk", anyone's, scope), Relentless Dead (no pay-{X} reanimate of another
    // Zombie with mana value X), Mirkwood Meditator (no base P/T change on the source), Raging
    // Battle Mouse (no celebration condition), Noble Benefactor (no each-player any-card tutor),
    // Bolt Bend (no cost reduction for controlling power 4 or greater), Devastating Onslaught (no X
    // copies with sacrifice at end step), Radiate (no copy per legal target), The Mending of
    // Dominaria (land return only exists tapped), Villainous Wealth (no cast-from-exile-free by
    // mana value), Moldgraf Monstrosity (no exile-self then two random creature cards back),
    // Scrap Mastery (no exile/sacrifice/return artifacts swap), Nissa, Steward of Elements (no
    // top-card put by loyalty, X loyalty), Gyome (no Food per nontoken creature entered), Lu Xun
    // (no horsemanship), Struggle // Survive (no damage equal to lands you control), Armorcraft
    // Judge (the counter draw only exists with indestructible, Inspiring Call), Curious Herd (the
    // per-opponent-artifact tokens only exist tapped), Endless Detour (no spell/permanent/graveyard
    // card tuck slot), Grim Poppet (no remove-a-minus-counter cost), Uncivil Unrest (no damage
    // doubling for creatures with +1/+1 counters), Time Reaper (no exiled-card tuck target),
    // Fatespinner (no skip-step choice), Clan Crafter (no ability granted to commanders), Bonecrusher
    // Giant // Stomp (no damage to the targeting spell's controller; no "damage can't be
    // prevented"), Tiana (no delayed return of Auras/Equipment), Regal Sliver (no granted monarch
    // trigger), Dovin, Grand Arbiter (no until-end-of-turn loyalty trigger; no take-three-of-ten),
    // Wakestone Gargoyle (attack-despite-defender only for the source), King Solomon's Frogs (no
    // per-opponent exile then draw), Haunting Voyage (no choose-a-type mass return / foretell
    // branch), Young Deathclaws (no granted scavenge), Dulcet Sirens (no must-attack-a-player),
    // Luck Bobblehead (no X dice by Bobbleheads), Crosis (no discard-by-chosen-color), Surly
    // Badgersaur (no discard-by-card-type triggers), Ancestral Communion (the cast-time "while you
    // control your commander" would be rechecked on resolution), Summoner's Sending (no exile-then-
    // token-by-mana-value), Liliana, Death Wielder (no "with a -1/-1 counter" filter), Burning
    // Curiosity (no blight cost), Chorus of the Conclave (no pay-any-amount creature cost), Saint
    // Traft and Rem Karolus (no resolution-count tokens), Rotating Fireplace (no time travel),
    // Grilka (no granted Treasure-per-damage trigger), Merchant Raiders (no "doesn't untap for as
    // long as you control"), Mutated Cultist (no remove-all-counters discount), Netherese
    // Puzzle-Ward (no d4 scry, no highest-roll trigger), Guff Rewrites History (no per-player
    // shuffle-and-cascade), Shiko and Narset (no copy-if-it-targets else draw).
    // Token parks: Rose, Cutthroat Raider (Junk: "a colorless artifact token named Junk" with "{T},
    // Sacrifice this token: Exile the top card of your library. You may play that card this turn.
    // Activate only as a sorcery."), Doomsday Confluence ("a 3/3 black Dalek artifact creature token
    // with menace"; also no choose-X-modes-with-repeats), Radagast, Wizard of Wilds ("a 2/2 blue Bird
    // creature token with flying"; also no ward grant to Beasts and Birds).
    assert!(
        bolt_cards::scripts::W3_L2_SCRIPTED.contains(&"Lembas"),
        "this lane's own list"
    );
    for name in bolt_cards::scripts::W3_L2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn untimely_malfunction_stops_two_blockers() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Untimely Malfunction");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.keywords(a).has(Keywords::CANT_BLOCK));
    assert!(g.keywords(b).has(Keywords::CANT_BLOCK));
}

#[test]
fn response_needs_combat_and_resurgence_grants_first_strike_and_vigilance() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Response // Resurgence");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "no creature in combat"
    );
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn lembas_draws_gains_and_shuffles_back() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lembas");
    let h = hand_len(&g, 0);
    cast_with(&mut g, l, first);
    assert_eq!(hand_len(&g, 0), h, "-1 cast, +1 drawn");
    let before = life(&g)[0];
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], before + 3);
    assert_eq!(g.obj(l).zone, Zone::Library);
}

#[test]
fn eloise_investigates_on_a_death_and_surveils_on_a_token_sacrifice() {
    let mut g = game2();
    put(&mut g, 0, "Eloise, Nephalia Sleuth");
    let b = put(&mut g, 0, "Grizzly Bears");
    let seal = put(&mut g, 0, "Seal of Doom");
    act(&mut g, Action::Activate(seal, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let clues = tokens(&g, 0, "Clue");
    assert_eq!(clues.len(), 1);
    act(&mut g, Action::Activate(clues[0], 0));
    let mut surveiled = false;
    run(&mut g, |g: &Game| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        first(g)
    });
    assert!(surveiled, "a token was sacrificed");
    assert!(tokens(&g, 0, "Clue").is_empty());
}

#[test]
fn bonesplitter_sliver_pumps_every_sliver() {
    let mut g = game2();
    let a = put(&mut g, 0, "Bonesplitter Sliver");
    let b = put(&mut g, 1, "Bonesplitter Sliver");
    let bear = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(a), 6, "+2 from each");
    assert_eq!(g.power(b), 6);
    assert_eq!(g.power(bear), 2);
}

#[test]
fn aethertide_whale_gets_six_energy_and_pays_four_to_bounce() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Aethertide Whale");
    cast_with(&mut g, w, first);
    assert_eq!(g.players[0].energy, 6);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Hand);
    assert_eq!(g.players[0].energy, 2);
}

#[test]
fn seal_of_doom_destroys_a_nonblack_creature() {
    let mut g = game2();
    let seal = put(&mut g, 0, "Seal of Doom");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(seal, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(seal).zone, Zone::Graveyard);
}

#[test]
fn pulse_of_murasa_returns_a_creature_card_and_gains_six() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pulse of Murasa");
    cast_with(&mut g, c, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Hand);
    assert!(g.players[1].hand.contains(&x));
    assert_eq!(life(&g)[0], 46);
}

#[test]
fn path_to_the_world_tree_fetches_then_sacrifices_for_everything() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Path to the World Tree");
    let h = hand_len(&g, 0);
    cast_with(&mut g, p, yes_or_first);
    assert_eq!(hand_len(&g, 0), h, "-1 cast, +1 basic");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![Target::Player(1), Target::Object(b)]));
    assert_eq!(life(&g), vec![42, 38]);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Bear").len(), 1);
    assert_eq!(hand_len(&g, 0), h + 2);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
}

#[test]
fn hate_mirage_copies_two_of_their_creatures_with_haste() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hate Mirage");
    cast_with(&mut g, c, pick(vec![Target::Object(a), Target::Object(b)]));
    let copies = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 2);
    assert!(g.keywords(copies[0]).has(Keywords::HASTE));
}

#[test]
fn brotherhood_vertibird_counts_artifacts_and_crewing_taps_mistmeadow_vanisher_to_flicker() {
    let mut g = game2();
    let v = put(&mut g, 0, "Brotherhood Vertibird");
    put(&mut g, 0, "Manalith");
    assert_eq!(g.power(v), 2, "two artifacts");
    let m = put(&mut g, 0, "Mistmeadow Vanisher");
    let theirs = put(&mut g, 1, "Manalith");
    act(&mut g, Action::ActivateWith(v, 0, m));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert!(g.obj(m).tapped);
    assert!(g.types_of(v).creature, "crewed");
    assert_eq!(g.obj(theirs).zone, Zone::Exile, "until the next end step");
}
