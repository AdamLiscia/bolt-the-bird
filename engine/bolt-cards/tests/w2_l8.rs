//! Cards push 2, lane L8. Scripts in src/scripts/w2_l8.rs. Helpers copied from
//! tests/trc_tb.rs.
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
fn every_lane_w2_l8_card_is_supported() {
    // Already supported at f60d79a5: Wall of Denial (keywords only).
    // Parked (each needs a bolt-core piece or a new token): Multani, Yavimaya's Avatar (no lands +
    // land cards scale, no return-two-lands cost), Titan of Industry (no choose-two ETB with an
    // untargeted shield counter), Anowon (no each-player-sacrifices-a-non-Vampire), Mirrorworks
    // (only Ultron's Robot copy of the entering artifact), Mimic Vat (no imprint-on-death copy),
    // Faith's Fetters (enchanted_stops_activations stops mana abilities too), Hydroelectric
    // Specimen (no change-the-target), Kaza (no next-spell discount by Wizards), Blossoming
    // Bogbeast (no pump by life gained this turn), Find // Finality (Finality's untargeted counter
    // choice), Calculating Lich (no "that player" for the attacked opponent), Whipflare (no damage
    // to each nonartifact creature), Aura of Silence (no opponents' artifact/enchantment spell
    // tax), Momentous Fall (no draw-by-power, gain-by-toughness of the sacrificed creature), Stoic
    // Farmer (no else branch for the Plains), Arvad (no other-legendary-creatures scope), Lord of
    // Atlantis (no "other Merfolk", anyone's, scope), Esika (no granted mana ability to legendaries),
    // Memory Lapse (no counter to library top), Launch Mishap (no creature-or-planeswalker spell
    // filter), Dire Tactics and Unlicensed Disintegration (no conditional rider in a spell),
    // Shimmercreep (no drain by colors), Rhonas (no attack/block restriction on power 4), Kresh and
    // Hamletback Goliath (no counters on self equal to the triggering creature's power), Sly
    // Instigator (no unblockable until your next turn), Hildibrand Manderville (no cast-as-Adventure
    // from the graveyard), Wilhelt (no another-Zombie-without-decayed trigger), Kunoros (the
    // Grafdigger's flag covers libraries too), Harbinger of the Seas (Blood Moon's flag is
    // Mountains only), Spark Reaper (no creature-or-planeswalker sacrifice cost), Restless Spire (no
    // your-turn first strike on the animated land), Traxos (an artifact creature spell would
    // trigger it twice), Hammers of Moradin (no myriad), Dancing from Dark to Dawn (no cast
    // creature trigger carrying the spell's mana value).
    // Token parks: Tuktuk the Explorer ("Tuktuk the Returned, a legendary 5/5 colorless Goblin
    // Golem artifact creature token"), Goblin Kaboomist ("a colorless artifact token named Land
    // Mine" with "{R}, Sacrifice this token: This token deals 2 damage to target attacking creature
    // without flying.").
    for name in bolt_cards::scripts::W2_L8_SCRIPTED {
        supported(name);
    }
}

#[test]
#[ignore]
fn list_support() {
    let names: Vec<String> = serde_json::from_str(
        &std::fs::read_to_string(std::env::var("HOME").unwrap() + "/bolt-handoff/w2_l8.json").unwrap(),
    )
    .unwrap();
    let t = set("CMD").unwrap();
    for n in names {
        let ok = t.index_of(&n).map(|i| t.supported[i]);
        println!("SUP {n}: {ok:?}");
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn turbulent_shore_enters_untapped_against_eight_lands() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Turbulent Shore");
    act(&mut g, Action::PlayLand(l));
    assert!(!g.obj(l).tapped, "the opponent controls 25 lands");
}

#[test]
fn manalith_taps_for_any_color() {
    let mut g = game2();
    let m = put(&mut g, 0, "Manalith");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(m, 2));
    assert!(g.players[0].pool[0].colors[2]);
}

#[test]
fn mass_hysteria_gives_every_creature_haste() {
    let mut g = game2();
    put(&mut g, 0, "Mass Hysteria");
    let b = g.add_card(1, cid("Grizzly Bears"), Zone::Battlefield);
    let c = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    assert!(g.keywords(b).has(Keywords::HASTE));
    assert!(g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn triton_shorestalker_cant_be_blocked() {
    let mut g = game2();
    let t = put(&mut g, 0, "Triton Shorestalker");
    assert!(g.keywords(t).has(Keywords::UNBLOCKABLE));
}

#[test]
fn tormods_crypt_exiles_a_graveyard() {
    let mut g = game2();
    let c = put(&mut g, 0, "Tormod's Crypt");
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(x).zone, Zone::Exile);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn goblin_rally_makes_four_goblins() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 4);
}

#[test]
fn savage_twister_deals_x_to_each_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn spectral_flight_pumps_and_gives_flying() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Spectral Flight");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn troop_of_ponies_fetches_one_to_play_and_one_to_hand() {
    let mut g = game2();
    let t = put(&mut g, 0, "Troop of Ponies");
    let lands = g.permanents(0).count();
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), lands, "one land in, the Troop out");
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn thirsting_roots_fetches_a_basic_or_proliferates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Thirsting Roots");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h, "the Roots out, a basic in");
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Thirsting Roots");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else {
            l[0]
        }
    });
    assert_eq!(g.power(b), 4, "proliferated to two counters");
}

#[test]
fn warg_tactics_kills_a_flier_or_grows_your_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Warg Tactics");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    let mut g = game2();
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Warg Tactics");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(bird)]));
    assert_eq!(g.obj(bird).zone, Zone::Graveyard);
}

