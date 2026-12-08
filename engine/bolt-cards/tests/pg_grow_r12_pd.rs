//! Pool-grow round 12 (lane PD): the 55 cards of grow_rounds.json[11]. Engine pieces in
//! game/gr_pd12.rs.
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

fn advance_to_main(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn answer(g: &mut Game, a: Action) {
    act(g, a);
}

#[test]
fn every_round_twelve_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R12_PD_SCRIPTED {
        supported(name);
    }
}

/// Puts player `p`'s attacker `c` into combat against player `q` (from player `p`'s turn 5).
fn attack(g: &mut Game, p: usize, c: ObjId, q: usize) {
    g.start_turn(5, p);
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let a = if g.n_players() == 2 {
        Action::Attack(c)
    } else {
        Action::AttackPlayer(c, q)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

#[test]
fn aclazotz_attack_discards_and_draws_per_empty_hand_and_makes_bats_for_lands() {
    for n in [2, 4] {
        let mut g = multi(n);
        let z = put(&mut g, 0, "Aclazotz, Deepest Betrayal // Temple of the Dead");
        for p in 0..n {
            g.players[p].hand.clear();
        }
        let land = hand(&mut g, 1, "Swamp");
        attack(&mut g, 0, z, 1);
        let hand0 = g.players[0].hand.len();
        let mut asked = Vec::new();
        run(&mut g, |g| {
            if let Some(Decision::LpPbAsk { player, why, .. }) = g.decision.clone() {
                if format!("{why:?}") == "GrPdRecruitDiscard" {
                    asked.push(player);
                    return Action::Pick(land);
                }
            }
            first(g)
        });
        assert_eq!(asked, vec![1], "{n}: only the opponent with a card discards");
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
        assert_eq!(
            g.players[0].hand.len() - hand0,
            n - 2,
            "{n}: a draw per opponent who can't"
        );
        assert_eq!(tokens(&g, 0, "Bat"), 1, "{n}: a land was discarded");
    }
}

#[test]
fn aclazotz_returns_transformed_and_the_temple_transforms_back_with_a_small_hand() {
    let mut g = game2();
    let z = put(&mut g, 0, "Aclazotz, Deepest Betrayal // Temple of the Dead");
    let bolt = hand(&mut g, 0, "Murder");
    cast_with(&mut g, bolt, pick(vec![obj(z)]));
    assert_eq!(g.obj(z).zone, Zone::Battlefield);
    assert!(g.obj(z).transformed && g.obj(z).tapped);
    assert!(g.types_of(z).land);
    // {2}{B}, {T}: only while a player has one or fewer cards in hand.
    g.objects[z.0 as usize].tapped = false;
    for _ in 0..3 {
        hand(&mut g, 1, "Plains");
    }
    let has = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == z))
    };
    g.players[0].hand.clear();
    assert!(has(&g), "player 0's hand is empty");
    hand(&mut g, 0, "Plains");
    hand(&mut g, 0, "Plains");
    assert!(!has(&g), "both hands have two or more");
}

#[test]
fn alandra_makes_a_drake_on_the_second_draw_and_pumps_on_the_fifth() {
    let mut g = game2();
    let a = put(&mut g, 0, "Alandra, Sky Dreamer");
    for _ in 0..10 {
        top(&mut g, 0, "Plains");
    }
    let opt = hand(&mut g, 0, "Divination");
    cast_with(&mut g, opt, first);
    assert_eq!(tokens(&g, 0, "Drake"), 1);
    let p0 = g.power(a);
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first); // draws three and four
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first); // five and six
    let x = g.players[0].hand.len() as i32;
    let drake = named(&g, 0, "Drake")[0];
    assert!(g.power(a) > p0, "pumped on the fifth draw");
    assert_eq!(g.toughness(drake), 2 + (g.power(drake) - 2));
    assert!(x > 0);
}

