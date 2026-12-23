//! Cards push 3, lane L3. Scripts in src/scripts/w3_l3.rs. Helpers copied from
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_w3_l3_card_is_supported() {
    // Caps: Appa airbends up to twelve targets ("any number", as Morningtide's Light). Octopus
    // Umbra's granted attack trigger is the Aura's, controlled by the Aura's controller (as Bear
    // Umbra). Crystal Quarry's {5} ability is activated at priority (as Cascading Cataracts).
    // Parked (each needs a bolt-core piece or a new token): Isshin (attack-trigger doubling only
    // counts a chosen Siege mode), Galactus (no must-attack-the-opponent-with-most-life unless
    // Silver Surfer), Selective Obliteration (no each-player-chooses-a-color exile), Encroaching
    // Mycosynth (no your-nonland-permanents-and-cards-are-artifacts), Heartfire Hero (no valiant
    // trigger), Tibalt's Trickery (no random mill-then-cascade-like free cast), Valley Questcaller
    // (no multi-subtype lord or one-or-more-of-these-subtypes-enter trigger), Cheeky House-Mouse
    // (no "can't be blocked by power 3 or greater this turn"), Archghoul of Thraben (no look-top,
    // Zombie to hand else may graveyard), Demonic Embrace (no cast from graveyard paying 3 life and
    // discarding), Mirrodin Besieged (no "fifteen artifact cards: target opponent loses the game"),
    // Tori D'Avenant (no color-split attack rider), Enduring Renewal (no draw replacement or hand
    // revealed), Murderous Rider (no dies-put-it-on-the-bottom), Staff of the Storyteller (no
    // "whenever you create one or more creature tokens"), Mire in Misery (no each-opponent
    // sacrifices a creature or enchantment), Yennett (no reveal-top cast-free-if-odd else draw),
    // Stolen Strategy (no exile each opponent's top card castable with any-color mana), Nezumi
    // Graverobber (flip cards), Kalemne (no +1/+1 per experience counter, no cast-MV-5 experience
    // trigger), Descendants' Fury (no sacrifice-one-of-them reveal-until-shared-type), Occult
    // Epiphany (no tokens per card type discarded), Druid of Purification (no each-player-chooses
    // destroy), Impulsive Pilferer (no encore), Prize Pig (no "that many" ribbon counters with
    // remove-and-untap), The First Tyrannic War (no {X}-cost counters rider on the put-in), Don't
    // Blink (no enter-from-exile replacement), Tales of the Ancestors (no draw-to-the-most-cards),
    // Estrid's Invocation (no copy-an-enchantment with a granted blink), Ethereal Valkyrie (no
    // foretell-a-card-from-hand effect), Nev (no counters-of-any-kind trample scope, no first
    // X-spell trigger), Brooding Saurian (CreaturesToOwners is creatures only, not all nontoken
    // permanents), The Flesh Is Weak (no counters-make-artifacts or nonartifact -1/-1 statics),
    // Kruphix's Insight (no up-to-three enchantments pick), Nanogene Conversion (no mass
    // copy-until-end-of-turn), Mairsil (no cage counters), Clockspinning (no choose-a-counter
    // remove-or-add with buyback), Experiment Twelve (TurnedFaceUp is self only), The Girl in the
    // Fireplace (no time travel), Koloth (no static goad of all Tribbles), Hancock (no Zombie-or-Mutant
    // scope or per-counter-on-source scale), Magmatic Insight (no discard-a-land additional cost),
    // Ultimate Nullification (no sacrifice-a-legendary-creature cost, no exile-all-graveyards),
    // Conspiracy Theorist (no exile-a-discarded-nonland-card-castable-this-turn), Overencumbered
    // (no enchant opponent), Grell Philosopher (no gain an opponent's artifact's activated
    // abilities), Colfenor's Urn (no exiled-with-this return), Ghost Ark (no "becomes crewed"
    // granting unearth), Enter the God-Eternals (no gain life equal to the damage dealt), Plasma
    // Caster (no coin flip on a blocker), Confession Dial (no granted escape), Rampaging
    // Aetherhood (no pay-any-amount of energy for counters), Shredder (no attacking copy per other
    // opponent, no half-life loss).
    // Token parks: Mardu Strike Leader ("a 2/1 black Warrior creature token"), Spoils of Blood
    // ("an X/X black Horror creature token", X the creatures that died this turn; also needs the
    // count), Boomer Scrapper and Mister Gutsy (a "Junk" colorless artifact token with "{T},
    // Sacrifice this token: Exile the top card of your library. You may play that card this turn.
    // Activate only as a sorcery."; Boomer also needs no token-leaves trigger check, Gutsy no
    // Aura-or-Equipment cast trigger and X Junk on death).
    for name in bolt_cards::scripts::W3_L3_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Answers with the first of `want` offered as a target; else declines (`No`) if it can; else the
/// first legal action.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(a) = want
            .iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
        {
            return a;
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    }
}

