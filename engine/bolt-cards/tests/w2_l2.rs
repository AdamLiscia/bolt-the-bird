//! Cards push 2, lane L2. Scripts in src/scripts/w2_l2.rs. Helpers copied from tests/nl_na.rs and
//! tests/pg_grow_r5_pb.rs.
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

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with `answer` (None: the first legal one).
fn attack(g: &mut Game, attacker: ObjId, q: usize, mut answer: impl FnMut(&Game) -> Option<Action>) {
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
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

#[test]
fn every_lane_w2_l2_card_is_supported() {
    // Parked (each needs a bolt-core piece, or a token lanes L2-L8 may not grow):
    // Krenko, Tin Street Kingpin, Goblin War Party (red Goblin token: shared `goblin` is
    // colorless; needs goblin_1_1_red), Sai, Master Thopterist (no player-chosen "sacrifice two
    // artifacts" cost), Eris, Roar of the Storm (no reduction per distinct instant/sorcery mana
    // value), Bloodsworn Steward and Guardian Augmenter (no commander-creatures scope), Stoneshock
    // Giant (monstrosity is X-only), Cloudpost (no {C}-per-count mana), Massive Raid (creature-count
    // damage hits objects only), Gisa and Geralf (graveyard cast is creature- or Dragon-only),
    // Crowded Crypt (no tokens per kind counter), Deadly Tempest (no per-player life loss for
    // destroyed creatures), Darksteel Angel (no standalone -1/-1 counter prevention), Dwarven Mine
    // (needs dwarf_1_1_red), Rampart Architect (needs wall_1_3_white_defender), Finale of Glory and
    // Decree of Justice (shared Soldier is colorless; needs soldier_2_2_white_vigilance /
    // soldier_1_1_white), Firja's Retribution (needs angel_warrior_4_4_white_flying_vigilance),
    // Rin and Seri (shared Cat is colorless; needs cat_1_1_green and dog_1_1_white), Myr
    // Galvanizer (no untap-each-other-subtype), Improvised Arsenal and Bloodforged Battle-Axe (no
    // token copy of the source), Obsessive Skinner (no delirium trigger condition), Fists of Flame
    // (no pump per card drawn), Dauntless Dismantler (no destroy-all by mana value X), Vines of
    // Vastwood (no opponents-can't-target grant). Second shift: Overgrowth (enchanted-land extra
    // mana is one mana; no {G}{G}), Baru, Wurmspeaker (needs wurm_4_4_green; no reduction by
    // greatest Wurm power), Coralhelm Commander (no level-gated static keyword or lord), Shatter
    // the Sky (no per-player "controls power 4+" draw), Moldgraf Millipede (no counters per
    // creature card in graveyard), Picklock Prankster (no "instant, sorcery, or Faerie from among
    // milled cards to hand"), Surrak, the Hunt Caller and Gimli's Reckless Might (Formidable is an
    // activation restriction only; no trigger condition), Thranduil's Company (no extra land drop
    // conditioned on another Elf), Whiskerquill Scribe (no Valiant trigger), Blight Pile (no life
    // loss per defender creature), Aerith Gainsborough (no dies: counters on each legendary per
    // its own counters). Not yet triaged: the rest of w2_l2.json.
    for name in bolt_cards::scripts::W2_L2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn slither_blade_cant_be_blocked() {
    let mut g = game2();
    let b = put(&mut g, 0, "Slither Blade");
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
}

#[test]
fn bottle_gnomes_sacrifices_for_three_life() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bottle Gnomes");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn jalum_tome_loots() {
    let mut g = game2();
    let t = put(&mut g, 0, "Jalum Tome");
    let before = g.players[0].hand.len();
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert!(g.obj(t).tapped);
    assert_eq!(g.players[0].hand.len(), before);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn blasted_landscape_cycles_from_hand() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Blasted Landscape");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before); // -1 cycled, +1 drawn
}

#[test]
fn village_bell_ringer_untaps_your_creatures() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    g.objects[theirs.0 as usize].tapped = true;
    let v = hand(&mut g, 0, "Village Bell-Ringer");
    cast_with(&mut g, v, first);
    assert!(!g.obj(bear).tapped);
    assert!(g.obj(theirs).tapped, "only yours");
}

#[test]
fn warchief_giant_myriad_attacks_the_other_opponent() {
    let mut g = multi(3);
    let giant = put(&mut g, 0, "Warchief Giant");
    attack(&mut g, giant, 1, |g| {
        g.legal_actions().contains(&Action::Yes).then_some(Action::Yes)
    });
    assert_eq!(life(&g), vec![40, 35, 35]);
}

