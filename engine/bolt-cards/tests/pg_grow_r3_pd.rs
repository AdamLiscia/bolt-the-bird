//! Pool-grow round 3 (lane PD): the 51 cards of grow_rounds.json[2]. Engine pieces in game/gr_pd.rs.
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

fn tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// What casting `card` taps (its mana cost after reductions and taxes), resolved with `first`.
fn cost_paid(g: &mut Game, card: ObjId) -> usize {
    let before = tapped(g, card_owner(g, card));
    let p = card_owner(g, card);
    cast_with(g, card, first);
    tapped(g, p) - before
}

fn card_owner(g: &Game, c: ObjId) -> usize {
    g.obj(c).owner
}

fn ask_why(g: &Game) -> Option<String> {
    match g.decision.clone() {
        Some(Decision::LpPbAsk { why, .. }) => Some(format!("{why:?}")),
        _ => None,
    }
}

#[test]
fn every_round_three_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R3_PD_SCRIPTED {
        supported(name);
    }
}

#[test]
fn absolute_virtue_protects_its_controller_from_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Absolute Virtue");
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        let bolt = hand(&mut g, opp, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let targets = player_targets(&g);
        assert!(!targets.contains(&0), "an opponent can't target player 0");
        assert!(targets.contains(&opp), "its caster still can");
    }
    // Combat damage from an opponent's creature is prevented.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Absolute Virtue");
        let opp = n - 1;
        let bears = put(&mut g, opp, "Grizzly Bears");
        g.start_turn(5, opp);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(
            &mut g,
            if n == 2 {
                Action::Attack(bears)
            } else {
                Action::AttackPlayer(bears, 0)
            },
        );
        act(&mut g, Action::FinishAttacks);
        let before = life(&g);
        advance(&mut g, |g| g.step == Step::EndCombat || g.step == Step::Main2);
        assert_eq!(life(&g)[0], before[0]);
    }
}

#[test]
fn vivid_lands_spend_a_counter_only_for_another_color() {
    let mut g = game2();
    let creek = hand(&mut g, 0, "Vivid Creek");
    act(&mut g, Action::PlayLand(creek));
    settle(&mut g);
    assert!(g.obj(creek).tapped, "enters tapped");
    assert_eq!(g.obj(creek).kind_counters, 2);
    let src = |g: &Game| {
        g.mana_sources(0)
            .into_iter()
            .find(|(x, _)| *x == creek)
            .map(|s| s.1)
    };
    g.objects[creek.0 as usize].tapped = false;
    let m = src(&g).expect("a source");
    assert_eq!(m.colors, [true; 5]);
    g.objects[creek.0 as usize].kind_counters = 0;
    let m = src(&g).expect("a source");
    assert_eq!(
        m.colors,
        [false, true, false, false, false],
        "only {{U}} without counters"
    );
}

#[test]
fn vivid_creek_pays_its_own_blue_without_a_counter() {
    let mut g = game2();
    // Only the Creek: tap everything else.
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    let creek = put(&mut g, 0, "Vivid Creek");
    g.objects[creek.0 as usize].kind_counters = 2;
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(g.obj(creek).kind_counters, 2, "{{U}} costs no counter");
    g.objects[creek.0 as usize].tapped = false;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, first);
    assert_eq!(g.obj(creek).kind_counters, 1, "{{R}} costs one");
}

#[test]
fn grand_arbiter_discounts_white_and_blue_and_taxes_opponents() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Grand Arbiter Augustin IV");
        for land in ["Plains", "Plains", "Island", "Island"] {
            put(&mut g, 0, land);
        }
        let wu = hand(&mut g, 0, "Absolute Virtue"); // {6}{W}{U}: white and blue, {2} less
        assert_eq!(cost_paid(&mut g, wu), 6);
        let serra = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
        assert_eq!(cost_paid(&mut g, serra), 4);
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        let bears = hand(&mut g, opp, "Grizzly Bears");
        assert_eq!(
            cost_paid(&mut g, bears),
            3,
            "an opponent's spell costs {{1}} more"
        );
    }
}

