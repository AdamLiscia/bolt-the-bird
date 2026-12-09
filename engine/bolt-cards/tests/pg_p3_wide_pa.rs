//! Part 3, Mac lane PA: the wide sweep of unsupported CMD-pool cards (items 17-33). Engine pieces in
//! game/lp_pa.rs. Cards whose text mentions opponents or players are also tested at 4 seats.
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
            for _ in 0..5 {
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
#[test]
fn every_wide_sweep_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_WIDE_PA_SCRIPTED {
        supported(name);
    }
}

fn token_defs() -> bolt_cards::scripts::Tokens {
    bolt_cards::scripts::Tokens::starting_at(set("CMD").unwrap().card_count())
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps all but `n` of `p`'s untapped lands.
fn leave_untapped(g: &mut Game, p: usize, n: usize) {
    let lands: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect();
    for &x in lands.iter().skip(n) {
        g.objects[x.0 as usize].tapped = true;
    }
}

#[test]
fn loreseekers_stone_costs_one_more_per_card_in_hand() {
    let mut g = game2();
    let stone = put(&mut g, 0, "Loreseeker's Stone");
    g.players[0].hand.clear();
    for _ in 0..2 {
        hand(&mut g, 0, "Plains");
    }
    leave_untapped(&mut g, 0, 4);
    assert!(
        !g.legal_actions().contains(&Action::Activate(stone, 0)),
        "{{3}} plus 2 is 5"
    );
    let mut g = game2();
    let stone = put(&mut g, 0, "Loreseeker's Stone");
    g.players[0].hand.clear();
    for _ in 0..2 {
        hand(&mut g, 0, "Plains");
    }
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Activate(stone, 0));
    assert_eq!(before - untapped_lands(&g, 0), 5);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), 5);
}

#[test]
fn gollum_tempts_when_it_leaves_and_returns_from_the_graveyard_for_a_sacrifice() {
    let mut g = game2();
    let gollum = put(&mut g, 0, "Gollum, Patient Plotter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.move_card(gollum, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!(g.ring_bearer(0).is_some(), "the Ring tempted you");
    assert_eq!(g.obj(gollum).zone, Zone::Graveyard);
    let l = g.legal_actions();
    let back = l
        .iter()
        .copied()
        .find(|a| matches!(a, Action::ActivateWith(x, _, v) if *x == gollum && *v == bears))
        .unwrap_or_else(|| panic!("{l:?}"));
    act(&mut g, back);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(gollum).zone, Zone::Hand);
}

#[test]
fn tithe_taker_taxes_opponents_on_your_turn_and_leaves_a_spirit() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        let taker = put(&mut g, 0, "Tithe Taker");
        let opp = n - 1;
        // Your own spells: no tax.
        let ring = hand(&mut g, 0, "Sol Ring");
        let before = untapped_lands(&g, 0);
        act(&mut g, Action::Cast(ring));
        settle(&mut g);
        assert_eq!(before - untapped_lands(&g, 0), 1);
        // An opponent's instant on your turn: {R} plus {1}.
        let bolt = hand(&mut g, opp, "Lightning Bolt");
        advance(&mut g, |g| {
            g.pending == Pending::Priority(opp) && g.items.is_empty()
        });
        let before = untapped_lands(&g, opp);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(taker)));
        assert_eq!(before - untapped_lands(&g, opp), 2);
        settle(&mut g);
        assert_eq!(g.obj(taker).zone, Zone::Graveyard);
        let spirits: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).name == "Spirit")
            .collect();
        assert_eq!(spirits.len(), 1);
        assert_eq!(g.obj(spirits[0]).def, t.spirit_wb);
    }
    // On the opponent's own turn: no tax.
    let mut g = game2();
    put(&mut g, 1, "Tithe Taker");
    let ring = hand(&mut g, 0, "Sol Ring");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!(before - untapped_lands(&g, 0), 1);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// From player 0's first main phase: declares `attacks` and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 || !g.multi_combat {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn ba_sing_se_earthbends_a_land_that_returns_tapped_when_it_dies_or_is_exiled() {
    for exile in [false, true] {
        let mut g = game2();
        let ba = put(&mut g, 0, "Ba Sing Se");
        let forest = put(&mut g, 0, "Forest");
        let theirs = put(&mut g, 1, "Forest");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Activate(ba, 0)));
        act(&mut g, Action::Activate(ba, 0));
        let targets: Vec<Action> = g.legal_actions();
        assert!(targets.contains(&Action::Target(Target::Object(forest))));
        assert!(
            !targets.contains(&Action::Target(Target::Object(theirs))),
            "a land you control"
        );
        act(&mut g, Action::Target(Target::Object(forest)));
        settle(&mut g);
        assert!(g.types_of(forest).creature && g.types_of(forest).land);
        assert_eq!((g.power(forest), g.toughness(forest)), (2, 2));
        assert!(g.keywords(forest).has(Keywords::HASTE));
        if exile {
            g.move_card(forest, Zone::Exile);
        } else {
            g.objects[forest.0 as usize].counters = -2; // dies to state-based actions
        }
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(g.obj(forest).zone, Zone::Battlefield, "exile {exile}");
        assert!(g.obj(forest).tapped);
        assert!(!g.types_of(forest).creature, "a new object: just a land");
        assert!(g.lppa.earthbent.is_empty());
    }
}