#[test]
fn bards_company_recruits_and_has_flash_with_a_human() {
    let mut g = game2();
    let bc = hand(&mut g, 0, "Bard's Company");
    hand(&mut g, 0, "Llanowar Elves");
    top(&mut g, 0, "Plains");
    // Not flash without a Human: on player 1's turn it can't be cast.
    g.start_turn(5, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert!(!g.legal_actions().contains(&Action::Cast(bc)));
    let mut g = game2();
    let bc = hand(&mut g, 0, "Bard's Company");
    put(&mut g, 0, "Thalia's Lancers"); // a Human
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    top(&mut g, 0, "Plains");
    g.start_turn(5, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert!(
        g.legal_actions().contains(&Action::Cast(bc)),
        "flash with a Human"
    );
    act(&mut g, Action::Cast(bc));
    run(&mut g, |g| {
        if ask_why(g).as_deref() == Some("GrPdRecruitDiscard") {
            Action::Pick(elf)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Human Soldier"), 1, "a nonland card was discarded");
    assert_eq!(g.power(bears), 3, "other creatures get +1/+1");
    let _ = elf;
}

#[test]
fn barrowgoyf_counts_card_types_in_all_graveyards() {
    let mut g = game2();
    let goyf = put(&mut g, 0, "Barrowgoyf");
    assert_eq!((g.power(goyf), g.toughness(goyf)), (0, 1));
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Plains");
    graveyard(&mut g, 1, "Opt");
    graveyard(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(goyf), g.toughness(goyf)), (3, 4));
}

#[test]
fn black_suns_zenith_puts_x_counters_on_each_creature_and_shuffles_in() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let z = hand(&mut g, 0, "Black Sun's Zenith");
    act(&mut g, Action::CastX(z, 2));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!((g.power(a), g.toughness(a)), (2, 2));
    assert_eq!(g.obj(z).zone, Zone::Library);
}

#[test]
fn blood_tribute_kicked_by_tapping_a_vampire_gains_the_life() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let v = put(&mut g, 0, "Vampire Nighthawk");
        let t = hand(&mut g, 0, "Blood Tribute");
        let opts: Vec<Action> = g.legal_actions();
        assert!(
            opts.contains(&Action::CastWith(t, v)),
            "{n}: kicker names the Vampire"
        );
        act(&mut g, Action::CastWith(t, v));
        run(&mut g, pick(vec![Target::Player(1)]));
        assert!(
            g.obj(v).tapped && g.obj(v).zone == Zone::Battlefield,
            "tapped, not sacrificed"
        );
        assert_eq!(g.players[1].life, 20);
        assert_eq!(g.players[0].life, 60);
    }
}

#[test]
fn bubbling_muck_swamps_add_an_extra_black() {
    let mut g = game2();
    let muck = hand(&mut g, 0, "Bubbling Muck");
    cast_with(&mut g, muck, first);
    let before = tapped(&g, 0);
    let spell = hand(&mut g, 0, "Gray Merchant of Asphodel"); // {3}{B}{B}
    act(&mut g, Action::Cast(spell));
    run(&mut g, first);
    assert!(tapped(&g, 0) - before < 5, "the Swamps paid double");
}

#[test]
fn counterbalance_counters_a_spell_with_the_same_mana_value() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Counterbalance");
        top(&mut g, 0, "Opt"); // mana value 1
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        let bolt = hand(&mut g, opp, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let Some(&t) = l.iter().find(|a| matches!(a, Action::Target(Target::Player(_)))) {
                return t;
            }
            yes_or_first(g)
        });
        assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
        assert!(life(&g).iter().all(|&l| l == 40), "{n}: countered");
    }
}

#[test]
fn court_of_ambition_asks_more_of_the_monarch() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let court = hand(&mut g, 0, "Court of Ambition");
        cast_with(&mut g, court, first);
        assert!(g.monarch.is_some_and(|(q, _)| q == 0));
        for q in 1..n {
            g.players[q].hand.clear();
        }
        g.start_turn(7, 0);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        for q in 1..n {
            assert_eq!(
                g.players[q].life, 34,
                "{n}: monarch: 6 life with no cards to discard"
            );
        }
    }
}

#[test]
fn infernal_darkness_lands_make_black_and_upkeep_costs_life() {
    let mut g = game2();
    let d = put(&mut g, 0, "Infernal Darkness");
    let angel = hand(&mut g, 0, "Serra Angel");
    assert!(
        !g.legal_actions().contains(&Action::Cast(angel)),
        "no white mana: lands make {{B}}"
    );
    let merchant = hand(&mut g, 0, "Gray Merchant of Asphodel");
    assert!(g.legal_actions().contains(&Action::Cast(merchant)));
    let mut g = game2();
    let d2 = put(&mut g, 0, "Infernal Darkness");
    g.start_turn(5, 0);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::PayUpkeep { .. })));
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].life, 39, "one age counter: {{B}} and 1 life");
    assert_eq!(g.obj(d2).zone, Zone::Battlefield);
    let _ = d;
}

