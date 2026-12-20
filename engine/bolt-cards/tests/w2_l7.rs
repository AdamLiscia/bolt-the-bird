//! Cards push 2, lane L7. Scripts in src/scripts/w2_l7.rs. Helpers copied from
//! tests/nl_na.rs.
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
fn every_lane_w2_l7_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): Goblin King (no mountainwalk
    // keyword), Myr Sire (token "1/1 colorless Phyrexian Myr artifact creature"; the Myr token is
    // subtype Myr only, the Phyrexian Myr token is a 2/1 blue), Rise from the Grave (no reanimate
    // as a black Zombie in addition), Demanding Dragon (no "damage unless that player sacrifices a
    // creature"), Price of Fame (no "costs {2} less if it targets a legendary creature"),
    // Chemister's Insight (no jump-start), Mardu Ascendancy (no "a nontoken creature you control
    // attacks" trigger), Collective Effort (no escalate cost of tapping a creature), Goblin
    // Piledriver (no +2/+0 per other attacking Goblin), Terra Ravager (no +X/+0 for the defending
    // player's lands), Titan Hunter (no "if no creatures died this turn" end-step damage),
    // Weathered Sentinels (no "can attack players who attacked you"), Lightkeeper of Emeria (no
    // life per kick), Drover Grizzly (no "attacks while saddled" trigger), Owlbear Cub (no "attacks
    // a player with eight or more lands" dig), Life Insurance (the extort helper gains a flat 1,
    // not the life lost), Ominous Cemetery (no "owner shuffles it into their library"), Thrumming
    // Hivepool (token "1/1 colorless Sliver creature"), Pentavus (token "1/1 colorless Pentavite
    // artifact creature with flying"), Regal Caracal (token "1/1 white Cat creature with
    // lifelink"), Kemba, Kha Regent (no token per Equipment attached), Leonardo, Cutting Edge (no
    // sneak), Clockwork Servant (no "three mana of the same color spent" condition), Circle of
    // Confinement (no "opponent casts a spell named like the exiled card" trigger), Keeper of
    // Fables (no "one or more non-Human creatures deal combat damage" trigger).
    for name in bolt_cards::scripts::W2_L7_SCRIPTED {
        supported(name);
    }
}

#[test]
fn goblin_instigator_makes_a_goblin() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Goblin Instigator");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
}

#[test]
fn mogg_fanatic_sacrifices_to_ping() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mogg Fanatic");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 39]);
}

#[test]
fn grasslands_fetches_a_plains_untapped() {
    let mut g = game2();
    let l = put(&mut g, 0, "Grasslands");
    let before = named(&g, 0, "Plains").len();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let plains = named(&g, 0, "Plains");
    assert_eq!(plains.len(), before + 1);
    assert!(plains.iter().all(|&p| !g.obj(p).tapped));
}

#[test]
fn krosan_tusker_cycles_for_a_card_and_a_basic() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Krosan Tusker");
    let cards = hand_len(&g, 0);
    let cycle = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(id, _) if *id == k))
        .expect("cycling from hand");
    act(&mut g, cycle);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), cards - 1 + 2, "a basic and a draw");
}

#[test]
fn diregraf_captain_pumps_zombies_and_drains_when_one_dies() {
    let mut g = game2();
    put(&mut g, 0, "Diregraf Captain");
    let z = put(&mut g, 0, "Diregraf Ghoul");
    assert_eq!(g.power(z), 3);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(z), Target::Player(1)]));
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 39]);
}

#[test]
fn prismatic_lens_filters_one_into_any_color() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Prismatic Lens");
    put(&mut g, 0, "Plains");
    let m = hand(&mut g, 0, "Mogg Fanatic");
    assert!(
        g.legal_actions().contains(&Action::Cast(m)),
        "{{1}} from the Plains, {{R}} from the Lens"
    );
}

#[test]
fn magma_giant_burns_everything_for_two() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Magma Giant");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(g.obj(m).damage, 2);
}

#[test]
fn hammerfist_giant_quakes_for_four() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let h = put(&mut g, 0, "Hammerfist Giant");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![36, 36]);
    assert_eq!(g.obj(h).zone, Zone::Graveyard, "a 5/4: it hits itself too");
}

#[test]
fn annihilate_kills_a_nonblack_creature_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let z = put(&mut g, 1, "Diregraf Ghoul");
    let a = hand(&mut g, 0, "Annihilate");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(a));
    assert!(!object_targets(&g).contains(&z), "nonblack");
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), cards);
}