#[test]
fn herald_of_war_discounts_angels_and_humans_per_counter() {
    let mut g = game2();
    let herald = put(&mut g, 0, "Herald of War");
    g.objects[herald.0 as usize].counters = 2;
    let serra = hand(&mut g, 0, "Serra Angel");
    assert_eq!(cost_paid(&mut g, serra), 3);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert_eq!(cost_paid(&mut g, bears), 2, "a Bear isn't an Angel or a Human");
}

#[test]
fn the_tarrasque_has_haste_and_ward_only_if_cast() {
    let mut g = game2();
    let put_one = put(&mut g, 0, "The Tarrasque");
    assert!(!g.keywords(put_one).has(Keywords::HASTE));
    let t = hand(&mut g, 0, "The Tarrasque");
    for _ in 0..5 {
        put(&mut g, 0, "Forest");
    }
    cast_with(&mut g, t, first);
    assert_eq!(g.obj(t).zone, Zone::Battlefield);
    assert!(g.keywords(t).has(Keywords::HASTE));
}

#[test]
fn grafted_exoskeleton_sacrifices_what_it_leaves() {
    let mut g = game2();
    let exo = put(&mut g, 0, "Grafted Exoskeleton");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Runeclaw Bear");
    let equip = |g: &mut Game, target: ObjId| {
        act(g, Action::Activate(exo, 0));
        run(g, pick(vec![Target::Object(target)]));
    };
    equip(&mut g, a);
    assert_eq!((g.power(a), g.toughness(a)), (4, 4));
    equip(&mut g, b);
    assert_eq!(
        g.obj(a).zone,
        Zone::Graveyard,
        "unattached from the first Bear: sacrificed"
    );
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    // Destroying the Equipment unattaches it too.
    let claim = hand(&mut g, 1, "Naturalize");
    g.pending = Pending::Priority(1);
    act(&mut g, Action::Cast(claim));
    run(&mut g, pick(vec![Target::Object(exo)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn obscuring_haze_prevents_damage_by_opponents_creatures_this_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let opp = n - 1;
        let theirs = put(&mut g, opp, "Grizzly Bears");
        let haze = hand(&mut g, 0, "Obscuring Haze");
        g.start_turn(5, opp);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(
            &mut g,
            if n == 2 {
                Action::Attack(theirs)
            } else {
                Action::AttackPlayer(theirs, 0)
            },
        );
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
        act(&mut g, Action::Cast(haze));
        settle(&mut g);
        let before = life(&g);
        advance(&mut g, |g| g.step == Step::EndCombat || g.step == Step::Main2);
        assert_eq!(life(&g)[0], before[0]);
    }
    // Your own creatures still deal damage.
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let haze = hand(&mut g, 0, "Obscuring Haze");
    cast_with(&mut g, haze, first);
    let stomp = hand(&mut g, 0, "Stump Stomp // Burnwillow Clearing");
    cast_with(
        &mut g,
        stomp,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn mindbreak_trap_is_free_after_an_opponents_third_spell_and_exiles_spells() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let trap = hand(&mut g, 0, "Mindbreak Trap");
        let free = |g: &Game| g.legal_actions().contains(&Action::CastAlternative(trap));
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        g.spells_cast[opp] = 2;
        g.pending = Pending::Priority(0);
        assert!(!free(&g));
        g.spells_cast[opp] = 3;
        assert!(free(&g));
        // An uncounterable spell on the stack is exiled all the same.
        g.pending = Pending::Priority(opp);
        let virtue = hand(&mut g, opp, "Absolute Virtue");
        for _ in 0..8 {
            put(&mut g, opp, "Island");
        }
        act(&mut g, Action::Cast(virtue));
        while !matches!(g.pending, Pending::Priority(0)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::CastAlternative(trap));
        run(&mut g, pick(vec![Target::Object(virtue)]));
        assert_eq!(g.obj(virtue).zone, Zone::Exile);
    }
}

#[test]
fn reject_imperfection_proliferates_only_for_a_small_spell() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    g.start_turn(5, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
    let opt = hand(&mut g, 1, "Opt");
    act(&mut g, Action::Cast(opt));
    while !matches!(g.pending, Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    let reject = hand(&mut g, 0, "Reject Imperfection");
    act(&mut g, Action::Cast(reject));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(opt))) {
            Action::Target(Target::Object(opt))
        } else if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(opt).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 2, "Opt's mana value 1: proliferate");
}

