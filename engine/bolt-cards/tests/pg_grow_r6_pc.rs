//! Pool-grow round 6 (lane PC): the 54 cards of grow_rounds.json[5]. Engine pieces in game/gr_pc6.rs.
//! Cards whose text mentions opponents or players are also tested at 4 seats.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn every_round_six_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R6_PC_SCRIPTED {
        supported(name);
    }
}

/// The mana in `p`'s pool that can be `color` (WUBRG index).
fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// The activation of `id`'s ability `n` offered now.
fn activate(g: &mut Game, id: ObjId, n: usize) {
    let a = Action::Activate(id, n);
    assert!(
        g.legal_actions().contains(&a),
        "{a:?} not offered: {:?}",
        g.legal_actions()
    );
    act(g, a);
}

#[test]
fn twitching_dolls_spider_is_a_green_two_two_with_reach() {
    let mut g = game2();
    let doll = put(&mut g, 0, "Twitching Doll");
    g.objects[doll.0 as usize].kind_counters = 3; // three nest counters
    g.objects[doll.0 as usize].counters = 1; // and a +1/+1 counter: "each counter"
    activate(&mut g, doll, 1);
    run(&mut g, first);
    assert_eq!(g.obj(doll).zone, Zone::Graveyard);
    let spiders = named(&g, 0, "Spider");
    assert_eq!(spiders.len(), 4, "every counter, as it last existed");
    let s = spiders[0];
    assert!(g.is_token(s));
    assert_eq!((g.power(s), g.toughness(s)), (2, 2));
    assert!(g.keywords(s).has(Keywords::REACH));
    assert_eq!(g.colors_of(s), [false, false, false, false, true]);
}

#[test]
fn turbulent_lands_count_every_opponents_lands_together() {
    // Two players: the opponent's lands alone.
    for (opp, tapped) in [(8, false), (7, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..opp {
            put(&mut g, 1, "Forest");
        }
        let fen = hand(&mut g, 0, "Turbulent Fen");
        act(&mut g, Action::PlayLand(fen));
        run(&mut g, first);
        assert_eq!(g.obj(fen).tapped, tapped, "{opp} opposing lands");
    }
    // Four players: three opponents' lands, counted together (CR 102.2: all of them).
    for (each, tapped) in [(3, false), (2, true)] {
        let mut g = game_with(4, 0);
        for q in 1..4 {
            for _ in 0..each {
                put(&mut g, q, "Forest");
            }
        }
        // Your own lands don't count.
        for _ in 0..10 {
            put(&mut g, 0, "Forest");
        }
        let springs = hand(&mut g, 0, "Turbulent Springs");
        act(&mut g, Action::PlayLand(springs));
        run(&mut g, first);
        assert_eq!(g.obj(springs).tapped, tapped, "{} opposing lands", 3 * each);
    }
}

#[test]
fn pit_of_offerings_taps_for_the_exiled_cards_colors() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    let counter = graveyard(&mut g, 1, "Counterspell");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let pit = hand(&mut g, 0, "Pit of Offerings");
    act(&mut g, Action::PlayLand(pit));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for t in [bolt, counter] {
            if l.contains(&Action::Target(Target::Object(t))) {
                return Action::Target(Target::Object(t));
            }
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(g.obj(counter).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "up to three: two chosen");
    assert!(g.obj(pit).tapped, "enters tapped");
    g.objects[pit.0 as usize].tapped = false;
    let m: Vec<_> = g
        .mana_sources(0)
        .into_iter()
        .filter(|(x, _)| *x == pit)
        .map(|(_, m)| m)
        .collect();
    assert_eq!(m.len(), 1);
    assert!(m[0].colorless, "{{C}}");
    assert_eq!(m[0].colors, [false, true, false, true, false], "blue or red");
}

#[test]
fn rite_of_flame_counts_namesakes_in_every_graveyard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        graveyard(&mut g, 0, "Rite of Flame");
        graveyard(&mut g, n - 1, "Rite of Flame");
        let rite = hand(&mut g, 0, "Rite of Flame");
        g.players[0].pool.clear();
        cast_with(&mut g, rite, first);
        // {R}{R}, then {R} for each of the two in graveyards (the resolving one is on the stack).
        assert_eq!(pool_can(&g, 0, 3), 4, "{n} seats");
    }
}