#[test]
fn ba_sing_se_enters_tapped_without_a_basic_land() {
    let mut g = game2();
    let basics: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in basics {
        g.move_card(x, Zone::Graveyard);
    }
    let ba = hand(&mut g, 0, "Ba Sing Se");
    act(&mut g, Action::PlayLand(ba));
    settle(&mut g);
    assert!(g.obj(ba).tapped);
    let mut g = game2();
    let ba = hand(&mut g, 0, "Ba Sing Se");
    act(&mut g, Action::PlayLand(ba));
    settle(&mut g);
    assert!(!g.obj(ba).tapped);
}

#[test]
fn melira_stops_persist_counters_poison_and_opposing_infect() {
    for n in [2, 4] {
        // Persist with Melira: Glen Elendra Archmage returns without a -1/-1 counter.
        let mut g = game_n(n);
        put(&mut g, 0, "Melira, Sylvok Outcast");
        let finks = put(&mut g, 0, "Glen Elendra Archmage");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(finks)));
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(finks).zone, Zone::Battlefield);
        assert_eq!(g.obj(finks).counters, 0);
        // An opponent's infect creature deals ordinary damage to Melira's controller and loses
        // infect; your own toxic isn't affected, but Melira's controller gets no poison.
        let mut g = multi(n);
        let q = n - 1;
        put(&mut g, q, "Melira, Sylvok Outcast");
        let agent = put(&mut g, 0, "Blighted Agent");
        let rat = put(&mut g, 0, "Annex Sentry");
        let life_before = g.players[q].life;
        attack(&mut g, &[(agent, q), (rat, q)]);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[q].poison, 0);
        assert_eq!(
            g.players[q].life,
            life_before - 1 - 1,
            "the Agent's damage is life loss now"
        );
    }
}

// ---- Batch B ----

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn gift_of_immortality_returns_the_creature_then_itself_attached_at_the_end_step() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let gift = put(&mut g, 0, "Gift of Immortality");
    let zcc = g.obj(bears).zcc;
    g.objects[gift.0 as usize].attached_to = Some((bears, zcc));
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    advance(&mut g, |g| {
        g.pending == Pending::Priority(1) && g.items.is_empty()
    });
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "returned");
    assert_eq!(g.obj(gift).zone, Zone::Graveyard, "not yet");
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.obj(gift).zone, Zone::Battlefield);
    assert_eq!(g.obj(gift).attached_to, Some((bears, g.obj(bears).zcc)));
}