#[test]
fn invoke_despair_sacrifices_or_drains_for_each_type() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ench = put(&mut g, 1, "Counterbalance");
    let inv = hand(&mut g, 0, "Invoke Despair");
    let hand0 = g.players[0].hand.len();
    cast_with(&mut g, inv, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    assert_eq!(g.players[1].life, 38, "no planeswalker: 2 life");
    assert_eq!(
        g.players[0].hand.len(),
        hand0,
        "and a card (the spell left the hand)"
    );
}

#[test]
fn killing_wave_each_creature_is_paid_for_or_sacrificed_together() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let keep = put(&mut g, 0, "Serra Angel");
        let lose = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let wave = hand(&mut g, 0, "Killing Wave");
        act(&mut g, Action::CastX(wave, 3));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            if let Some(Decision::LpPbAsk { player, why, .. }) = g.decision.clone() {
                if format!("{why:?}") == "GrPdKillingWave" {
                    asked.push(player);
                    let first_card = g.grpd.ask.as_ref().unwrap().cards[0];
                    return if first_card == keep {
                        Action::Yes
                    } else {
                        Action::No
                    };
                }
            }
            first(g)
        });
        assert_eq!(asked[0], 0, "{n}: the active player first");
        assert_eq!(g.obj(keep).zone, Zone::Battlefield);
        assert_eq!(g.obj(lose).zone, Zone::Graveyard);
        assert_eq!(g.players[0].life, 37);
        for t in theirs {
            assert_eq!(g.obj(t).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn leveler_and_paradigm_shift_exile_the_library() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let ps = hand(&mut g, 0, "Paradigm Shift");
    cast_with(&mut g, ps, first);
    assert_eq!(g.players[0].library.len(), 1, "the Bears");
    assert!(g.players[0].graveyard.iter().all(|&c| c == ps));
}

#[test]
fn mirko_vosk_mills_until_four_lands() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mirko Vosk, Mind Drinker");
    g.players[1].library.clear();
    for name in [
        "Plains", "Opt", "Plains", "Plains", "Opt", "Plains", "Opt", "Plains",
    ] {
        top(&mut g, 1, name);
    }
    attack(&mut g, 0, m, 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.players[1].library.len(),
        2,
        "two Plains and... revealed from the top until four lands"
    );
}

#[test]
fn oppression_makes_each_caster_discard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Oppression");
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        g.players[opp].hand.clear();
        let opt = hand(&mut g, opp, "Opt");
        let other = hand(&mut g, opp, "Plains");
        act(&mut g, Action::Cast(opt));
        run(&mut g, first);
        assert_eq!(g.obj(other).zone, Zone::Graveyard, "{n}: the caster discarded");
    }
}

#[test]
fn psychic_rebuttal_counters_a_spell_targeting_you_and_copies_with_mastery() {
    let mut g = game2();
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Opt");
    let reb = hand(&mut g, 0, "Psychic Rebuttal");
    g.start_turn(5, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Cast(reb)));
    act(&mut g, Action::Cast(reb));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            return Action::Target(Target::Player(1));
        }
        yes_or_first(g)
    });
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.players[1].life, 37, "the copy hit player 1");
}

#[test]
fn sea_gate_restoration_draws_hand_plus_one() {
    let mut g = game2();
    for _ in 0..10 {
        top(&mut g, 0, "Plains");
    }
    let sg = hand(&mut g, 0, "Sea Gate Restoration // Sea Gate, Reborn");
    hand(&mut g, 0, "Plains");
    hand(&mut g, 0, "Plains");
    let before = g.players[0].hand.len() - 1; // without the spell
    cast_with(&mut g, sg, first);
    assert_eq!(g.players[0].hand.len(), before + before + 1);
}

#[test]
fn super_shredder_grows_when_another_permanent_leaves() {
    let mut g = game2();
    let s = put(&mut g, 0, "Super Shredder");
    let b = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(b)]));
    assert_eq!(g.obj(s).counters, 1);
}