#[test]
fn sacrifice_and_burnt_offering_add_the_sacrificed_creatures_mana_value() {
    for (name, red) in [("Sacrifice", false), ("Burnt Offering", true)] {
        let mut g = game2();
        let wurm = put(&mut g, 0, "Colossal Dreadmaw"); // mana value 6
        let spell = hand(&mut g, 0, name);
        g.players[0].pool.clear();
        act(&mut g, Action::CastWith(spell, wurm));
        run(&mut g, first);
        assert_eq!(g.obj(wurm).zone, Zone::Graveyard);
        assert_eq!(pool_can(&g, 0, 2), 6, "{name}: six black");
        assert_eq!(pool_can(&g, 0, 3), if red { 6 } else { 0 }, "{name}: or red");
    }
}

#[test]
fn emerald_charm_takes_flying_away_until_end_of_turn() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let charm = hand(&mut g, 0, "Emerald Charm");
    act(&mut g, Action::CastModal(charm, 2));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert!(!g.keywords(angel).has(Keywords::FLYING));
    assert!(g.keywords(angel).has(Keywords::VIGILANCE), "only flying");
    g.start_turn(4, 1);
    assert!(g.keywords(angel).has(Keywords::FLYING), "until end of turn");
}

#[test]
fn witherbloom_charm_draws_only_if_a_permanent_was_sacrificed() {
    for sacrifice in [true, false] {
        let mut g = game2();
        let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
        let charm = hand(&mut g, 0, "Witherbloom Charm");
        let before = g.players[0].hand.len();
        act(&mut g, Action::CastModal(charm, 0));
        run(&mut g, |g: &Game| {
            if matches!(g.decision, Some(Decision::SacrificeNonland)) {
                let l = g.legal_actions();
                assert!(l.contains(&Action::Pick(land)), "any permanent, lands too");
                if sacrifice {
                    Action::Pick(land)
                } else {
                    Action::No
                }
            } else {
                first(g)
            }
        });
        let drawn = g.players[0].hand.len() + 1 - before;
        assert_eq!(drawn, if sacrifice { 2 } else { 0 });
        assert_eq!(g.obj(land).zone == Zone::Graveyard, sacrifice);
    }
}

#[test]
fn shallow_grave_returns_the_top_creature_with_haste_then_exiles_it() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let wurm = graveyard(&mut g, 0, "Colossal Dreadmaw");
    graveyard(&mut g, 0, "Lightning Bolt"); // on top, not a creature
    let grave = hand(&mut g, 0, "Shallow Grave");
    cast_with(&mut g, grave, first);
    assert_eq!(g.obj(wurm).zone, Zone::Battlefield, "the top creature card");
    assert!(g.keywords(wurm).has(Keywords::HASTE));
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(g.obj(wurm).zone, Zone::Exile, "exiled at the next end step");
}

#[test]
fn stinging_study_uses_your_commanders_mana_value() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let cmd = g.commanders[0].expect("commander");
        let x = g.def_of(cmd).cost.mana_value() as usize;
        assert!(x > 0);
        let study = hand(&mut g, 0, "Stinging Study");
        let (h, l) = (g.players[0].hand.len(), g.players[0].life);
        cast_with(&mut g, study, first);
        assert_eq!(g.players[0].hand.len(), h - 1 + x, "{n} seats");
        assert_eq!(g.players[0].life, l - x as i32);
        assert_eq!(life(&g)[1], 40, "only you");
    }
}

#[test]
fn animists_awakening_puts_lands_tapped_untapped_with_spell_mastery() {
    for mastery in [false, true] {
        let mut g = game2();
        let bears = top(&mut g, 0, "Grizzly Bears");
        let forest = top(&mut g, 0, "Forest");
        let island = top(&mut g, 0, "Island");
        if mastery {
            graveyard(&mut g, 0, "Opt");
            graveyard(&mut g, 0, "Lightning Bolt");
        }
        let awaken = hand(&mut g, 0, "Animist's Awakening");
        act(&mut g, Action::CastX(awaken, 3));
        run(&mut g, first);
        for land in [forest, island] {
            assert_eq!(g.obj(land).zone, Zone::Battlefield);
            assert_eq!(g.obj(land).tapped, !mastery);
        }
        assert_eq!(g.obj(bears).zone, Zone::Library);
        assert_eq!(g.players[0].library[0], bears, "the rest on the bottom");
    }
}