#[test]
fn goblin_war_drums_gives_menace() {
    let mut g = game2();
    put(&mut g, 0, "Goblin War Drums");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(b).has(Keywords::MENACE));
    assert!(!g.keywords(o).has(Keywords::MENACE));
}

#[test]
fn changeling_outcast_cant_block_or_be_blocked() {
    let mut g = game2();
    let c = put(&mut g, 0, "Changeling Outcast");
    let k = g.keywords(c);
    assert!(k.has(Keywords::CANT_BLOCK) && k.has(Keywords::UNBLOCKABLE));
}

#[test]
fn torch_courier_gives_another_creature_haste() {
    let mut g = game2();
    let t = put(&mut g, 0, "Torch Courier");
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    act(&mut g, Action::Activate(t, 0));
    assert!(!object_targets(&g).contains(&t), "another");
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn spire_golem_costs_one_less_per_island() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    let s = hand(&mut g, 0, "Spire Golem");
    assert!(
        g.legal_actions().contains(&Action::Cast(s)),
        "{{3}} with three Islands"
    );
}

#[test]
fn baloth_woodcrasher_grows_on_landfall() {
    let mut g = game2();
    let b = put(&mut g, 0, "Baloth Woodcrasher");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    settle(&mut g);
    assert_eq!(g.power(b), 8);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn haze_of_rage_pumps_the_team_and_returns_with_buyback() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Haze of Rage");
    act(&mut g, Action::CastKicked(h));
    run(&mut g, first);
    assert_eq!(g.power(b), 3);
    assert_eq!(g.obj(h).zone, Zone::Hand, "bought back");
}

#[test]
fn distortion_strike_pumps_unblockable_and_rebounds() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Distortion Strike");
    cast_with(&mut g, d, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.obj(d).zone, Zone::Exile, "rebound");
}

#[test]
fn mirkwood_pathmaker_counts_your_lands() {
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Mirkwood Pathmaker");
    assert_eq!((g.power(m), g.toughness(m)), (5, 5));
}

#[test]
fn guardian_of_the_halls_grows_three() {
    let mut g = game2();
    let c = put(&mut g, 0, "Guardian of the Halls");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.power(c), 5);
}

#[test]
fn shambling_ghast_dies_into_a_treasure_or_a_shrink() {
    let mut g = game2();
    let gh = put(&mut g, 0, "Shambling Ghast");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Target(Target::Object(gh)), Action::Mode(1)] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(gh).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn vessel_of_volatility_sacrifices_for_four_red() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vessel of Volatility");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    assert_eq!(g.players[0].pool.len(), 4);
}

#[test]
fn dawnglare_invoker_taps_a_players_creatures() {
    let mut g = game2();
    let i = put(&mut g, 0, "Dawnglare Invoker");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(g.obj(b).tapped);
}

#[test]
fn daring_saboteur_becomes_unblockable() {
    let mut g = game2();
    let s = put(&mut g, 0, "Daring Saboteur");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(g.keywords(s).has(Keywords::UNBLOCKABLE));
}

#[test]
fn jareth_grows_when_it_blocks() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let j = put(&mut g, 0, "Jareth, Leonine Titan");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: j,
            attacker: a,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.power(j) == 11 || g.step == Step::End);
    assert_eq!(g.power(j), 11);
}

#[test]
fn thassa_isnt_a_creature_without_devotion_and_makes_creatures_unblockable() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thassa, God of the Sea");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.creatures(0).any(|c| c == t), "devotion 1");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
}

#[test]
fn broodstar_counts_artifacts_and_has_affinity() {
    let mut g = game_with(2, 0);
    for _ in 0..6 {
        put(&mut g, 0, "Ornithopter");
    }
    for _ in 0..4 {
        put(&mut g, 0, "Island");
    }
    let h = hand(&mut g, 0, "Broodstar");
    assert!(
        g.legal_actions().contains(&Action::Cast(h)),
        "{{8}}{{U}}{{U}} less six, from four Islands"
    );
    let b = put(&mut g, 0, "Broodstar");
    assert_eq!((g.power(b), g.toughness(b)), (6, 6));
}

#[test]
fn sun_spider_flies_on_your_turn_only() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sun-Spider, Nimble Webber");
    assert!(g.keywords(s).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(s).has(Keywords::FLYING));
}