#[test]
fn unfinished_business_returns_a_creature_with_its_aura_and_equipment() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let rancor = graveyard(&mut g, 0, "Rancor");
    let greaves = graveyard(&mut g, 0, "Lightning Greaves");
    let theirs = graveyard(&mut g, 1, "Swiftfoot Boots");
    let c = hand(&mut g, 0, "Unfinished Business");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bears)));
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Target(Target::Object(rancor)))
            && l.contains(&Action::Target(Target::Object(greaves)))
    );
    assert!(!l.contains(&Action::Target(Target::Object(theirs))));
    act(&mut g, Action::Target(Target::Object(rancor)));
    act(&mut g, Action::Target(Target::Object(greaves)));
    settle(&mut g);
    let host = Some((bears, g.obj(bears).zcc));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(rancor).attached_to, host);
    assert_eq!(g.obj(greaves).attached_to, host);
    assert_eq!(g.power(bears), 4, "Rancor's +2/+0");
    assert!(g.keywords(bears).has(Keywords::HASTE) && g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn beseech_the_mirror_casts_free_only_when_bargained() {
    for bargain in [true, false] {
        let mut g = game2();
        let stone = put(&mut g, 0, "Mind Stone");
        let lotus = top(&mut g, 0, "Gilded Lotus"); // 5: never free
        let ring = top(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Beseech the Mirror");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(c)) && l.contains(&Action::CastWith(c, stone)));
        act(
            &mut g,
            if bargain {
                Action::CastWith(c, stone)
            } else {
                Action::Cast(c)
            },
        );
        assert_eq!(
            g.obj(stone).zone,
            if bargain {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            }
        );
        advance(&mut g, |g| matches!(g.decision, Some(Decision::Search { .. })));
        assert!(picks(&g).contains(&lotus));
        act(&mut g, Action::Pick(ring));
        advance(&mut g, |g| {
            !matches!(g.pending, Pending::Priority(_)) || g.items.is_empty()
        });
        if bargain {
            assert_eq!(g.pending, Pending::FreeCast(0));
            act(&mut g, Action::Cast(ring));
            settle(&mut g);
            assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        } else {
            assert_eq!(g.obj(ring).zone, Zone::Hand);
        }
    }
}

#[test]
fn tevesh_szat_sacrifices_for_cards_and_steals_every_commander() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let tevesh = put(&mut g, 0, "Tevesh Szat, Doom of Fools");
        g.objects[tevesh.0 as usize].loyalty = 10;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let hand0 = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(tevesh, 1));
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::MaySacrificeArtifactOrCreature { .. }))
        });
        let o = picks(&g);
        assert!(o.contains(&bears) && !o.contains(&tevesh));
        act(&mut g, Action::Pick(bears));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), hand0 + 2);
        // -10 next turn: every commander, on the battlefield or in the command zone.
        let mut g = game_n(n);
        let tevesh = put(&mut g, 0, "Tevesh Szat, Doom of Fools");
        g.objects[tevesh.0 as usize].loyalty = 10;
        let theirs = g.commanders[1].expect("a commander");
        g.move_card(theirs, Zone::Battlefield);
        assert!(
            g.legal_actions().contains(&Action::Loyalty(tevesh, 2)),
            "{:?}",
            g.legal_actions()
        );
        act(&mut g, Action::Loyalty(tevesh, 2));
        settle(&mut g);
        // At 4 seats two of them share a name: the legend rule keeps one of each.
        let on: Vec<ObjId> = (0..n)
            .filter_map(|q| g.commanders[q])
            .filter(|&c| g.obj(c).zone == Zone::Battlefield)
            .collect();
        assert_eq!(on.len(), 2, "{n} seats");
        assert!(on.iter().all(|&c| g.obj(c).controller == 0));
    }
}

#[test]
fn tevesh_szat_draws_three_for_a_commander_and_none_if_declined() {
    let mut g = game2();
    let tevesh = put(&mut g, 0, "Tevesh Szat, Doom of Fools");
    let mine = g.commanders[0].expect("a commander");
    g.move_card(mine, Zone::Battlefield);
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(tevesh, 1));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::MaySacrificeArtifactOrCreature { .. }))
    });
    act(&mut g, Action::Pick(mine));
    run(&mut g, no_or_first);
    assert_eq!(g.players[0].hand.len(), hand0 + 3);
    let mut g = game2();
    let tevesh = put(&mut g, 0, "Tevesh Szat, Doom of Fools");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(tevesh, 1));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::MaySacrificeArtifactOrCreature { .. }))
    });
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand0);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn gathering_stone_discounts_and_digs_for_the_chosen_type() {
    let mut g = game2();
    let elf = top(&mut g, 0, "Llanowar Elves");
    let stone = hand(&mut g, 0, "Gathering Stone");
    act(&mut g, Action::Cast(stone));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::ChooseCreatureType { .. }))
    });
    let Some(Decision::ChooseCreatureType { options, .. }) = g.decision.clone() else {
        unreachable!()
    };
    let k = options.iter().position(|t| t == "Elf").expect("Elf offered");
    act(&mut g, Action::Mode(k as u8));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
    act(&mut g, Action::Yes);
    assert_eq!(g.obj(elf).zone, Zone::Hand);
    settle(&mut g);
    // A Wood Elves costs {1}{G}.
    let wood = hand(&mut g, 0, "Wood Elves");
    let before = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    act(&mut g, Action::Cast(wood));
    let after = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    assert_eq!(before - after, 2);
    settle(&mut g);
    // Not the chosen type: the graveyard question only.
    let plains = top(&mut g, 0, "Mind Stone");
    advance(&mut g, |g| {
        g.turn == 5 && matches!(g.decision, Some(Decision::May))
    });
    act(&mut g, Action::Yes);
    assert_eq!(g.obj(plains).zone, Zone::Graveyard);
}