#[test]
fn anticausal_vestige_puts_a_small_enough_permanent_onto_the_battlefield_tapped() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Forest");
    }
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    let vestige = put(&mut g, 0, "Anticausal Vestige");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let wurm = hand(&mut g, 0, "Colossal Dreadmaw"); // mana value 6 = six lands: fits
    let snap = hand(&mut g, 0, "Snap");
    act(&mut g, Action::Cast(snap));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::PermanentsFromHandUpTo { .. })) {
            offered = g.legal_actions();
            return Action::Pick(wurm);
        }
        pick(vec![Target::Object(vestige)])(g)
    });
    assert!(offered.contains(&Action::Pick(bears)));
    assert!(offered.contains(&Action::Pick(wurm)));
    assert_eq!(g.obj(vestige).zone, Zone::Hand, "Snap returned it");
    assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
    assert!(g.obj(wurm).tapped, "onto the battlefield tapped");
    assert_eq!(g.obj(bears).zone, Zone::Hand, "only one");
    // Fewer lands than its mana value: not offered.
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Forest");
    }
    let vestige = put(&mut g, 0, "Anticausal Vestige");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let wurm = hand(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Island");
    let snap = hand(&mut g, 0, "Snap");
    act(&mut g, Action::Cast(snap));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::PermanentsFromHandUpTo { .. })) {
            offered = g.legal_actions();
            return Action::Pick(bears);
        }
        pick(vec![Target::Object(vestige)])(g)
    });
    assert!(offered.contains(&Action::Pick(bears)));
    assert!(!offered.contains(&Action::Pick(wurm)), "mana value 6 > 3 lands");
    assert!(g.obj(bears).tapped);
}

#[test]
fn archmage_of_echoes_copies_only_faerie_or_wizard_permanent_spells() {
    let mut g = game2();
    put(&mut g, 0, "Archmage of Echoes");
    let wizard = hand(&mut g, 0, "Archaeomancer"); // a Human Wizard
    cast_with(&mut g, wizard, first);
    assert_eq!(named(&g, 0, "Archaeomancer").len(), 2, "the spell and its copy");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "not a Faerie or Wizard");
}

#[test]
fn cavalier_of_flame_dying_hits_each_opponent_and_their_planeswalkers() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let cav = put(&mut g, 0, "Cavalier of Flame");
        for _ in 0..3 {
            graveyard(&mut g, 0, "Forest");
        }
        graveyard(&mut g, 1, "Forest"); // not yours: doesn't count
        let bellows = hand(&mut g, 0, "Spitebellows");
        act(&mut g, Action::CastAlternative(bellows)); // evoke
        run(&mut g, pick(vec![Target::Object(cav)]));
        assert_eq!(g.obj(bellows).zone, Zone::Graveyard, "evoked");
        assert_eq!(g.obj(cav).zone, Zone::Graveyard, "6 damage");
        let l = life(&g);
        assert_eq!(l[0], 40, "{n} seats: not you");
        for q in 1..n {
            assert_eq!(l[q], 37, "{n} seats: three land cards");
        }
    }
}

#[test]
fn eladamri_gives_other_elves_forestwalk_and_shroud() {
    let mut g = game2();
    let eladamri = put(&mut g, 0, "Eladamri, Lord of Leaves");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Elvish Mystic");
    let bears = put(&mut g, 0, "Grizzly Bears");
    for e in [elves, theirs] {
        assert!(g.keywords(e).has(Keywords::FORESTWALK));
        assert!(g.keywords(e).has(Keywords::SHROUD));
    }
    assert!(!g.keywords(eladamri).has(Keywords::SHROUD), "other Elves");
    assert!(!g.keywords(bears).has(Keywords::SHROUD));
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Object(elves))));
    assert!(l.contains(&Action::Target(Target::Object(eladamri))));
}