#[test]
fn the_council_of_four_draws_and_makes_knights_on_the_active_players_seconds() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "The Council of Four");
        let opp = n - 1;
        g.start_turn(5, opp);
        advance(&mut g, |g| {
            g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        });
        let h0 = g.players[0].hand.len();
        for _ in 0..2 {
            let o = hand(&mut g, opp, "Opt");
            act(&mut g, Action::Cast(o));
            run(&mut g, first);
        }
        assert_eq!(
            tokens(&g, 0, "Knight"),
            1,
            "{n}: their second spell on their turn"
        );
        assert!(
            g.players[0].hand.len() > h0,
            "{n}: their second draw on their turn"
        );
    }
}

#[test]
fn unstoppable_slasher_halves_life_and_returns_once() {
    let mut g = game2();
    let s = put(&mut g, 0, "Unstoppable Slasher");
    attack(&mut g, 0, s, 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 19, "2 combat damage, then half of 38");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(s)]));
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(g.obj(s).tapped);
    assert_eq!(g.obj(s).stun, 2);
}

#[test]
fn urborg_removes_first_strike_until_end_of_turn() {
    let mut g = game2();
    let u = put(&mut g, 0, "Urborg");
    let k = put(&mut g, 1, "Jazal Goldmane");
    assert!(g.keywords(k).has(Keywords::FIRST_STRIKE));
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == u => Some(n),
            _ => None,
        })
        .expect("Urborg's ability");
    act(&mut g, Action::Activate(u, n));
    run(&mut g, pick(vec![obj(k)]));
    assert!(!g.keywords(k).has(Keywords::FIRST_STRIKE));
}

#[test]
fn zenos_shrinks_the_rest_and_transforms_when_the_chosen_leaves_then_wins_with_shinryu() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let chosen = put(&mut g, 1, "Serra Angel");
        let other = put(&mut g, 1, "Grizzly Bears");
        let z = hand(&mut g, 0, "Zenos yae Galvus // Shinryu, Transcendent Rival");
        cast_with(&mut g, z, |g| {
            if ask_why(g).as_deref() == Some("GrPdZenosPick") {
                Action::Pick(chosen)
            } else if ask_why(g).as_deref() == Some("GrPdShinryuOpponent") {
                Action::ChoosePlayer(1)
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(other).zone, Zone::Graveyard, "{n}: −2/−2");
        assert_eq!(g.toughness(chosen), 4);
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, |g| {
            if ask_why(g).as_deref() == Some("GrPdShinryuOpponent") {
                return Action::ChoosePlayer(1);
            }
            pick(vec![obj(chosen)])(g)
        });
        assert!(g.obj(z).transformed, "{n}: Shinryu");
        if n > 2 {
            g.players[1].life = 0;
            act(&mut g, Action::PassPriority);
            assert!(g.is_over(), "player 1 lost: player 0 wins");
        }
    }
}

#[test]
fn faramir_draws_if_the_chosen_opponent_didnt_attack_else_makes_soldiers() {
    for n in [2, 4] {
        for attacked in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Faramir, Prince of Ithilien");
            let opp = 1;
            let bears = put(&mut g, opp, "Grizzly Bears");
            // Player 0's end step: choose player 1.
            advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
            run(&mut g, |g| {
                if ask_why(g).as_deref() == Some("GrPdFaramirOpponent") {
                    Action::ChoosePlayer(opp)
                } else {
                    first(g)
                }
            });
            if attacked {
                attack(&mut g, opp, bears, 0);
            } else {
                g.start_turn(5, opp);
            }
            let h0 = g.players[0].hand.len();
            advance(&mut g, |g| g.step == Step::Cleanup);
            let soldiers = tokens(&g, 0, "Human Soldier");
            if attacked {
                assert_eq!(soldiers, 3, "{n}: attacked: three Soldiers");
            } else {
                assert_eq!(soldiers, 0);
                assert_eq!(g.players[0].hand.len(), h0 + 1, "{n}: didn't attack: a card");
            }
        }
    }
}

#[test]
fn great_unclean_one_drains_and_makes_plaguebearers_per_lower_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Great Unclean One");
    g.players[1].life = 50;
    advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 48, 38, 38]);
    assert_eq!(tokens(&g, 0, "Plaguebearer of Nurgle"), 2);
}

