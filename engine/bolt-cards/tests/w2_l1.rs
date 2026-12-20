//! Cards push 2, lane L1: the token-only parks, scripted on grown tokens. Scripts in
//! src/scripts/w2_l1.rs. Helpers copied from tests/nl_na.rs.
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

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLACK: [bool; 5] = [false, false, true, false, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

#[test]
fn every_lane_w2_l1_card_is_supported() {
    // Parked (each needs a bolt-core piece; its token is no longer the reason): Chishiro, the
    // Shattered Blade (no "an Aura or Equipment you control enters" trigger, only the cast-Aura and
    // Equipment ones, and no +1/+1 counter on each modified creature), Éowyn, Shieldmaiden (no "if
    // another Human entered the battlefield under your control this turn" condition), Death by
    // Dragons (no "each player other than target player" creates), Spawning Kraken (no subtype-list
    // combat-damage trigger), Aryel, Knight of Windgrace (no "tap X untapped Knights" cost).
    // Other lanes' token parks left parked here: Rampart Architect (no "a creature you control
    // with defender dies" trigger), Decree of Justice (no "you may pay {X}" on the cycle trigger),
    // Firja's Retribution (no chapter granting Angels a "{T}: destroy" ability), Brimaz (no token
    // "blocking that creature"), Edgar, Charmed Groom (no return transformed), Reef Worm (nested
    // token death triggers). Call the Skybreaker is lane L6's (it grew that token itself).
    for name in bolt_cards::scripts::W2_L1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn finale_of_glory_makes_soldiers_and_at_ten_angels_too() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Finale of Glory");
    act(&mut g, Action::CastX(f, 2));
    settle(&mut g);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert_eq!((g.power(soldiers[0]), g.toughness(soldiers[0])), (2, 2));
    assert_eq!(g.def_of(soldiers[0]).colors, WHITE);
    assert!(g.keywords(soldiers[0]).has(Keywords::VIGILANCE));
    assert!(tokens(&g, 0, "Angel").is_empty(), "X below 10: no Angels");

    let mut g = game2();
    let f = hand(&mut g, 0, "Finale of Glory");
    act(&mut g, Action::CastX(f, 10));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 10);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 10);
    assert_eq!((g.power(angels[0]), g.toughness(angels[0])), (4, 4));
    assert_eq!(g.def_of(angels[0]).colors, WHITE);
    assert!(g.keywords(angels[0]).has(Keywords::FLYING) && g.keywords(angels[0]).has(Keywords::VIGILANCE));
}

#[test]
fn god_eternal_oketra_makes_zombie_warriors_and_goes_third_from_the_top() {
    let mut g = game2();
    let o = put(&mut g, 0, "God-Eternal Oketra");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let z = tokens(&g, 0, "Zombie Warrior");
    assert_eq!(z.len(), 1);
    assert_eq!((g.power(z[0]), g.toughness(z[0])), (4, 4));
    assert_eq!(g.def_of(z[0]).colors, BLACK);
    assert!(g.keywords(z[0]).has(Keywords::VIGILANCE));
    murder(&mut g, o, yes_or_first);
    assert_eq!(
        tokens(&g, 0, "Zombie Warrior").len(),
        1,
        "Murder is no creature spell"
    );
    assert_eq!(top_cards(&g, 0, 3)[2], o);
}

#[test]
fn maja_pumps_the_others_and_makes_human_warriors_on_landfall() {
    let mut g = game2();
    let maja = put(&mut g, 0, "Maja, Bretagard Protector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert_eq!((g.power(maja), g.toughness(maja)), (2, 3), "other creatures only");
    g.players[0].lands_played = 0;
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    let w = tokens(&g, 0, "Human Warrior");
    assert_eq!(w.len(), 1);
    assert_eq!(
        (g.power(w[0]), g.toughness(w[0])),
        (2, 2),
        "a 1/1 with Maja's +1/+1"
    );
    assert_eq!(g.def_of(w[0]).colors, WHITE);
}

#[test]
fn hunted_horror_gives_an_opponent_two_centaurs_with_protection_from_black() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hunted Horror");
    cast_with(&mut g, h, first);
    let c = tokens(&g, 1, "Centaur");
    assert_eq!(c.len(), 2);
    assert!(tokens(&g, 0, "Centaur").is_empty());
    assert_eq!((g.power(c[0]), g.toughness(c[0])), (3, 3));
    assert_eq!(g.def_of(c[0]).colors, GREEN);
    assert!(g.protection(c[0])[2], "protection from black");
    assert!(!g.protection(c[0])[0]);
}