// ---- Batch C ----

#[test]
fn thrumming_stone_ripples_into_free_copies_of_the_same_name() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Thrumming Stone");
        let islands = [top(&mut g, 0, "Island"), top(&mut g, 0, "Island")];
        let bolts = [top(&mut g, 0, "Lightning Bolt"), top(&mut g, 0, "Lightning Bolt")];
        let c = hand(&mut g, 0, "Lightning Bolt");
        let q = n - 1;
        let life0 = g.players[q].life;
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(q)));
        advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
        act(&mut g, Action::Yes);
        advance(&mut g, |g| g.pending == Pending::FreeCast(0));
        for b in bolts {
            assert!(g.legal_actions().contains(&Action::Cast(b)));
        }
        act(&mut g, Action::Cast(bolts[0]));
        act(&mut g, Action::Target(Target::Player(q)));
        assert_eq!(g.pending, Pending::FreeCast(0), "the other Bolt is still offered");
        act(&mut g, Action::Cast(bolts[1]));
        act(&mut g, Action::Target(Target::Player(q)));
        // Each free Bolt ripples too: decline those.
        run(&mut g, no_or_first);
        settle(&mut g);
        assert_eq!(g.players[q].life, life0 - 9);
        let lib = &g.players[0].library;
        for i in islands {
            assert!(lib[..2].contains(&i), "the rest go to the bottom");
        }
    }
}

#[test]
fn thrumming_stone_reveal_is_optional() {
    let mut g = game2();
    put(&mut g, 0, "Thrumming Stone");
    let b = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].library.last(), Some(&b));
}

#[test]
fn mycosynth_lattice_makes_everything_colorless_artifacts_and_mana_any_color() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let lattice = put(&mut g, 0, "Mycosynth Lattice");
        let q = n - 1;
        let bears = put(&mut g, q, "Grizzly Bears");
        let land = g.permanents(q).find(|&x| g.types_of(x).land).expect("a land");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        assert!(g.types_of(bears).artifact && g.types_of(bears).creature);
        assert!(g.types_of(land).artifact && g.types_of(land).land);
        assert!(!g.types_of(elves).artifact, "only permanents");
        assert_eq!(g.colors_of(bears), [false; 5]);
        assert_eq!(g.colors_of(elves), [false; 5]);
        // Every Forest tapped: Plains pay for {G}.
        for x in g.permanents(0).collect::<Vec<_>>() {
            if g.def_of(x).name == "Forest" {
                g.objects[x.0 as usize].tapped = true;
            }
        }
        assert!(g.legal_actions().contains(&Action::Cast(elves)));
        g.move_card(lattice, Zone::Graveyard);
        assert!(!g.types_of(bears).artifact);
        assert_eq!(g.colors_of(bears), [false, false, false, false, true]);
        assert!(!g.legal_actions().contains(&Action::Cast(elves)));
    }
}