#[test]
fn exponential_growth_doubles_power_x_times() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Exponential Growth");
    act(&mut g, Action::CastX(growth, 2));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 8, "2, doubled twice");
    assert_eq!(g.toughness(bears), 2);
}

#[test]
fn gluntch_asks_for_three_players_and_the_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Gluntch, the Bestower");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        advance(&mut g, |g| ask_why(g).as_deref() == Some("GrPdGluntchCounters"));
        act(&mut g, Action::ChoosePlayer(n - 1));
        assert_eq!(ask_why(&g).as_deref(), Some("GrPdGluntchCreature"));
        act(&mut g, Action::Pick(bears));
        assert_eq!(g.obj(bears).counters, 2);
        assert_eq!(ask_why(&g).as_deref(), Some("GrPdGluntchDraw"));
        let l = g.legal_actions();
        assert!(
            !l.contains(&Action::ChoosePlayer(n - 1)),
            "a different player while one is left"
        );
        let hand0 = g.players[0].hand.len();
        act(&mut g, Action::ChoosePlayer(0));
        assert_eq!(g.players[0].hand.len(), hand0 + 1);
        assert_eq!(ask_why(&g).as_deref(), Some("GrPdGluntchTreasures"));
        let q = 1;
        act(&mut g, Action::ChoosePlayer(q));
        assert_eq!(tokens(&g, q, "Treasure"), 2);
    }
}

#[test]
fn master_of_ceremonies_gives_each_choice_to_both_players() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Master of Ceremonies");
        g.start_turn(5, 0);
        let mut picks = Vec::new();
        advance(&mut g, |g| ask_why(g).is_some());
        let hands: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        // Opponent 1 money; opponent 2 friends; opponent 3 secrets.
        for (k, q) in (1..n).enumerate() {
            let Some(Decision::LpPbAsk { player, .. }) = g.decision.clone() else {
                panic!()
            };
            assert_eq!(player, q);
            match k % 3 {
                0 => {
                    act(&mut g, Action::Yes);
                }
                1 => {
                    act(&mut g, Action::No);
                    act(&mut g, Action::Yes);
                }
                _ => {
                    act(&mut g, Action::No);
                    act(&mut g, Action::No);
                }
            }
            picks.push(k % 3);
        }
        assert_eq!(tokens(&g, 1, "Treasure"), 1);
        assert_eq!(tokens(&g, 0, "Treasure"), 1);
        if n == 4 {
            assert_eq!(tokens(&g, 2, "Citizen"), 1);
            assert_eq!(tokens(&g, 0, "Citizen"), 1);
            assert_eq!(g.players[3].hand.len(), hands[3] + 1);
            assert_eq!(g.players[0].hand.len(), hands[0] + 1);
        }
    }
}

#[test]
fn tivit_votes_with_an_additional_vote() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let tivit = hand(&mut g, 0, "Tivit, Seller of Secrets");
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        act(&mut g, Action::Cast(tivit));
        advance(&mut g, |g| ask_why(g).is_some());
        assert_eq!(ask_why(&g).as_deref(), Some("GrPdEvidence"));
        act(&mut g, Action::Yes); // evidence
        assert_eq!(ask_why(&g).as_deref(), Some("GrPdVoteAgain"));
        act(&mut g, Action::Yes);
        act(&mut g, Action::No); // bribery
        for _ in 1..n {
            assert_eq!(ask_why(&g).as_deref(), Some("GrPdEvidence"));
            act(&mut g, Action::No);
        }
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Clue"), 1);
        assert_eq!(tokens(&g, 0, "Treasure"), n);
    }
}