#[test]
fn rin_and_seri_trade_cats_for_dogs_and_hit_by_dogs() {
    let mut g = game2();
    let rs = put(&mut g, 0, "Rin and Seri, Inseparable");
    let lions = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, lions, first);
    let dogs = tokens(&g, 0, "Dog");
    assert_eq!(dogs.len(), 1, "a Cat spell: a Dog");
    assert_eq!(g.def_of(dogs[0]).colors, WHITE);
    assert!(tokens(&g, 0, "Cat").is_empty());
    let pup = hand(&mut g, 0, "Spirited Companion");
    cast_with(&mut g, pup, first);
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 1, "a Dog spell: a Cat");
    assert_eq!(g.def_of(cats[0]).colors, GREEN);
    assert_eq!((g.power(cats[0]), g.toughness(cats[0])), (1, 1));
    // Dogs: Rin and Seri, the Dog token, Spirited Companion. Cats: Rin and Seri, Savannah Lions,
    // the Cat token.
    let before = life(&g);
    act(&mut g, Action::Activate(rs, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    let after = life(&g);
    assert_eq!(after[1], before[1] - 3);
    assert_eq!(after[0], before[0] + 3);
}

#[test]
fn silverwing_squadron_counts_creatures_and_makes_a_knight_per_opponent() {
    let mut g = multi(3);
    let s = put(&mut g, 0, "Silverwing Squadron");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(s), g.toughness(s)), (2, 2));
    attack(&mut g, s, 1);
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 2, "two opponents");
    assert_eq!(g.def_of(k[0]).colors, WHITE);
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.players[1].life, 40 - 4, "four creatures as damage is dealt");
}

const RED: [bool; 5] = [false, false, false, true, false];

#[test]
fn dragon_fodder_makes_two_red_goblins() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, f, first);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 2);
    assert_eq!((g.power(gob[0]), g.toughness(gob[0])), (1, 1));
    assert_eq!(g.def_of(gob[0]).colors, RED);
}

#[test]
fn hunting_pack_makes_a_green_beast_per_copy() {
    let mut g = game_with(2, 8);
    let fodder = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, fodder, first);
    let h = hand(&mut g, 0, "Hunting Pack");
    cast_with(&mut g, h, first);
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!(beasts.len(), 2, "one spell before it: one storm copy");
    assert_eq!((g.power(beasts[0]), g.toughness(beasts[0])), (4, 4));
    assert_eq!(g.def_of(beasts[0]).colors, GREEN);
}

#[test]
fn myr_sire_leaves_a_phyrexian_myr() {
    let mut g = game2();
    let m = put(&mut g, 0, "Myr Sire");
    murder(&mut g, m, first);
    let myr = tokens(&g, 0, "Phyrexian Myr");
    assert_eq!(myr.len(), 1);
    assert_eq!((g.power(myr[0]), g.toughness(myr[0])), (1, 1));
    assert_eq!(g.def_of(myr[0]).colors, [false; 5]);
    assert!(g.def_of(myr[0]).types.artifact && g.def_of(myr[0]).types.creature);
    assert!(g.def_of(myr[0]).subtypes.iter().any(|s| s == "Phyrexian"));
}

#[test]
fn pentavus_trades_counters_for_pentavites_and_back() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Pentavus");
    cast_with(&mut g, p, first);
    assert_eq!(g.obj(p).counters, 5);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let pv = tokens(&g, 0, "Pentavite");
    assert_eq!(pv.len(), 1);
    assert_eq!(g.obj(p).counters, 4);
    assert!(g.def_of(pv[0]).types.artifact && g.keywords(pv[0]).has(Keywords::FLYING));
    assert_eq!(g.def_of(pv[0]).colors, [false; 5]);
    act(&mut g, Action::ActivateWith(p, 1, pv[0]));
    settle(&mut g);
    assert!(
        tokens(&g, 0, "Pentavite").is_empty(),
        "the Pentavite was sacrificed"
    );
    assert_eq!(g.obj(p).counters, 5);
}

#[test]
fn regal_caracal_makes_two_lifelink_cats_and_pumps_other_cats() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Regal Caracal");
    cast_with(&mut g, c, first);
    let cats = tokens(&g, 0, "Cat");
    assert_eq!(cats.len(), 2);
    assert_eq!(g.def_of(cats[0]).colors, WHITE);
    assert_eq!((g.power(cats[0]), g.toughness(cats[0])), (2, 2));
    assert!(g.keywords(cats[0]).has(Keywords::LIFELINK));
    let caracal = named(&g, 0, "Regal Caracal")[0];
    assert_eq!(
        (g.power(caracal), g.toughness(caracal)),
        (3, 3),
        "other Cats only"
    );
}

