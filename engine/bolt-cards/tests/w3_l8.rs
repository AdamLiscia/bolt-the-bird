//! Cards push 3, lane L8. Scripts in src/scripts/w3_l8.rs. Helpers copied from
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

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_lane_w3_l8_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): Squee (no graveyard alt cost exiling
    // other cards), Divine Reckoning (no each-player-keeps-a-creature destroy), Empty the Laboratory
    // (no sacrifice-X-Zombies reveal), Wilhelt (no another-Zombie-without-decayed trigger), Cavern
    // Whisperer (no mutate), Sword of Wealth and Power (no granted protection from instants and
    // sorceries), Narset (no granted prowess, no cast-a-copy from a graveyard), Aluren (no free
    // flash creature casting), Charred Foyer (no Rooms), Eruth (no draw replacement), Thundering
    // Raiju (no damage by modified creature count), Academy Loremaster (no optional extra draw with
    // a tax), Dearly Departed (no graveyard-static counters), Verge Rangers (lands from the top only
    // unconditionally), Keeper of Fables (no non-Human combat damage trigger), Rubinia (no optional
    // untap, no control-while-tapped), Rukarumel (no chosen-type grant), Swift Reconfiguration (no
    // become-a-Vehicle), Seht's Tiger (no player protection from a color), Dredge the Mire (no
    // opponents-choose reanimation), Troyan (no spend-only-on-MV-5-or-X mana), Pako (no fetch
    // counters), Veiled Ascension (no cloak), Case of the Shifting
    // Visage (no copy-a-creature-spell trigger), Artificer Class (no first-artifact discount and
    // reveal-until-artifact level), Flame On! (no count of noncreature nonland graveyard cards), The
    // Wanderer (prevention covers creatures only), Localized Destruction (no pay-any-energy
    // indestructible), Mistveil Plains (no two-white-permanents condition), Explosion of Riches (no
    // random-opponent per draw), Clockwork Droid (no exert-for-unblockable), Hoarder's Greed (no
    // clash), Worf (no Battlefront exile by attacked opponents), Rattlechains (no Spirit-only flash
    // grant), The Horus Heresy (no per-opponent steal for the Saga), The Motherlode (no energy by
    // nonbasic count, no reflexive pay), Yuna's Decision (no sacrifice-then-put-from-hand), The
    // Thing (no reflexive pay-to-double counters), Lotleth Giant (no damage by graveyard creature
    // count), Kelsien (no experience scaling, no dies-this-turn delayed trigger), Terisiare's
    // Devastation (no -1/-1 per artifact), Ulalek (no copy-all), Frost Fair Lure Fish (no Fish-scope
    // can't-be-blocked-by-Humans), High Score (no counter replacement), Esika (no granted mana
    // ability to legendaries), Krark (no flip-to-bounce-or-copy), Silhana Ledgewalker (no
    // blocked-only-by-fliers), Order of Whiteclay (no {Q} on its own ability), Alexander (no random
    // opponent by revealed mana value), Path of the Pyromancer (no planechase vote), The First
    // Doctor (no library-and/or-graveyard search, no cascade trigger), Captain Marvel (no copy of
    // counters placed), Death-Greeter's Champion (no backup), Oskar (no discount by distinct mana
    // values, no cast-after-discard).
    // Token parks: Ghired, Conclave Exile ("a 4/4 green Rhino creature token with trample"; its
    // populate-tapped-and-attacking also needs core), Walker of the Grove ("a 4/4 green Elemental
    // creature token").
    for name in bolt_cards::scripts::W3_L8_SCRIPTED {
        supported(name);
    }
}

#[test]
fn dueling_grounds_allows_one_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Dueling Grounds");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    to_attackers(&mut g);
    act(&mut g, Action::Attack(a));
    assert!(
        !g.legal_actions().contains(&Action::Attack(b)),
        "one attacker only"
    );
}

#[test]
fn beorn_till_and_tend_gives_an_extra_land_drop() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Beorn, Reluctant Host // Till and Tend");
    act(&mut g, Action::CastOmen(b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Exile, "on an adventure");
    let l1 = hand(&mut g, 0, "Forest");
    let l2 = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l1));
    act(&mut g, Action::PlayLand(l2));
    assert_eq!(g.obj(l2).zone, Zone::Battlefield);
}

#[test]
fn restoration_magic_curaga_protects_everything_and_gains_six() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Restoration Magic");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    assert_eq!(life(&g)[0], 46);
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Restoration Magic");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE), "any permanent");
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn jund_charm_sweeps_for_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let s = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Jund Charm");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
}

#[test]
fn blight_grenade_destroys_one_and_shrinks_all() {
    let mut g = game2();
    let s = put(&mut g, 1, "Serra Angel");
    let a = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blight Grenade");
    cast_with(&mut g, c, pick(vec![Target::Object(s)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "-3/-3");
}

#[test]
fn iron_verdict_hits_only_tapped_creatures() {
    let mut g = game2();
    let s = put(&mut g, 1, "Serra Angel");
    let u = put(&mut g, 1, "Grizzly Bears");
    g.objects[s.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Iron Verdict");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&s) && !t.contains(&u));
    run(&mut g, pick(vec![Target::Object(s)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert!(g.def_of(c).mana_ext.foretell.is_some());
}

#[test]
fn transguild_courier_is_all_colors() {
    let mut g = game2();
    let t = put(&mut g, 0, "Transguild Courier");
    assert_eq!(g.def_of(t).colors, [true; 5]);
}

#[test]
fn soul_of_zendikar_makes_beasts_from_play_and_the_graveyard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Soul of Zendikar");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!(beasts.len(), 1);
    assert_eq!((g.power(beasts[0]), g.toughness(beasts[0])), (3, 3));
    assert!(g.def_of(beasts[0]).colors[4], "green");
    let dead = graveyard(&mut g, 0, "Soul of Zendikar");
    act(&mut g, Action::Activate(dead, 1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Beast").len(), 2);
    assert_eq!(g.obj(dead).zone, Zone::Exile);
}

#[test]
fn sanguinary_priest_pings_when_another_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Sanguinary Priest");
    let b = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(b)));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn sergeant_john_benton_shares_the_draws() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sergeant John Benton");
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    to_attackers(&mut g);
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 38);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 + 2, h1 + 2));
}

#[test]
fn decoction_module_gets_energy_and_bounces() {
    let mut g = game2();
    let m = put(&mut g, 0, "Decoction Module");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].energy, 1);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn rootha_returns_to_hand_to_copy_a_spell() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rootha, Mercurial Artist");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![Target::Object(bolt), Target::Player(1)]));
    assert_eq!(g.obj(r).zone, Zone::Hand, "the cost");
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn mirkwood_nurturer_bounces_one_of_yours_to_grow() {
    let mut g = game2();
    let m = put(&mut g, 0, "Manalith");
    let n = hand(&mut g, 0, "Mirkwood Nurturer");
    act(&mut g, Action::Cast(n));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(m))) {
            Action::Target(Target::Object(m))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(m).zone, Zone::Hand);
    assert_eq!(g.obj(n).counters, 1);
}