#[test]
fn norwood_priestess_puts_a_green_creature_in_before_attackers() {
    let mut g = game2();
    let priestess = put(&mut g, 0, "Norwood Priestess");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let angel = hand(&mut g, 0, "Serra Angel");
    activate(&mut g, priestess, 0);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        offered = g.legal_actions();
        Action::Pick(bears)
    });
    assert!(!offered.contains(&Action::Pick(angel)), "green only");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    // After attackers are declared: not this turn.
    let mut g = game2();
    let priestess = put(&mut g, 0, "Norwood Priestess");
    hand(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(!g.legal_actions().contains(&Action::Activate(priestess, 0)));
    // Not on an opponent's turn.
    g.start_turn(4, 1);
    assert!(!g.legal_actions().contains(&Action::Activate(priestess, 0)));
}

#[test]
fn ouroboroid_puts_its_power_in_counters_on_each_of_your_creatures() {
    let mut g = game2();
    let o = put(&mut g, 0, "Ouroboroid");
    let x = g.power(o);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.obj(bears).counters, x);
    assert_eq!(g.obj(o).counters, x);
    assert_eq!(g.obj(theirs).counters, 0);
}

#[test]
fn thundermane_dragon_casts_big_creatures_off_the_top_with_haste() {
    let mut g = game2();
    put(&mut g, 0, "Thundermane Dragon");
    let wurm = top(&mut g, 0, "Colossal Dreadmaw");
    assert!(g.legal_actions().contains(&Action::Cast(wurm)));
    cast_with(&mut g, wurm, first);
    assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
    assert!(g.keywords(wurm).has(Keywords::HASTE));
    let bears = top(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Cast(bears)), "power 2");
    // Cast from hand: no haste.
    let other = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, other, first);
    assert!(!g.keywords(other).has(Keywords::HASTE));
    g.start_turn(4, 1);
    assert!(!g.keywords(wurm).has(Keywords::HASTE), "until end of turn");
}

#[test]
fn evendo_adds_green_per_creature_at_twelve_charge_counters() {
    let mut g = game2();
    let evendo = put(&mut g, 0, "Evendo, Waking Haven");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(evendo, 1)),
        "11 or fewer"
    );
    g.objects[evendo.0 as usize].kind_counters = 12;
    g.players[0].pool.clear();
    activate(&mut g, evendo, 1);
    run(&mut g, first);
    assert_eq!(pool_can(&g, 0, 4), 2, "two creatures you control");
}

#[test]
fn midnight_guard_untaps_when_any_creature_enters() {
    let mut g = multi(4);
    let guard = put(&mut g, 0, "Midnight Guard");
    g.objects[guard.0 as usize].tapped = true;
    g.start_turn(4, 2);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    advance(&mut g, |g| {
        g.pending == Pending::Priority(2) && g.step == Step::Main1
    });
    cast_with(&mut g, bears, first);
    assert!(!g.obj(guard).tapped, "an opponent's creature");
}

#[test]
fn recruiter_and_poacher_search_their_cards() {
    let mut g = game2();
    let bears = top(&mut g, 0, "Grizzly Bears");
    let wurm = top(&mut g, 0, "Colossal Dreadmaw");
    let recruiter = hand(&mut g, 0, "Recruiter of the Guard");
    act(&mut g, Action::Cast(recruiter));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            offered = l;
            return Action::Pick(bears);
        }
        yes_or_first(g)
    });
    assert!(!offered.contains(&Action::Pick(wurm)), "toughness 6");
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    let poacher = put(&mut g, 0, "Skyshroud Poacher");
    let elves = top(&mut g, 0, "Llanowar Elves");
    activate(&mut g, poacher, 0);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(elves)) {
            offered = l;
            return Action::Pick(elves);
        }
        first(g)
    });
    assert!(!offered.contains(&Action::Pick(wurm)), "not an Elf");
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);
}

#[test]
fn timetwister_refills_every_player_at_four_seats() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for q in 0..n {
            graveyard(&mut g, q, "Opt");
            hand(&mut g, q, "Opt");
        }
        let tw = hand(&mut g, 0, "Timetwister");
        cast_with(&mut g, tw, first);
        for q in 0..n {
            assert_eq!(g.players[q].hand.len(), 7, "{n} seats, player {q}");
            let opts = g.players[q]
                .graveyard
                .iter()
                .filter(|&&c| g.def_of(c).name == "Opt")
                .count();
            assert_eq!(opts, 0, "graveyard shuffled in");
        }
    }
}