#[test]
fn heartwood_storyteller_offers_the_casters_opponents_a_card() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Heartwood Storyteller");
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        let hands: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        let opt = hand(&mut g, opp, "Opt");
        act(&mut g, Action::Cast(opt));
        run(&mut g, |g: &Game| {
            if ask_why(g).as_deref() == Some("GrPdMayDraw") {
                return Action::Yes;
            }
            first(g)
        });
        for p in 0..n {
            if p != opp {
                assert_eq!(g.players[p].hand.len(), hands[p] + 1, "player {p} drew");
            }
        }
    }
}

#[test]
fn firemane_commando_draws_for_attacks() {
    // Its controller attacking with two.
    let mut g = multi(2);
    put(&mut g, 0, "Firemane Commando");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Runeclaw Bear");
    let h = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 1);
    // At 4 seats, player 1 attacks player 2 with two: player 1 draws; attacking player 0: no draw.
    for at_commando in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Firemane Commando");
        let a = put(&mut g, 1, "Grizzly Bears");
        let b = put(&mut g, 1, "Runeclaw Bear");
        g.start_turn(5, 1);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
        let h = g.players[1].hand.len();
        let q = if at_commando { 0 } else { 2 };
        act(&mut g, Action::AttackPlayer(a, q));
        act(&mut g, Action::AttackPlayer(b, q));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.players[1].hand.len(), h + usize::from(!at_commando));
    }
}

#[test]
fn necrogen_rotpriest_adds_a_poison_counter_to_toxic_hits() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Necrogen Rotpriest");
        let toxic = put(&mut g, 0, "Bilious Skulldweller"); // toxic 1
        let opp = n - 1;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        if n == 2 {
            act(&mut g, Action::Attack(toxic));
        } else {
            act(&mut g, Action::AttackPlayer(toxic, opp));
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::EndCombat || g.step == Step::Main2);
        settle(&mut g);
        assert_eq!(g.players[opp].poison, 2, "toxic 1 and one more");
        // Its deathtouch grant targets only creatures with toxic.
        let bears = put(&mut g, 0, "Grizzly Bears");
        let priest = named(&g, 0, "Necrogen Rotpriest")[0];
        act(&mut g, Action::Activate(priest, 0));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Object(toxic))));
        assert!(!l.contains(&Action::Target(Target::Object(bears))));
    }
}

#[test]
fn elspeths_minus_three_puts_a_small_permanent_with_a_shield_counter() {
    let mut g = game2();
    let elspeth = put(&mut g, 0, "Elspeth Resplendent");
    g.objects[elspeth.0 as usize].loyalty = 5;
    let bears = top(&mut g, 0, "Grizzly Bears");
    top(&mut g, 0, "Serra Angel");
    let l = g.legal_actions();
    let minus = l
        .iter()
        .copied()
        .find(|a| matches!(a, Action::Loyalty(x, 4) if *x == elspeth))
        .expect("the −3");
    act(&mut g, minus);
    run(&mut g, |g: &Game| {
        if ask_why(g).as_deref() == Some("GrPdElspethPick") {
            assert!(!g
                .legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Serra Angel")));
            return Action::Pick(bears);
        }
        first(g)
    });
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).shield_counters, 1);
}