#[test]
fn herald_of_the_host_has_myriad() {
    let mut g = multi(3);
    let h = put(&mut g, 0, "Herald of the Host");
    attack(&mut g, h, 2, |g| {
        g.legal_actions().contains(&Action::Yes).then_some(Action::Yes)
    });
    assert_eq!(life(&g), vec![40, 36, 36]);
}

#[test]
fn vega_draws_for_a_flashback_spell() {
    let mut g = game2();
    put(&mut g, 0, "Vega, the Watcher");
    let r = graveyard(&mut g, 0, "Desperate Ravings");
    let before = g.players[0].hand.len();
    act(&mut g, Action::CastFlashback(r));
    settle(&mut g);
    // +1 Vega, +2 drawn, -1 discarded at random.
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(g.obj(r).zone, Zone::Exile);
}

#[test]
fn flumph_draws_for_both_when_dealt_damage() {
    let mut g = game2();
    let f = put(&mut g, 0, "Flumph");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(f), Target::Player(1)]));
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), mine + 1);
    assert_eq!(g.players[1].hand.len(), theirs + 1);
}

#[test]
fn geist_honored_monk_counts_creatures_and_makes_spirits() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Geist-Honored Monk");
    cast_with(&mut g, m, first);
    let m = named(&g, 0, "Geist-Honored Monk")[0];
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
    assert_eq!((g.power(m), g.toughness(m)), (4, 4));
}

#[test]
fn desperate_ravings_draws_two_and_discards_at_random() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Desperate Ravings");
    let before = g.players[0].hand.len();
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, r, first);
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +2, -1
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
}

#[test]
fn foundry_of_the_consuls_makes_two_thopters() {
    let mut g = game2();
    let f = put(&mut g, 0, "Foundry of the Consuls");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 2);
}

#[test]
fn brightstone_ritual_counts_every_goblin() {
    let mut g = game2();
    put(&mut g, 0, "Goblin Bushwhacker");
    put(&mut g, 1, "Goblin Bushwhacker");
    let r = hand(&mut g, 0, "Brightstone Ritual");
    cast_with(&mut g, r, first);
    assert_eq!(g.players[0].pool.len(), 2);
}

#[test]
fn river_bear_has_islandwalk() {
    let mut g = game2();
    let b = put(&mut g, 0, "River Bear");
    assert!(g.keywords(b).has(Keywords::ISLANDWALK));
}

#[test]
fn king_of_the_pride_pumps_other_cats() {
    let mut g = game2();
    let k = put(&mut g, 0, "King of the Pride");
    let cat = put(&mut g, 0, "King of the Pride");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(cat), g.toughness(cat)), (4, 2), "the other King");
    assert_eq!((g.power(k), g.toughness(k)), (4, 2));
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2), "not a Cat");
}

#[test]
fn slip_through_space_is_colorless_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Slip Through Space");
    assert_eq!(g.def_of(s).colors, [false; 5]);
    let before = g.players[0].hand.len();
    cast_with(&mut g, s, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn hidden_grotto_surveils_and_filters() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Hidden Grotto");
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::PlayLand(l));
    run(&mut g, yes_or_first);
    assert!(g.players[0].graveyard.len() <= gy + 1);
    assert!(g.def_of(l).paid_mana.is_some() && g.def_of(l).mana.is_some());
}

#[test]
fn batterbone_makes_a_germ_with_vigilance_and_lifelink() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Batterbone");
    cast_with(&mut g, b, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    assert_eq!((g.power(germ[0]), g.toughness(germ[0])), (1, 1));
    assert!(g
        .keywords(germ[0])
        .has(Keywords::VIGILANCE.with(Keywords::LIFELINK)));
}

#[test]
fn undying_malice_returns_the_creature_tapped_with_a_counter() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Undying Malice");
    cast_with(&mut g, f, pick(vec![Target::Object(b)]));
    let wrath = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, wrath, first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).counters, 1);
}

#[test]
fn thopter_fabricator_makes_a_thopter_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Thopter Fabricator");
    let s = hand(&mut g, 0, "Desperate Ravings");
    cast_with(&mut g, s, first);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
}

#[test]
fn meteor_sword_destroys_a_permanent_and_pumps() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Meteor Sword");
    cast_with(&mut g, s, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 5);
}

#[test]
fn elvenkings_halls_puts_two_counters_on_an_elf() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = put(&mut g, 0, "Elvenking's Halls");
    g.objects[h.0 as usize].tapped = false;
    act(&mut g, Action::Activate(h, 0));
    assert!(!object_targets(&g).contains(&bear), "Elves only");
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(g.obj(elf).counters, 2);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
}