#[test]
fn scholar_of_the_ages_returns_two_different_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Opt");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Shock"); // not yours
    let scholar = hand(&mut g, 0, "Scholar of the Ages");
    act(&mut g, Action::Cast(scholar));
    let mut seen: Vec<Vec<Action>> = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen.push(l.clone());
        }
        first(g)
    });
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert!(seen.len() >= 2);
    assert!(
        !seen[1].contains(&seen[0][0]),
        "CR 115.3: not the same card twice"
    );
}

#[test]
fn eumidian_hatchery_leaves_an_insect_per_hatchling_counter() {
    let mut g = game2();
    let hatchery = put(&mut g, 0, "Eumidian Hatchery");
    let life0 = g.players[0].life;
    activate(&mut g, hatchery, 0);
    run(&mut g, first);
    assert_eq!(g.players[0].life, life0 - 1, "pay 1 life");
    assert_eq!(g.obj(hatchery).kind_counters, 1);
    g.objects[hatchery.0 as usize].kind_counters = 2;
    let charm = hand(&mut g, 0, "Witherbloom Charm");
    act(&mut g, Action::CastModal(charm, 0));
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::SacrificeNonland)) {
            Action::Pick(hatchery)
        } else {
            first(g)
        }
    });
    let insects = named(&g, 0, "Insect");
    assert_eq!(insects.len(), 2);
    assert!(g.keywords(insects[0]).has(Keywords::FLYING));
}

#[test]
fn agonasaur_rex_cycling_pumps_up_to_one_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rex = hand(&mut g, 0, "Agonasaur Rex");
    let h = g.players[0].hand.len();
    activate(&mut g, rex, 0);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(rex).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h, "cycled: discard one, draw one");
    assert_eq!(g.obj(bears).counters, 2);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn presence_of_gond_lets_the_enchanted_creature_make_elf_warriors() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Presence of Gond");
    cast_with(&mut g, aura, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(aura).zone, Zone::Battlefield);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == aura || *x == bears))
        .expect("the granted {T} ability");
    act(&mut g, a);
    run(&mut g, first);
    assert!(g.obj(bears).tapped, "{{T}}: the enchanted creature");
    assert_eq!(tokens(&g, 0, "Elf Warrior"), 1);
}

#[test]
fn growing_rites_transforms_with_four_creatures_and_taps_for_green_per_creature() {
    let mut g = game2();
    let rites = put(
        &mut g,
        0,
        "Growing Rites of Itlimoc // Itlimoc, Cradle of the Sun",
    );
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    advance(&mut g, |g| {
        g.step == Step::End && g.triggered.is_empty() && g.items.is_empty()
    });
    assert!(!g.obj(rites).transformed, "three creatures");
    let mut g = game2();
    let rites = put(
        &mut g,
        0,
        "Growing Rites of Itlimoc // Itlimoc, Cradle of the Sun",
    );
    for _ in 0..4 {
        put(&mut g, 0, "Grizzly Bears");
    }
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert!(g.obj(rites).transformed, "four creatures");
    assert!(g.types_of(rites).land);
}

#[test]
fn daze_returns_an_island_instead_of_its_cost() {
    let mut g = game2();
    let bears = hand(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    // Player 1 has no mana open beyond the cost: Daze counters unless they pay {1}.
    only_lands(&mut g, 1, "Forest", 2);
    act(&mut g, Action::Cast(bears));
    let daze = hand(&mut g, 0, "Daze");
    let islands = named(&g, 0, "Island").len();
    only_lands(&mut g, 0, "Plains", 0);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(
        g.legal_actions().contains(&Action::CastAlternative(daze)),
        "{:?}",
        g.legal_actions()
    );
    act(&mut g, Action::CastAlternative(daze));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else if matches!(g.decision, Some(Decision::PayWithObjects { .. })) {
            first(g) // the Island to return: the player's choice
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(named(&g, 0, "Island").len(), islands - 1, "an Island returned");
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "they couldn't pay {{1}}");
}

const STUDIOUS: &str = "Studious First-Year // Rampant Growth";
const STENSIAN: &str = "Stensian Sanguinist // Exsanguinate";

#[test]
fn studious_first_year_enters_prepared_and_casts_a_copy_of_rampant_growth_once() {
    let mut g = game2();
    let bear = hand(&mut g, 0, STUDIOUS);
    assert!(
        !g.legal_actions().contains(&Action::CastOmen(bear)),
        "not from hand"
    );
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert!(g.is_prepared(bear), "enters prepared");
    let before = lands(&g, 0);
    act(&mut g, Action::CastOmen(bear));
    assert!(!g.is_prepared(bear), "casting the copy unprepares it");
    run(&mut g, first);
    assert_eq!(lands(&g, 0), before + 1, "a basic land");
    let newest = *g
        .battlefield
        .iter()
        .filter(|&&x| g.obj(x).controller == 0)
        .last()
        .unwrap();
    assert!(
        g.types_of(newest).land && g.obj(newest).tapped,
        "onto the battlefield tapped"
    );
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "the creature stays");
    assert!(!g.legal_actions().contains(&Action::CastOmen(bear)));
    // The copy ceased to exist: nothing named Rampant Growth or Studious in the graveyard.
    assert!(g.players[0].graveyard.is_empty());
}