#[test]
fn tamiyo_draws_on_combat_damage_freezes_and_frees_your_hand() {
    for n in [2, 4] {
        let q = n - 1;
        // +1: the chosen creature's combat damage draws a card.
        let mut g = multi(n);
        let tamiyo = put(&mut g, 0, "Tamiyo, Field Researcher");
        g.objects[tamiyo.0 as usize].loyalty = 4;
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(tamiyo, 0));
        act(&mut g, Action::Target(Target::Object(bears)));
        act(&mut g, Action::No);
        settle(&mut g);
        let hand0 = g.players[0].hand.len();
        attack(&mut g, &[(bears, q)]);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[0].hand.len(), hand0 + 1);
        assert_eq!(g.lppa.combat_damage_draws.len(), 1, "until your next turn");
        advance(&mut g, |g| g.active == 0 && g.step == Step::Upkeep);
        assert!(g.lppa.combat_damage_draws.is_empty());
        // -2: two of their permanents stay tapped.
        let mut g = game_n(n);
        let tamiyo = put(&mut g, 0, "Tamiyo, Field Researcher");
        g.objects[tamiyo.0 as usize].loyalty = 4;
        let a = put(&mut g, q, "Grizzly Bears");
        let b = put(&mut g, q, "Sol Ring");
        let land = g.permanents(q).find(|&x| g.types_of(x).land).expect("a land");
        act(&mut g, Action::Loyalty(tamiyo, 1));
        assert!(!g.legal_actions().contains(&Action::Target(Target::Object(land))));
        act(&mut g, Action::Target(Target::Object(a)));
        act(&mut g, Action::Target(Target::Object(b)));
        settle(&mut g);
        assert!(g.obj(a).tapped && g.obj(b).tapped && g.obj(a).skip_untap && g.obj(b).skip_untap);
        // -7: three cards and free spells from hand.
        let mut g = game_n(n);
        let tamiyo = put(&mut g, 0, "Tamiyo, Field Researcher");
        g.objects[tamiyo.0 as usize].loyalty = 7;
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        let hand0 = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(tamiyo, 2));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), hand0 + 3);
        assert!(g.legal_actions().contains(&Action::Cast(dragon)));
    }
}

// ---- Melira at every -1/-1 site ----

#[test]
fn melira_stops_enters_with_minus_counters() {
    for (n, melira) in [(2, true), (4, true), (2, false)] {
        let mut g = game_n(n);
        if melira {
            put(&mut g, 0, "Melira, Sylvok Outcast");
        }
        let c = hand(&mut g, 0, "Glen Elendra Guardian");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        assert_eq!(
            g.obj(c).counters,
            if melira { 0 } else { -1 },
            "{n} seats, Melira {melira}"
        );
    }
}

#[test]
fn melira_stops_blight_costs() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Melira, Sylvok Outcast");
        let d = put(&mut g, 0, "Dawnhand Dissident");
        put(&mut g, 0, "Grizzly Bears");
        // Melira's ruling: a blight cost on a creature that can't have -1/-1 counters can't be
        // paid, so no creature of yours can be blighted (round 5: was "paid with none").
        let blight = g
            .legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if x == d));
        assert!(!blight, "{n} seats");
    }
}

#[test]
fn melira_stops_doubling_and_proliferating_minus_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Melira, Sylvok Outcast");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].counters = -1; // from before Melira
        let vorel = put(&mut g, 0, "Vorel of the Hull Clade");
        act(&mut g, Action::Activate(vorel, 0));
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g);
        assert_eq!(g.obj(bears).counters, -1, "doubling: {n} seats");
        let gambit = hand(&mut g, 0, "Tezzeret's Gambit");
        act(&mut g, Action::Cast(gambit));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(bears)) {
                Action::Pick(bears)
            } else {
                l[0]
            }
        });
        settle(&mut g);
        assert_eq!(g.obj(bears).counters, -1, "proliferate: {n} seats");
        // An opponent's creature still gets one (and dies as a 0/0).
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        g.objects[theirs.0 as usize].counters = -1;
        let gambit = hand(&mut g, 0, "Tezzeret's Gambit");
        act(&mut g, Action::Cast(gambit));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(theirs)) {
                Action::Pick(theirs)
            } else {
                l[0]
            }
        });
        settle(&mut g);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "theirs: {n} seats");
    }
}

// ---- Round 5 (lane pc): approximation cleanups ----

/// Taps every land of `p`'s but one untapped `keep`.
fn only_untapped(g: &mut Game, p: usize, keep: &str) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = false;
    for x in lands {
        let mine = !kept && g.def_of(x).name == keep;
        kept |= mine;
        g.objects[x.0 as usize].tapped = !mine;
    }
}

#[test]
fn gathering_stone_discounts_a_kindred_noncreature_spell_of_the_type() {
    // "Spells you cast of the chosen type": Bitterblossom (Kindred Enchantment — Faerie, {1}{B})
    // costs {B}; Herald's Horn says "creature spells", so it doesn't.
    for n in [2, 4] {
        for (artifact, cheaper) in [("Gathering Stone", true), ("Herald's Horn", false)] {
            let mut g = game_n(n);
            let stone = put(&mut g, 0, artifact);
            g.objects[stone.0 as usize].chosen_type = Some("Faerie".into());
            let bb = hand(&mut g, 0, "Bitterblossom");
            only_untapped(&mut g, 0, "Swamp");
            assert_eq!(
                g.legal_actions().contains(&Action::Cast(bb)),
                cheaper,
                "{artifact}, {n} seats"
            );
        }
    }
}