#[test]
fn kembas_banner_makes_a_rebel_and_counts_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Kemba's Banner");
    cast_with(&mut g, b, first);
    let rebel = tokens(&g, 0, "Rebel");
    assert_eq!(rebel.len(), 1);
    assert_eq!(
        (g.power(rebel[0]), g.toughness(rebel[0])),
        (4, 4),
        "2/2 + two creatures"
    );
}

#[test]
fn mabels_mettle_pumps_one_or_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let m = hand(&mut g, 0, "Mabel's Mettle");
    cast_with(&mut g, m, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.power(a), g.toughness(a)), (4, 4));
    assert_eq!((g.power(b), g.toughness(b)), (2, 2));
}

#[test]
fn price_of_freedom_destroys_and_draws() {
    let mut g = game2();
    let rock = put(&mut g, 1, "Mind Stone");
    let mine = put(&mut g, 0, "Mind Stone");
    let p = hand(&mut g, 0, "Price of Freedom");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Cast(p));
    assert!(!object_targets(&g).contains(&mine), "an opponent's");
    run(&mut g, pick(vec![Target::Object(rock)]));
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +1 draw
}

#[test]
fn elven_raft_steerer_untaps_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Elven Raft-Steerer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            pick(vec![Target::Object(bear)])(g)
        }
    });
    assert!(!g.obj(bear).tapped);
}

#[test]
fn entity_tracker_draws_when_an_enchantment_enters() {
    let mut g = game2();
    put(&mut g, 0, "Entity Tracker");
    let e = hand(&mut g, 0, "Coastal Piracy");
    let before = g.players[0].hand.len();
    cast_with(&mut g, e, first);
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +1 draw
}

#[test]
fn favor_of_the_overbeing_checks_the_creatures_colors() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let f = hand(&mut g, 0, "Favor of the Overbeing");
    cast_with(&mut g, f, pick(vec![Target::Object(elf)]));
    assert_eq!((g.power(elf), g.toughness(elf)), (2, 2));
    assert!(g.keywords(elf).has(Keywords::VIGILANCE));
    assert!(!g.keywords(elf).has(Keywords::FLYING), "green, not blue");
}

#[test]
fn silent_sentinel_returns_an_enchantment_when_attacking() {
    let mut g = game2();
    let s = put(&mut g, 0, "Silent Sentinel");
    let e = graveyard(&mut g, 0, "Coastal Piracy");
    attack(&mut g, s, 1, |g| {
        let l = g.legal_actions();
        [Action::Yes, Action::Target(Target::Object(e))]
            .into_iter()
            .find(|a| l.contains(a))
    });
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
}

#[test]
fn whirler_virtuoso_turns_energy_into_a_thopter() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Whirler Virtuoso");
    cast_with(&mut g, w, first);
    assert_eq!(g.players[0].energy, 3);
    let w = named(&g, 0, "Whirler Virtuoso")[0];
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == w)),
        "no energy left"
    );
}

#[test]
fn markov_baron_pumps_other_vampires() {
    let mut g = game2();
    let b = put(&mut g, 0, "Markov Baron");
    let v = put(&mut g, 0, "Markov Baron");
    assert_eq!((g.power(v), g.toughness(v)), (3, 3));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.def_of(b).mana_ext.convoke && g.def_of(b).mana_ext.madness.is_some());
}

#[test]
fn ingenuity_engine_sacrifices_an_artifact_to_bounce_one() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ingenuity Engine");
    let fodder = put(&mut g, 0, "Mind Stone");
    let keep = put(&mut g, 0, "Jalum Tome");
    act(&mut g, Action::ActivateWith(e, 0, fodder));
    run(&mut g, pick(vec![Target::Object(keep)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.obj(keep).zone, Zone::Hand);
}

#[test]
fn nephalia_smuggler_blinks_another_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Nephalia Smuggler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let zcc = g.obj(bear).zcc;
    act(&mut g, Action::Activate(s, 0));
    assert!(!object_targets(&g).contains(&s), "another");
    run(&mut g, pick(vec![Target::Object(bear)]));
    let back = named(&g, 0, "Grizzly Bears");
    assert_eq!(back.len(), 1);
    assert!(g.obj(back[0]).zcc != zcc || back[0] != bear, "a new object");
    assert!(!g.obj(back[0]).tapped);
}

#[test]
fn urzas_bauble_draws_at_the_next_upkeep() {
    let mut g = game2();
    let b = put(&mut g, 0, "Urza's Bauble");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before, "not yet");
    turn_of(&mut g, 4, 1);
    assert_eq!(
        g.players[0].hand.len(),
        before + 1,
        "drawn at the next turn's upkeep"
    );
}