/// Player 0 attacks with `a` (the rest stay home), stopping once attackers are declared.
fn attack_with(g: &mut Game, a: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
}

#[test]
fn requisition_raid_with_every_mode_destroys_both_and_grows_a_team() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let ench = put(&mut g, 1, "Mass Hysteria");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Requisition Raid");
    act(&mut g, Action::CastModal(c, 6));
    run(
        &mut g,
        pick(vec![
            Target::Object(ring),
            Target::Object(ench),
            Target::Player(0),
        ]),
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn octopus_umbra_makes_an_eight_eight_that_taps_on_attack() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Octopus Umbra");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (8, 8));
    attack_with(&mut g, bears);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(theirs));
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&t) {
            t
        } else {
            l[0]
        }
    });
    assert!(g.obj(theirs).tapped);
}

#[test]
fn appa_airbends_what_you_choose_and_makes_an_ally_on_a_cast_from_exile() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let appa = hand(&mut g, 0, "Appa, Steadfast Guardian");
    cast_with(&mut g, appa, only(vec![ring]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(appa).zone, Zone::Battlefield);
    cast_with(&mut g, ring, first);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
}

#[test]
fn ruinous_path_awakened_destroys_and_animates_a_land() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let land = put(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Ruinous Path");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(land)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.power(land), 4);
}

#[test]
fn tanglepool_bridge_enters_tapped_and_indestructible() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Tanglepool Bridge");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    assert!(g.keywords(l).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn sagu_mauler_is_cast_face_down_and_turns_up() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Sagu Mauler");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert!(g.obj(m).face_down);
    assert_eq!(g.power(m), 2);
    act(&mut g, Action::Activate(m, 0));
    assert!(!g.obj(m).face_down);
    assert_eq!(g.power(m), 6);
}

#[test]
fn armistice_draws_and_the_opponent_gains_three() {
    let mut g = game2();
    let a = put(&mut g, 0, "Armistice");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(life(&g), vec![40, 43]);
}

#[test]
fn crystal_quarry_makes_one_of_each_color() {
    let mut g = game2();
    let q = put(&mut g, 0, "Crystal Quarry");
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    let pool = &g.players[0].pool;
    for c in 0..5 {
        assert!(pool.iter().any(|m| m.colors[c]), "color {c}");
    }
}

#[test]
fn faith_of_the_devoted_drains_two_when_you_cycle() {
    let mut g = game2();
    put(&mut g, 0, "Faith of the Devoted");
    let v = hand(&mut g, 0, "Void Beckoner");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![42, 38]);
}

#[test]
fn hulkbuster_armor_makes_a_flying_nine_nine() {
    let mut g = game2();
    let armor = put(&mut g, 0, "Hulkbuster Armor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(armor, 1));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (9, 9));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn nervous_gardener_turned_up_finds_a_land() {
    let mut g = game2();
    for _ in 0..3 {
        g.add_card(0, cid("Forest"), Zone::Library);
    }
    let m = hand(&mut g, 0, "Nervous Gardener");
    act(&mut g, Action::CastAlternative(m));
    settle(&mut g);
    assert!(g.obj(m).face_down);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Forest"))
            .unwrap_or(l[0])
    });
    assert!(!g.obj(m).face_down);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn hollowhead_sliver_gives_slivers_a_loot() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hollowhead Sliver");
    let c = hand(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(h, 0, c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before);
    assert!(g.obj(h).tapped);
}
