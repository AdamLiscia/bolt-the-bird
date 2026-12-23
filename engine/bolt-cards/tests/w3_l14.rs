//! Cards push 3, lane L14. Scripts in src/scripts/w3_l14.rs. Helpers copied from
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

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Taps every land `p` controls except the first `keep` of each name in `keep`.
fn leave_untapped(g: &mut Game, p: usize, keep: &[&str]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut keep: Vec<&str> = keep.to_vec();
    for l in lands {
        let name = g.def_of(l).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
        } else {
            g.objects[l.0 as usize].tapped = true;
        }
    }
}

#[test]
fn every_lane_w3_l14_card_is_supported() {
    // Already scripted elsewhere: Kongming, "Sleeping Dragon" (pre_rb).
    // Parked (each needs a bolt-core piece): Beorn's Hospitality (no permanent "becomes a Bear,
    // P/T = lands"), Otrimi (no mutate), Malcolm (no Treasure per opponent dealt damage), Hakbal
    // (no each-Merfolk explores; no "if you don't, draw"), Clive (no exile-and-return transformed),
    // Dimensional Breach (no upkeep return from the exiled set), Drana, the Last Bloodchief
    // (defending player chooses), Desynchronization (no bounce of nonhistoric nonland), Emberheart
    // Challenger (no valiant), Lena (no token per nontoken creature; no indestructible by lesser
    // power), Strixhaven Stadium (no point counters / mana ability side effect), Eowyn (no "greater
    // power" target), Sidisi (no exploit), Obosh (no odd-mana-value damage doubling), Esika (no
    // granted mana ability to legendaries), Bonder's Ornament (no draw for each player with the
    // name), Curse of Shallow Graves (the "may" belongs to the attacking player), Fain (cost removes
    // a counter of any kind; only +1/+1 exists), Kirri (two-subtype lord would double on a Plant
    // Treefolk; no Plant/Treefolk/land graveyard target), Marvo (no clash), Gravespawn Sovereign
    // (tap_untapped excludes the source, a Zombie), Marshland Bloodcaster (no pay-life alt cost),
    // Incite Rebellion (no per-player creature-count damage), Nahiri (no enchantment-or-tapped
    // artifact-or-creature target), Kolvori (no legendary-count static or legendary pick),
    // Spellbinding Soprano (no encore; no attack-triggered spell discount), Piper Wright (no
    // investigate that many times), Drach'Nyen (no +X from exiled card's power), Counterpoint (no
    // free cast from graveyard by countered MV), Grave Peril (no "a nonblack creature enters" from
    // any player), Rashmi and Ragavan, Hatchery Sliver (no replicate grant), Ranar (no foretell
    // discount / exile-from-hand trigger), Jaya Ballard (no instant/sorcery-only mana, no emblem),
    // Mask of Griselbrand (no pay-power-life draw on equipped death), Quick Sliver (no any-player
    // Sliver flash), Machine God's Effigy (no noncreature-artifact copy), Lunar Hatchling (escape
    // can't exile a land), Baxter Building (no toughness-4 activation condition), Hourglass of the
    // Lost (no mana ability that adds a counter), Let the Galaxy Burn (no damage to creatures that
    // didn't enter this turn), Chandra, Flamecaller (no discard-all-draw-plus-one), Purestrain
    // Genestealer (no may-remove-own-counter), Iron Monger and Doctor Doom (no connive trigger /
    // target connives), Taj-Nar Swordsmith (no pay-X Equipment search), Phyrexian Ingester (no
    // +X/+Y from imprinted creature), Sally Sparrow (no creature flash; no once-a-turn leaves
    // trigger), Ashnod the Uncaring (no copy of sacrifice-cost abilities), Protection Racket,
    // Curie (no copy-of-exiled), Battle Hymn (no mana per creature you control on a spell),
    // Jegantha (no can't-pay-generic mana), Rikku (no move-counter, counter-put unblockable).
    // Token parks: Rekindling Phoenix ("a 0/1 red Elemental creature token with 'At the beginning
    // of your upkeep, sacrifice this token and return target card named Rekindling Phoenix from
    // your graveyard to the battlefield. It gains haste until end of turn.'"), Song of Earendil ("a
    // 2/2 blue Bird creature token with flying"; also no flying counter on each creature without
    // flying), Quintorius ("a 3/2 red and white Spirit creature token").
    for name in bolt_cards::scripts::W3_L14_SCRIPTED {
        supported(name);
    }
}