#[test]
fn urban_utopia_and_rising_of_the_day() {
    let mut g = game2();
    let swamp = put(&mut g, 0, "Swamp");
    let utopia = hand(&mut g, 0, "Urban Utopia");
    let h = g.players[0].hand.len();
    cast_with(&mut g, utopia, pick(vec![Target::Object(swamp)]));
    assert_eq!(g.players[0].hand.len(), h, "drew one for the Aura cast");
    g.objects[swamp.0 as usize].tapped = false;
    let m = g
        .mana_sources(0)
        .into_iter()
        .find(|(x, _)| *x == swamp)
        .unwrap()
        .1;
    assert_eq!(m.colors, [true; 5]);
    put(&mut g, 0, "Rising of the Day");
    let legend = put(&mut g, 0, "Captain Sisay");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(legend), g.toughness(legend)), (3, 2));
    assert_eq!(g.power(bears), 2);
    assert!(g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn time_sieve_sacrifices_five_artifacts_for_an_extra_turn() {
    let mut g = game2();
    let sieve = put(&mut g, 0, "Time Sieve");
    for _ in 0..4 {
        put(&mut g, 0, "Sol Ring");
    }
    act(&mut g, Action::ActivateWith(sieve, 0, sieve));
    run(&mut g, first);
    assert_eq!(g.obj(sieve).zone, Zone::Graveyard);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Sol Ring")
            .count(),
        0
    );
}

#[test]
fn hunters_insight_draws_that_many() {
    let mut g = multi(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let insight = hand(&mut g, 0, "Hunter's Insight");
    cast_with(&mut g, insight, pick(vec![Target::Object(bears)]));
    let h = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::EndCombat || g.step == Step::Main2);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 2);
}

#[test]
fn leafkin_avenger_and_captain_sisay() {
    let mut g = game2();
    let leafkin = put(&mut g, 0, "Leafkin Avenger");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(leafkin, 0));
    settle(&mut g);
    let green = g.players[0].pool.iter().filter(|m| m.colors[4]).count();
    assert_eq!(green, 1, "only the Avenger has power 4");
    let sisay = put(&mut g, 0, "Captain Sisay");
    let jaya = top(&mut g, 0, "Jaya's Immolating Inferno");
    top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(sisay, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(jaya)) {
            assert!(!l
                .iter()
                .any(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Grizzly Bears")));
            Action::Pick(jaya)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(jaya).zone, Zone::Hand);
}

#[test]
fn tempting_contract_trades_treasures_at_four_seats() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Tempting Contract");
        g.start_turn(5, 0);
        advance(&mut g, |g| {
            g.step == Step::Main1
                && g.items.is_empty()
                && g.triggered.is_empty()
                && matches!(g.pending, Pending::Priority(_))
        });
        let accepted: usize = (1..n).map(|q| tokens(&g, q, "Treasure")).sum();
        assert_eq!(tokens(&g, 0, "Treasure"), accepted);
    }
}

#[test]
fn armored_scrapgorger_eats_a_card_when_tapped() {
    let mut g = game2();
    let gorger = put(&mut g, 0, "Armored Scrapgorger");
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    g.objects[gorger.0 as usize].kind_counters = 2;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(gorger));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(card)]));
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert_eq!(g.obj(gorger).kind_counters, 3);
    assert_eq!(g.power(gorger), 3);
}