#[test]
fn stensian_sanguinist_is_prepared_when_its_deathtouch_creature_hits_a_player() {
    let mut g = game2();
    let s = put(&mut g, 0, STENSIAN);
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
    assert!(!g.is_prepared(s));
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert_eq!(life(&g)[1], 38);
    assert!(g.is_prepared(s), "that creature dealt combat damage to a player");
}

#[test]
fn exsanguinate_drains_each_opponent_for_x() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let s = put(&mut g, 0, STENSIAN);
        g.become_prepared(s);
        act(&mut g, Action::CastOmen(s));
        run(&mut g, |g: &Game| {
            if matches!(g.decision, Some(Decision::ChooseCastX { .. })) {
                Action::Amount(3)
            } else {
                first(g)
            }
        });
        let l = life(&g);
        for q in 1..n {
            assert_eq!(l[q], 37, "{n} seats");
        }
        assert_eq!(l[0], 40 + 3 * (n as i32 - 1), "the life lost");
        assert!(!g.is_prepared(s));
    }
}

#[test]
fn codie_stops_permanent_spells_and_finds_a_cheaper_instant_or_sorcery() {
    let mut g = game2();
    let codie = put(&mut g, 0, "Codie, Vociferous Codex");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Cast(bears)),
        "no permanent spells"
    );
    let opt = top(&mut g, 0, "Opt");
    let wurm = top(&mut g, 0, "Colossal Dreadmaw"); // on top: not an instant or sorcery
    g.players[0].pool.clear();
    activate(&mut g, codie, 0);
    run(&mut g, first);
    for c in 0..5 {
        assert_eq!(pool_can(&g, 0, c), 1, "{{W}}{{U}}{{B}}{{R}}{{G}}");
    }
    let div = hand(&mut g, 0, "Divination"); // mana value 3
    cast_with(&mut g, div, first);
    assert_eq!(g.obj(opt).zone, Zone::Exile, "mana value 1 < 3");
    assert_eq!(g.players[0].library[0], wurm, "the rest on the bottom");
    assert!(
        g.legal_actions().contains(&Action::Cast(opt)),
        "castable free this turn"
    );
    let h = g.players[0].hand.len();
    cast_with(&mut g, opt, first);
    assert_eq!(g.obj(opt).zone, Zone::Graveyard);
    assert!(g.players[0].hand.len() > h - 1);
    // Only the next spell.
    let lib = g.players[0].library.len();
    let div2 = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div2, first);
    assert_eq!(g.players[0].library.len(), lib - 2, "just the draw");
}

#[test]
fn eladamri_korvecdal_casts_creatures_off_the_top_and_reveals_one_in() {
    let mut g = game2();
    let el = put(&mut g, 0, "Eladamri, Korvecdal");
    let top_bears = top(&mut g, 0, "Grizzly Bears");
    assert!(
        g.legal_actions().contains(&Action::Cast(top_bears)),
        "creature spells from the top"
    );
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Elvish Mystic");
    let wurm = hand(&mut g, 0, "Colossal Dreadmaw");
    // The cost names creatures to tap (`ActivateWith`).
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == el))
        .expect("the ability");
    act(&mut g, a);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::PickOneOf { .. })) {
            offered = g.legal_actions();
            return Action::Pick(wurm);
        }
        first(g)
    });
    assert!(offered.contains(&Action::Pick(top_bears)), "or the top card");
    assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
    assert_eq!(g.obj(top_bears).zone, Zone::Library);
    g.start_turn(4, 1);
    assert!(
        !g.legal_actions().contains(&Action::Activate(el, 0)),
        "only during your turn"
    );
}

