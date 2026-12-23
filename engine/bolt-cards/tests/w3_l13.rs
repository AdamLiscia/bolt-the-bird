//! Cards push 3, lane L13. Scripts in src/scripts/w3_l13.rs. Helpers copied from tests/w2_l8.rs.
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Picks a card when offered one, else declines (else the first legal action).
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .or_else(|| l.iter().copied().find(|a| *a == Action::No))
        .unwrap_or(l[0])
}

/// To player 0's declare-attackers step.
fn to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

/// Destroys `x` with player 0's Hero's Downfall.
fn kill(g: &mut Game, x: ObjId) {
    let d = hand(g, 0, "Hero's Downfall");
    cast_with(g, d, pick(vec![Target::Object(x)]));
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
}

#[test]
fn every_lane_w3_l13_card_is_supported() {
    // Parked (each needs a bolt-core piece): Battle Cry Goblin (no pack tactics), Rampaging Yao
    // Guai (no destroy any number of artifacts/enchantments by total mana value X), Promise of
    // Power (no X/X Demon by hand size), Omo (no everything counter), Norin the Wary (no "a player
    // casts a spell or a creature attacks" trigger), Runed Halo (no chosen-name protection), Astarion's
    // Thirst (no counters on a commander by the exiled power), Oath of Lieges (no each-upkeep fetch
    // for the player behind on lands), Oviya (no trample for creatures attacking your opponents, no
    // creature-or-Vehicle cheat), Bayek (no other-historic-creatures scope), Horn of Plenty (no
    // pay-{1}-to-draw-at-end for any caster), Rockface Village ({C} plus a creature-only {R} on one
    // land), Veteran Guardmouse (no valiant), Daretti, Scrap Savant (no sacrifice-an-artifact-if-you-do
    // loyalty ability, no artifact-return emblem), Inscription of Abundance (no kicked "any number of
    // modes"), Avatar of Slaughter (no "all creatures attack each combat"), Twice Upon a Time (no
    // control-two-Doctors cast restriction), Arixmethes (no slumber counters), Confiscation Coup (no
    // pay-energy-equal-to-mana-value steal), Grave Sifter (no each-player chosen-type return),
    // Trenzalore Clocktower (no time counters on mana, Time Lord condition), Determined Iteration (no
    // populate with haste and end-step sacrifice), Brainstealer Dragon, Mirkwood Trapper (no
    // attacks-not-you trigger), Nihilith (no suspended trigger), Tavern Scoundrel and Fiery Gambit
    // (no coin-flip wins), Sinister Waltz (no return two at random), Open the Way (no reveal until X
    // lands), Urza's Rage (no kicked-only unpreventable damage), Saruman (no amass by the spell's
    // mana value), Durnan (no look-four exile-and-cast with undaunted), Tomb Tyrant (no random Zombie
    // return), Azure Fleet Admiral (no can't-be-blocked-by-the-monarch), Athreos (no devotion
    // creature check, no coin-counter return), Unbound Flourishing (no X doubling or copying),
    // Powder Ganger (no squad), Sequence Engine (no exile by mana value X from a graveyard), Necron
    // Monolith (no token per creature milled), Eldrazi Confluence (no blink returning tapped), Dora
    // Milaje Elite (no legendary permanents gain indestructible), Battle of Hoover Dam (no NCR/Legion
    // choice), Enterprising Scallywag (no descended condition), Necroskitter (no -1/-1-counter death
    // steal), Colossal Clone Master (no clone with land-count P/T), McCoy (no "with counters" scope
    // for any counter kind), Synapse Sliver (no any-Sliver hit trigger for its controller), Tuvasa
    // (no first-enchantment-spell-each-turn trigger), Power Pack (no random instant/sorcery exile to
    // cast next upkeep), Obscura Confluence (no lose-abilities 1/1, targeted connive, player-chosen
    // return), Recurring Insight (no draw by an opponent's hand size), Jo Grant (no granted cycling
    // to historic cards), The Valeyard (no villainous choice or voting), Duchess (no quest counter on
    // the damaging creature, no Junk token).
    // Token parks: Sprouting Thrinax ("1/1 green Saproling creature tokens"; t.saproling is
    // colourless), Kari Zev ("Ragavan, a legendary 2/1 red Monkey creature token", also no exile at
    // end of combat), Alistair ("a 1/1 white Soldier creature token", also no pay-{8} historic
    // pump), Belisarius Cawl ("a 2/2 white Astartes Warrior creature token with vigilance", also no
    // tap-X-creatures cost), Preston Garvey (the green Settlement Aura token).
    for name in bolt_cards::scripts::W3_L13_SCRIPTED {
        supported(name);
    }
}

#[test]
fn three_dreams_tutors_up_to_three_auras() {
    let mut g = game2();
    let a = library(&mut g, 0, "Spectral Flight");
    let b = library(&mut g, 0, "Blanchwood Armor");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Three Dreams");
    act(&mut g, Action::Cast(c));
    let mut offered_bears = false;
    run(&mut g, |g| {
        offered_bears |= g.legal_actions().contains(&Action::Pick(bears));
        pick_card(g)
    });
    assert!(!offered_bears, "Aura cards only");
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn prime_speaker_vannifar_pods_up_one() {
    let mut g = game2();
    let v = put(&mut g, 0, "Prime Speaker Vannifar");
    let n = put(&mut g, 0, "Norin the Wary");
    let bears = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(v, 0, n));
    run(&mut g, pick_card);
    assert_eq!(g.obj(n).zone, Zone::Graveyard);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "another creature");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "mana value 1 + 1");
}

#[test]
fn mist_raven_bounces_a_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mist Raven");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn field_of_souls_makes_a_spirit_for_a_nontoken_death() {
    let mut g = game2();
    put(&mut g, 0, "Field of Souls");
    let b = put(&mut g, 0, "Grizzly Bears");
    kill(&mut g, b);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1);
    assert!(g.keywords(s[0]).has(Keywords::FLYING));
    kill(&mut g, s[0]);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 0, "a token dying makes nothing");
}

#[test]
fn slagwoods_bridge_enters_tapped_and_is_indestructible() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Slagwoods Bridge");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    assert!(g.keywords(l).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn spectacle_summit_surveils() {
    let mut g = game2();
    let l = put(&mut g, 0, "Spectacle Summit");
    let top = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, yes_or_first);
    assert!(g.obj(l).tapped);
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
}

#[test]
fn ancestors_aid_pumps_and_makes_a_treasure() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ancestors' Aid");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn zeriam_makes_a_griffin_per_griffin_that_connects() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zeriam, Golden Wind");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(z));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 40 - 3);
    let t = tokens(&g, 0, "Griffin");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn double_jump_fused_kicks_with_the_new_five_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 1, "Prime Speaker Vannifar");
    let c = hand(&mut g, 0, "Double Jump // Flying Kick");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Object(b), Target::Object(v)]));
    assert_eq!(g.power(b), 5);
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert_eq!(g.obj(v).zone, Zone::Graveyard, "5 damage to a 2/4");
}