#[test]
fn peter_parker_makes_a_spider_and_turns_into_amazing_spider_man() {
    let mut g = game2();
    for land in ["Forest", "Plains", "Island", "Forest", "Plains", "Island"] {
        put(&mut g, 0, land);
    }
    let peter = hand(&mut g, 0, "Peter Parker // Amazing Spider-Man");
    cast_with(&mut g, peter, first);
    assert_eq!(tokens(&g, 0, "Spider"), 1);
    let spider = named(&g, 0, "Spider")[0];
    assert!(g.keywords(spider).has(Keywords::REACH));
    assert_eq!((g.power(spider), g.toughness(spider)), (2, 1));
    // Web-slinging needs Amazing Spider-Man: nothing yet.
    let tapped = put(&mut g, 0, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let legend = hand(&mut g, 0, "Captain Sisay");
    assert!(!g.legal_actions().contains(&Action::CastWith(legend, tapped)));
    act(&mut g, Action::Activate(peter, 0));
    settle(&mut g);
    assert_eq!(g.def_of(peter).name, "Amazing Spider-Man");
    // Expected 2, the front's mana value, until lane bugs35. CR 202.3b: "The mana value of the back
    // face of a nonmodal double-faced permanent or spell's back face is calculated as though it had
    // the mana cost of its front face." This card's layout is `modal_dfc`, so that doesn't apply: its
    // back has its own mana cost, {1}{G}{W}{U}. CR 712.6e: "While a modal double-faced spell is on the
    // stack or a modal double-faced permanent is on the battlefield, it has only the characteristics
    // of the face that's up."
    assert_eq!(
        g.def_of(peter).cost.mana_value(),
        4,
        "a modal card's back has its own mana value (CR 202.3b)"
    );
    for x in g.permanents(0).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = false;
        }
    }
    // A legendary colored spell: web-slinging {G}{W}{U}, returning the tapped Bears.
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(legend, tapped)));
    let bears2 = hand(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::CastWith(bears2, tapped)),
        "not legendary"
    );
    let before = tapped_lands(&g, 0);
    let life0 = g.players[0].life;
    act(&mut g, Action::CastWith(legend, tapped));
    settle(&mut g);
    assert_eq!(g.players[0].life, life0, "web-slinging costs no life");
    assert_eq!(g.obj(tapped).zone, Zone::Hand);
    assert_eq!(g.obj(legend).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0) - before, 3);
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    tapped(g, p)
}

#[test]
fn mnemonic_betrayal_casts_from_opponents_graveyards_then_returns_the_rest() {
    for n in [2, 4] {
        let mut g = game_n(n);
        for land in ["Island", "Swamp", "Island", "Swamp"] {
            put(&mut g, 0, land);
        }
        let opp = n - 1;
        let bears = graveyard(&mut g, opp, "Grizzly Bears");
        let shock = graveyard(&mut g, opp, "Shock");
        let betrayal = hand(&mut g, 0, "Mnemonic Betrayal");
        cast_with(&mut g, betrayal, first);
        assert_eq!(g.obj(betrayal).zone, Zone::Exile, "exiles itself");
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        // {1}{G}, paid with any type: the Islands and Swamps.
        assert!(g.legal_actions().contains(&Action::Cast(bears)));
        cast_with(&mut g, bears, first);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(g.obj(bears).controller, 0);
        advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
        assert_eq!(
            g.obj(shock).zone,
            Zone::Graveyard,
            "back to its owner's graveyard"
        );
        assert_eq!(g.obj(shock).owner, opp);
    }
}

#[test]
fn opal_palace_makes_commander_colors_and_counters_on_the_commander() {
    let mut g = game2();
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    let sisay = g.add_card(0, cid("Captain Sisay"), Zone::Command); // {2}{G}{W}
    g.commanders[0] = Some(sisay);
    let palace = put(&mut g, 0, "Opal Palace");
    for land in ["Forest", "Swamp", "Swamp", "Swamp"] {
        put(&mut g, 0, land);
    }
    let m = g
        .mana_sources(0)
        .into_iter()
        .find(|(x, _)| *x == palace)
        .map(|s| s.1);
    let _ = m;
    // No Plains: only the Palace's {1}, {T} makes the {W}.
    assert!(g.legal_actions().contains(&Action::Cast(sisay)));
    cast_with(&mut g, sisay, first);
    assert!(g.obj(palace).tapped);
    assert_eq!(g.obj(sisay).zone, Zone::Battlefield);
    assert_eq!(g.obj(sisay).counters, 1, "cast once from the command zone");
}

#[test]
fn opal_palace_makes_nothing_outside_the_identity() {
    let mut g = game2();
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    let sisay = g.add_card(0, cid("Captain Sisay"), Zone::Command); // green and white
    g.commanders[0] = Some(sisay);
    put(&mut g, 0, "Opal Palace");
    put(&mut g, 0, "Swamp");
    put(&mut g, 0, "Swamp");
    let shock = hand(&mut g, 0, "Shock");
    assert!(
        !g.legal_actions().contains(&Action::Cast(shock)),
        "red isn't in Sisay's identity"
    );
}