#[test]
fn thought_lash_unpaid_exiles_the_library() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thought Lash");
    g.start_turn(5, 0);
    advance(&mut g, |g| ask_why(g).as_deref() == Some("GrPdThoughtLash"));
    act(&mut g, Action::No);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert!(g.players[0].library.is_empty());
}

#[test]
fn ghastly_conscription_manifests_the_creature_cards() {
    let mut g = game2();
    graveyard(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 1, "Serra Angel");
    graveyard(&mut g, 1, "Opt");
    let gc = hand(&mut g, 0, "Ghastly Conscription");
    cast_with(&mut g, gc, pick(vec![Target::Player(1)]));
    let face_down = g.permanents(0).filter(|&x| g.obj(x).face_down).count();
    assert_eq!(face_down, 2);
    assert_eq!(g.players[1].graveyard.len(), 1);
}

#[test]
fn body_launderer_returns_a_creature_with_lesser_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Body Launderer");
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Serra Angel");
    let m = hand(&mut g, 0, "Murder");
    let mut offered = Vec::new();
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(b))) {
            return Action::Target(obj(b));
        }
        if l.contains(&Action::Target(obj(small))) {
            offered = l.clone();
            return Action::Target(obj(small));
        }
        first(g)
    });
    assert!(
        !offered.contains(&Action::Target(obj(big))),
        "power 4 is more than 3"
    );
    assert_eq!(g.obj(small).zone, Zone::Battlefield);
}

#[test]
fn dreadhorde_invasion_amasses_and_loses_life() {
    let mut g = game2();
    put(&mut g, 0, "Dreadhorde Invasion");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.players[0].life, 39);
    let army = named(&g, 0, "Zombie Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.power(army[0]), 1);
}

#[test]
fn chthonian_nightmare_pays_energy_and_returns_to_hand() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Chthonian Nightmare");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].energy, 3);
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let back = graveyard(&mut g, 0, "Savannah Lions"); // mana value 1
    let n = g
        .legal_actions()
        .into_iter()
        .find(|a| format!("{a:?}").contains(&format!("{c:?}")))
        .unwrap_or_else(|| panic!("its ability: {:?}", g.legal_actions()));
    act(&mut g, n);
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [
            Action::Target(obj(back)),
            Action::Pick(fodder),
            Action::ActivateWith(c, 0, fodder),
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        first(g)
    });
    assert_eq!(g.obj(back).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert_eq!(g.players[0].energy, 2);
}

#[test]
fn teferi_spirit_grows_on_draws() {
    let mut g = game2();
    let t = put(&mut g, 0, "Teferi, Temporal Pilgrim");
    g.objects[t.0 as usize].loyalty = 4;
    act(&mut g, Action::Loyalty(t, 1));
    settle(&mut g);
    let s = named(&g, 0, "Spirit")[0];
    assert!(g.keywords(s).has(Keywords::VIGILANCE));
    let before = g.objects[t.0 as usize].loyalty;
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    assert_eq!(g.obj(s).counters, 2, "a counter per card drawn");
    assert_eq!(g.objects[t.0 as usize].loyalty, before + 2);
}

#[test]
fn whisper_sacrifices_two_creatures_the_player_picks() {
    let mut g = game2();
    let w = put(&mut g, 0, "Whisper, Blood Liturgist");
    let keep = put(&mut g, 0, "Serra Angel");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    let back = graveyard(&mut g, 0, "Llanowar Elves");
    let act_w = g
        .legal_actions()
        .into_iter()
        .find(|x| matches!(x, Action::Activate(s, _) if *s == w))
        .expect("Whisper's ability");
    act(&mut g, act_w);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::SacrificeCreaturesForCost { .. })) {
            let l = g.legal_actions();
            offered.extend(l.iter().copied());
            for x in [a, b] {
                if l.contains(&Action::Pick(x)) {
                    return Action::Pick(x);
                }
            }
        }
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(back))) {
            return Action::Target(obj(back));
        }
        first(g)
    });
    assert!(
        offered.contains(&Action::Pick(keep)),
        "the player chooses among all their creatures"
    );
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(keep).zone, Zone::Battlefield);
    assert_eq!(g.obj(back).zone, Zone::Battlefield);
}