#[test]
fn vigilante_justice_pings_when_a_human_enters() {
    let mut g = game2();
    put(&mut g, 0, "Vigilante Justice");
    let w = hand(&mut g, 0, "Soul Warden");
    cast_with(&mut g, w, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39, "not a Human");
}

#[test]
fn saw_it_coming_counters_a_spell_and_can_be_foretold() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Saw It Coming");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let c2 = hand(&mut g, 0, "Saw It Coming");
    act(&mut g, Action::Activate(c2, 0));
    settle(&mut g);
    assert_eq!(g.obj(c2).zone, Zone::Exile, "foretold");
}

#[test]
fn faultgrinder_evoked_destroys_a_land_and_dies() {
    let mut g = game2();
    let land = g.permanents(1).find(|&x| g.types_of(x).land).unwrap();
    let f = hand(&mut g, 0, "Faultgrinder");
    act(&mut g, Action::CastAlternative(f));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(g.obj(f).zone, Zone::Graveyard, "evoked");
}

#[test]
fn dregs_of_sorrow_destroys_x_nonblack_creatures_and_draws_x() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Birds of Paradise");
    let c = put(&mut g, 1, "Llanowar Elves");
    let d = hand(&mut g, 0, "Dregs of Sorrow");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastX(d, 2));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
}

#[test]
fn sage_of_the_beyond_discounts_a_foretold_spell() {
    for sage in [false, true] {
        let mut g = game2();
        if sage {
            put(&mut g, 0, "Sage of the Beyond");
        }
        let c = hand(&mut g, 0, "Saw It Coming");
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Exile);
        g.start_turn(5, 0);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        leave_untapped(&mut g, 0, &["Forest", "Plains", "Island"]);
        let b = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(b));
        assert_eq!(legal(&g, Action::Cast(c)), sage, "{{1}}{{U}} less {{2}} is {{U}}");
    }
}

#[test]
fn vizier_of_tumbling_sands_untaps_and_cycles_to_untap() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vizier of Tumbling Sands");
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    g.objects[land.0 as usize].tapped = true;
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert!(!g.obj(land).tapped);
    g.objects[land.0 as usize].tapped = true;
    let v2 = hand(&mut g, 0, "Vizier of Tumbling Sands");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(v2, 1));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(v2).zone, Zone::Graveyard);
    assert!(!g.obj(land).tapped, "the cycle trigger untapped it");
    assert_eq!(hand_len(&g, 0), h, "cycled: one out, one drawn");
}

#[test]
fn wild_wasteland_skips_the_draw_and_exiles_two_to_play() {
    let mut g = game2();
    put(&mut g, 0, "Wild Wasteland");
    let h = hand_len(&g, 0);
    let exiled = |g: &Game| {
        g.objects
            .iter()
            .filter(|o| o.owner == 0 && o.zone == Zone::Exile)
            .count()
    };
    let e = exiled(&g);
    turn_of(&mut g, 5, 0);
    assert_eq!(hand_len(&g, 0), h, "no draw step");
    assert_eq!(exiled(&g), e + 2);
}

/// Answers with the first of `want` that is legal (as a target or a pick), else Yes, else the
/// first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

#[test]
fn everglades_bounces_an_untapped_swamp() {
    let mut g = game2();
    let swamp = named(&g, 0, "Swamp")[0];
    let e = hand(&mut g, 0, "Everglades");
    act(&mut g, Action::PlayLand(e));
    run(&mut g, prefer(vec![Action::Pick(swamp)]));
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
    assert!(g.obj(e).tapped);
    assert_eq!(g.obj(swamp).zone, Zone::Hand);
}

#[test]
fn dream_eater_surveils_then_bounces_a_nonland_permanent() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let d = hand(&mut g, 0, "Dream Eater");
    cast_with(&mut g, d, prefer(vec![Action::Target(Target::Object(bear))]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
}

#[test]
fn cavalier_of_thorns_digs_a_land_and_stacks_a_card_on_death() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let gy = g.players[0].graveyard.len();
    let c = hand(&mut g, 0, "Cavalier of Thorns");
    cast_with(&mut g, c, first);
    assert_eq!(
        g.permanents(0).filter(|&x| g.types_of(x).land).count(),
        lands + 1,
        "a Plains onto the battlefield"
    );
    assert_eq!(g.players[0].graveyard.len(), gy + 4, "the other four revealed");
    let kill = hand(&mut g, 0, "Doom Blade");
    cast_with(
        &mut g,
        kill,
        prefer(vec![
            Action::Target(Target::Object(c)),
            Action::Target(Target::Object(bolt)),
        ]),
    );
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Library);
}