#[test]
fn thrumming_stone_ripple_puts_the_rest_on_the_bottom_in_the_order_you_choose() {
    // CR 702.60a: "put all revealed cards not cast this way on the bottom of your library in any
    // order".
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Thrumming Stone");
        let rest = [
            top(&mut g, 0, "Island"),
            top(&mut g, 0, "Forest"),
            top(&mut g, 0, "Mountain"),
            top(&mut g, 0, "Plains"),
        ];
        let c = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(n - 1)));
        advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
        act(&mut g, Action::Yes);
        let Some(Decision::BottomOrder { cards }) = g.decision.clone() else {
            panic!("asked for the order: {:?}", g.decision);
        };
        assert_eq!(cards.len(), 4);
        // Each pick goes under the ones before it: Forest, Plains, Island, then the Mountain.
        for i in [1, 3, 0] {
            act(&mut g, Action::Pick(rest[i]));
        }
        settle(&mut g);
        let lib = &g.players[0].library;
        assert_eq!(lib[..4], [rest[2], rest[0], rest[3], rest[1]], "{n} seats");
    }
}

#[test]
fn mycosynth_lattice_without_its_abilities_does_nothing() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let lattice = put(&mut g, 0, "Mycosynth Lattice");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        assert!(g.types_of(bears).artifact);
        let zcc = g.obj(lattice).zcc;
        g.objects[lattice.0 as usize]
            .type_changes
            .push(bolt_core::game::TypeChange {
                zcc,
                turn: u32::MAX,
                lose_abilities: true,
                ..Default::default()
            });
        assert!(!g.types_of(bears).artifact, "{n} seats");
        assert_eq!(g.colors_of(bears), [false, false, false, false, true]);
        assert!(g.types_of(lattice).artifact, "its own printed type");
        // Mana is no longer spent as any color: no Forest, no Elves.
        let elves = hand(&mut g, 0, "Llanowar Elves");
        only_untapped(&mut g, 0, "Plains");
        assert!(!g.legal_actions().contains(&Action::Cast(elves)));
    }
}

#[test]
fn tamiyos_emblem_is_recorded_for_the_view() {
    let mut g = game2();
    let tamiyo = put(&mut g, 0, "Tamiyo, Field Researcher");
    g.objects[tamiyo.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(tamiyo, 2));
    settle(&mut g);
    assert!(g.lppa.cast_from_hand_free[0]);
    assert_eq!(g.lppa.cast_from_hand_free_emblems, vec![(0, tamiyo)]);
}

#[test]
fn melira_stops_devoted_druids_untap_but_vizier_doesnt() {
    // Melira's ruling: "If a creature can't have -1/-1 counters put on it, you can't pay a cost
    // that includes putting -1/-1 counters on that creature." Vizier of Remedies only makes it one
    // fewer, so the cost is still paid (and repeatable).
    for n in [2, 4] {
        for (melira, vizier, offered) in [
            (true, false, false),
            (false, true, true),
            (true, true, false),
            (false, false, true),
        ] {
            let mut g = game_n(n);
            if melira {
                put(&mut g, 0, "Melira, Sylvok Outcast");
            }
            if vizier {
                put(&mut g, 0, "Vizier of Remedies");
            }
            let druid = put(&mut g, 0, "Devoted Druid");
            g.objects[druid.0 as usize].tapped = true;
            let untap = |g: &Game| {
                g.legal_actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate(c, _) if *c == druid))
            };
            assert_eq!(
                untap(&g).is_some(),
                offered,
                "Melira {melira}, Vizier {vizier}, {n} seats"
            );
            if vizier && !melira {
                for _ in 0..3 {
                    let a = untap(&g).expect("offered again");
                    act(&mut g, a);
                    settle(&mut g);
                    assert!(!g.obj(druid).tapped);
                    g.objects[druid.0 as usize].tapped = true;
                }
                assert_eq!(g.obj(druid).counters, 0);
                assert_eq!(g.obj(druid).zone, Zone::Battlefield);
            }
        }
    }
}