#[test]
fn serra_paragon_casts_once_from_the_graveyard_and_exiles_it_after() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Serra Paragon");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let forest = graveyard(&mut g, 0, "Forest");
        let l = g.legal_actions();
        assert!(l.contains(&Action::CastFromGraveyardAs(bears, bolt_core::game::PARAGON_CAST)));
        assert!(!l.contains(&Action::CastFromGraveyardAs(angel, bolt_core::game::PARAGON_CAST)));
        assert!(l.contains(&Action::PlayLand(forest)));
        cast_with_action(
            &mut g,
            Action::CastFromGraveyardAs(bears, bolt_core::game::PARAGON_CAST),
        );
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert!(
            !g.legal_actions().contains(&Action::PlayLand(forest)),
            "once each turn"
        );
        let life0 = life(&g)[0];
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        assert_eq!(life(&g)[0], life0 + 2);
    }
    // A land, on a later turn of yours.
    let mut g = game2();
    put(&mut g, 0, "Serra Paragon");
    let forest = graveyard(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
}

fn cast_with_action(g: &mut Game, a: Action) {
    act(g, a);
    run(g, first);
}

#[test]
fn transmute_artifact_pays_the_difference_or_bins_the_card() {
    for pay in [true, false] {
        let mut g = game2();
        for _ in 0..2 {
            put(&mut g, 0, "Island");
        }
        let ring = put(&mut g, 0, "Sol Ring");
        let exo = top(&mut g, 0, "Grafted Exoskeleton"); // mana value 4: {3} more
        let transmute = hand(&mut g, 0, "Transmute Artifact");
        act(&mut g, Action::Cast(transmute));
        run(&mut g, |g: &Game| match ask_why(g).as_deref() {
            Some("GrPdTransmuteSacrifice") => Action::Pick(ring),
            Some("GrPdTransmuteSearch") => Action::Pick(exo),
            Some("GrPdTransmutePay") => {
                if pay {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => first(g),
        });
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
        assert_eq!(
            g.obj(exo).zone,
            if pay { Zone::Battlefield } else { Zone::Graveyard }
        );
    }
    // Mana value at most the sacrificed one's: straight onto the battlefield.
    let mut g = game2();
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let exo = put(&mut g, 0, "Grafted Exoskeleton");
    let ring = top(&mut g, 0, "Sol Ring");
    let transmute = hand(&mut g, 0, "Transmute Artifact");
    act(&mut g, Action::Cast(transmute));
    run(&mut g, |g: &Game| match ask_why(g).as_deref() {
        Some("GrPdTransmuteSacrifice") => Action::Pick(exo),
        Some("GrPdTransmuteSearch") => Action::Pick(ring),
        _ => first(g),
    });
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

#[test]
fn elspeths_four_plus_ones_share_one_loyalty_activation_per_turn() {
    // CR 606.3: one loyalty ability of a permanent per turn, whichever of the four +1s it was.
    for n in [2, 4] {
        let mut g = game_n(n);
        let elspeth = put(&mut g, 0, "Elspeth Resplendent");
        g.objects[elspeth.0 as usize].loyalty = 5;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let loyalties = |g: &Game| {
            g.legal_actions()
                .into_iter()
                .filter(|a| matches!(a, Action::Loyalty(x, _) if *x == elspeth))
                .count()
        };
        assert_eq!(loyalties(&g), 5, "four +1s and the -3 (the -7 needs 7)");
        act(&mut g, Action::Loyalty(elspeth, 0));
        run(&mut g, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(elspeth).loyalty, 6);
        assert_eq!(loyalties(&g), 0, "no second loyalty ability this turn");
        // Another turn of yours: one again.
        g.start_turn(g.turn + n as u32, 0);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(0))
        });
        assert!(loyalties(&g) > 0);
    }
}