#[test]
fn thrumming_hivepool_makes_two_slivers_each_upkeep_with_double_strike_and_haste() {
    let mut g = game2();
    put(&mut g, 0, "Thrumming Hivepool");
    turn_of(&mut g, 5, 0);
    let sl = tokens(&g, 0, "Sliver");
    assert_eq!(sl.len(), 2);
    assert_eq!((g.power(sl[0]), g.toughness(sl[0])), (1, 1));
    assert_eq!(g.def_of(sl[0]).colors, [false; 5]);
    assert!(g.keywords(sl[0]).has(Keywords::DOUBLE_STRIKE) && g.keywords(sl[0]).has(Keywords::HASTE));
}

#[test]
fn krenko_tin_street_kingpin_grows_then_makes_red_goblins_by_power() {
    let mut g = game2();
    let k = put(&mut g, 0, "Krenko, Tin Street Kingpin");
    attack(&mut g, k, 1);
    assert_eq!(g.obj(k).counters, 1);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 2, "power 2 after the counter");
    assert_eq!(g.def_of(gob[0]).colors, RED);
}

#[test]
fn goblin_war_party_entwined_makes_goblins_then_pumps_and_hastes_them() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Goblin War Party");
    act(&mut g, Action::CastModal(w, 2)); // entwined
    settle(&mut g);
    let gob = tokens(&g, 0, "Goblin");
    assert_eq!(gob.len(), 3);
    assert_eq!(g.def_of(gob[0]).colors, RED);
    assert_eq!((g.power(gob[0]), g.toughness(gob[0])), (2, 2));
    assert!(g.keywords(gob[0]).has(Keywords::HASTE));
}

#[test]
fn mabel_makes_cragflame_which_equips_for_two() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mabel, Heir to Cragflame");
    cast_with(&mut g, m, first);
    let c = named(&g, 0, "Cragflame");
    assert_eq!(c.len(), 1);
    assert!(g.is_token(c[0]) && g.def_of(c[0]).types.legendary && g.def_of(c[0]).types.artifact);
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c[0], 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(
        (g.power(bears), g.toughness(bears)),
        (3, 3),
        "a Bear is no Mouse: Cragflame only"
    );
    let k = g.keywords(bears);
    assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
}

#[test]
fn dwarven_mine_makes_a_dwarf_only_when_it_enters_untapped() {
    // Five Mountains each (game2): untapped, so a Dwarf.
    let mut g = game2();
    g.players[0].lands_played = 0;
    let m = hand(&mut g, 0, "Dwarven Mine");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(!g.obj(m).tapped);
    let d = tokens(&g, 0, "Dwarf");
    assert_eq!(d.len(), 1);
    assert_eq!(g.def_of(d[0]).colors, RED);
    // No other Mountains: tapped, no Dwarf.
    let mut g = game_with(2, 0);
    g.players[0].lands_played = 0;
    let m = hand(&mut g, 0, "Dwarven Mine");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(g.obj(m).tapped);
    assert!(tokens(&g, 0, "Dwarf").is_empty());
}

#[test]
fn bovine_intervention_gives_the_controller_a_white_ox() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let b = hand(&mut g, 0, "Bovine Intervention");
    cast_with(&mut g, b, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let ox = tokens(&g, 1, "Ox");
    assert_eq!(ox.len(), 1);
    assert_eq!(g.def_of(ox[0]).colors, WHITE);
    assert_eq!((g.power(ox[0]), g.toughness(ox[0])), (2, 2));
}

#[test]
fn conquerors_pledge_makes_six_kor_soldiers_or_twelve_kicked() {
    let mut g = game_with(2, 8);
    let c = hand(&mut g, 0, "Conqueror's Pledge");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let k = tokens(&g, 0, "Kor Soldier");
    assert_eq!(k.len(), 6);
    assert_eq!(g.def_of(k[0]).colors, WHITE);
    let mut g = game_with(2, 8);
    let c = hand(&mut g, 0, "Conqueror's Pledge");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Kor Soldier").len(), 12);
}

#[test]
fn tuktuk_the_explorer_returns_as_a_five_five_golem() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tuktuk the Explorer");
    murder(&mut g, t, first);
    let r = named(&g, 0, "Tuktuk the Returned");
    assert_eq!(r.len(), 1);
    assert!(g.is_token(r[0]));
    assert_eq!((g.power(r[0]), g.toughness(r[0])), (5, 5));
    let d = g.def_of(r[0]);
    assert!(d.types.legendary && d.types.artifact && d.types.creature);
    assert_eq!(d.colors, [false; 5]);
    assert!(d.subtypes.iter().any(|s| s == "Goblin") && d.subtypes.iter().any(|s| s == "Golem"));
}