#[test]
fn finale_of_promise_casts_an_instant_and_a_sorcery_free_then_exiles_them() {
    let mut g = game2();
    let opt = graveyard(&mut g, 0, "Opt");
    let div = graveyard(&mut g, 0, "Divination");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let finale = hand(&mut g, 0, "Finale of Promise");
    act(&mut g, Action::CastX(finale, 3));
    let mut second = Vec::new();
    let mut slot = 0;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            slot += 1;
            if slot == 1 {
                assert!(l.contains(&Action::Target(Target::Object(div))));
                return Action::Target(Target::Object(opt));
            }
            second = l.clone();
            return Action::Target(Target::Object(div));
        }
        if matches!(g.pending, Pending::FreeCast(_)) {
            for c in [opt, div] {
                if l.contains(&Action::Cast(c)) {
                    return Action::Cast(c);
                }
            }
            return Action::PassPriority;
        }
        first(g)
    });
    free_cast(&mut g, &[opt, div]);
    assert!(
        !second.contains(&Action::Target(Target::Object(bolt))),
        "another instant"
    );
    assert_eq!(g.obj(opt).zone, Zone::Exile, "exiled instead");
    assert_eq!(g.obj(div).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn finale_of_promise_at_ten_copies_each_spell_twice() {
    let mut g = game2();
    let div = graveyard(&mut g, 0, "Divination");
    let finale = hand(&mut g, 0, "Finale of Promise");
    let lib = g.players[0].library.len();
    act(&mut g, Action::CastX(finale, 10));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if l.contains(&Action::Target(Target::Object(div))) {
                return Action::Target(Target::Object(div));
            }
            return no_or_first(g);
        }
        if l.contains(&Action::Cast(div)) {
            return Action::Cast(div);
        }
        if matches!(g.pending, Pending::FreeCast(_)) {
            return Action::PassPriority;
        }
        first(g)
    });
    free_cast(&mut g, &[div]);
    assert_eq!(g.players[0].library.len(), lib - 6, "three Divinations");
    assert_eq!(g.obj(div).zone, Zone::Exile);
}

/// In a free-cast window: casts each of `cards` offered, closes it, then resolves everything.
fn free_cast(g: &mut Game, cards: &[ObjId]) {
    let mut guard = 0;
    while let Pending::FreeCast(_) = g.pending {
        guard += 1;
        assert!(guard < 20);
        let l = g.legal_actions();
        let a = cards
            .iter()
            .map(|&c| Action::Cast(c))
            .find(|a| l.contains(a))
            .unwrap_or(Action::PassPriority);
        act(g, a);
        while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
            let a = first(g);
            act(g, a);
        }
    }
    run(g, first);
}

#[test]
fn finale_of_promises_copies_choose_new_targets() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let finale = hand(&mut g, 0, "Finale of Promise");
    act(&mut g, Action::CastX(finale, 10));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bolt))) {
            return Action::Target(Target::Object(bolt));
        }
        no_or_first(g)
    });
    // Cast Lightning Bolt at the opponent; each copy is then aimed at its caster (CR 707.10c).
    let mut asked = 0;
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::Cast(bolt));
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        match g.pending {
            Pending::ChooseTarget(_) => {
                let t = if g.items.is_empty() {
                    1
                } else {
                    asked += 1;
                    0
                };
                let t = if g.items.iter().any(|i| i.source == bolt) {
                    0
                } else {
                    t
                };
                act(&mut g, Action::Target(Target::Player(t)));
            }
            Pending::FreeCast(_) => {
                act(&mut g, Action::PassPriority);
            }
            Pending::Priority(_) if !g.items.is_empty() || !g.triggered.is_empty() => {
                act(&mut g, Action::PassPriority);
            }
            Pending::Decide(_) => {
                let a = first(&g);
                act(&mut g, a);
            }
            _ => break,
        }
    }
    assert_eq!(asked, 2, "each copy chose its target");
    let l = life(&g);
    assert_eq!(l[1], 37, "the spell");
    assert_eq!(l[0], 34, "two copies, new targets");
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}