#[test]
fn goblin_trashmaster_pumps_goblins_and_sacrifices_one_for_an_artifact() {
    let mut g = game2();
    let tm = put(&mut g, 0, "Goblin Trashmaster");
    let gob = put(&mut g, 0, "Skirk Prospector");
    assert_eq!(g.power(gob), 2);
    assert_eq!(g.power(tm), 3, "other Goblins only");
    let m = put(&mut g, 1, "Manalith");
    act(&mut g, Action::ActivateWith(tm, 0, gob));
    run(&mut g, pick(vec![Target::Object(m)]));
    assert_eq!(g.obj(gob).zone, Zone::Graveyard);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn pia_and_kiran_make_thopters_and_fling_them() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Pia and Kiran Nalaar");
    cast_with(&mut g, p, first);
    let th = tokens(&g, 0, "Thopter");
    assert_eq!(th.len(), 2);
    let pk = named(&g, 0, "Pia and Kiran Nalaar")[0];
    let before = life(&g)[1];
    act(&mut g, Action::ActivateWith(pk, 0, th[0]));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], before - 2);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
}

#[test]
fn confusticate_and_bebother_loots_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Confusticate and Bebother");
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h, "-1 cast, +2, -1");
}

#[test]
fn abandon_attachments_discards_to_draw_two() {
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Abandon Attachments");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), h, "-1 cast, -1 discard, +2");
}

#[test]
fn hallowed_spiritkeeper_leaves_a_spirit_per_creature_card() {
    let mut g = game2();
    put(&mut g, 0, "Hallowed Spiritkeeper");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let sp = tokens(&g, 0, "Spirit");
    assert_eq!(sp.len(), 3, "itself and two Bears");
    assert!(g.keywords(sp[0]).has(Keywords::FLYING));
}

#[test]
fn sunrise_sovereign_pumps_other_giants() {
    let mut g = game2();
    let a = put(&mut g, 0, "Sunrise Sovereign");
    assert_eq!(g.power(a), 5, "other Giants only");
    let b = put(&mut g, 0, "Sunrise Sovereign");
    assert_eq!(g.power(a), 7);
    assert_eq!(g.toughness(b), 7);
    assert!(g.keywords(a).has(Keywords::TRAMPLE));
}

#[test]
fn void_beckoner_cycles_for_a_deathtouch_counter() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = hand(&mut g, 0, "Void Beckoner");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(hand_len(&g, 0), n, "-1 cycled, +1 drawn");
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn captain_lannery_storm_makes_treasure_and_grows_on_sacrificing_it() {
    let mut g = game2();
    let c = put(&mut g, 0, "Captain Lannery Storm");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1);
    assert_eq!(g.power(c), 2);
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(t[0], 0));
    run(&mut g, first);
    assert_eq!(g.power(c), 3);
}

#[test]
fn foundry_street_denizen_grows_when_a_red_creature_enters() {
    let mut g = game2();
    let d = put(&mut g, 0, "Foundry Street Denizen");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(d), 1, "not red");
    let r = hand(&mut g, 0, "Goblin Trashmaster");
    cast_with(&mut g, r, first);
    assert_eq!(g.power(d), 3, "+1/+0, and the Trashmaster pumps Goblins");
}

#[test]
fn angelfire_ignition_grows_and_flashes_back() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Angelfire Ignition");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    for k in [
        Keywords::VIGILANCE,
        Keywords::TRAMPLE,
        Keywords::LIFELINK,
        Keywords::INDESTRUCTIBLE,
        Keywords::HASTE,
    ] {
        assert!(g.keywords(b).has(k));
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 6);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn weathered_wayfarer_fetches_only_when_behind_on_lands() {
    let mut g = game2();
    let w = put(&mut g, 0, "Weathered Wayfarer");
    assert!(
        !g.legal_actions().contains(&Action::Activate(w, 0)),
        "even on lands"
    );
    put(&mut g, 1, "Plains");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn prismatic_omen_makes_your_lands_every_basic_type() {
    let mut g = game2();
    let p = put(&mut g, 0, "Plains");
    g.manual_mana[0] = true;
    assert!(!g.legal_actions().contains(&Action::TapForMana(p, 4)));
    put(&mut g, 0, "Prismatic Omen");
    act(&mut g, Action::TapForMana(p, 4));
    assert!(g.players[0].pool[0].colors[4], "a Plains taps for green");
}

#[test]
fn research_thief_draws_when_an_artifact_creature_connects() {
    let mut g = game2();
    let r = put(&mut g, 0, "Research Thief");
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(r));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 40 - 5);
    assert_eq!(hand_len(&g, 0), n + 1, "the Thief, not the Bears");
}

#[test]
fn smitten_swordmaster_curries_favor_per_knight() {
    let mut g = game2();
    put(&mut g, 0, "Smitten Swordmaster // Curry Favor");
    put(&mut g, 0, "Smitten Swordmaster // Curry Favor");
    let c = hand(&mut g, 0, "Smitten Swordmaster // Curry Favor");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 38], "two Knights");
    assert_eq!(g.obj(c).zone, Zone::Exile, "on an adventure");
}

#[test]
fn laurine_sacrifices_to_goad() {
    let mut g = game2();
    let l = put(&mut g, 0, "Laurine, the Diversion");
    let fodder = put(&mut g, 0, "Manalith");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(l, 0, fodder));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard, "an artifact");
    assert!(g.is_goaded(theirs));
}

#[test]
fn nath_makes_an_opponent_discard_at_random_and_makes_elves() {
    let mut g = game2();
    put(&mut g, 0, "Nath of the Gilt-Leaf");
    hand(&mut g, 1, "Grizzly Bears");
    let n = hand_len(&g, 1);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(hand_len(&g, 1), n - 1, "one at random");
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
}

#[test]
fn conjurers_bauble_tucks_a_card_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Conjurer's Bauble");
    let x = graveyard(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Library);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}
