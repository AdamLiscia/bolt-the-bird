//! Cards push 4, lane bugs23: paying life while your life total can't change, Moraug's second
//! landfall, and Warden of the Grove's X once it's gone. Helpers as in w4_c_bugs17.rs.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 activates `id`'s ability `k`, aiming at `at` if it asks, and everything resolves.
fn activate(g: &mut Game, id: ObjId, k: usize, at: Option<ObjId>) {
    act(g, Action::Activate(id, k));
    run(g, pick(at.map(Target::Object).into_iter().collect()));
}

/// Everything until the next turn begins, "until end of turn" effects included.
fn end_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| g.turn > turn);
}

/// The cards or creatures offered as `Pick`s now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Whether seat `p` may do `a` now, with priority.
fn may_do(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority until seat `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Seat 0 casts Flare of Fortitude: "Until end of turn, your life total can't change, ...".
fn flare(g: &mut Game) {
    let c = hand(g, 0, "Flare of Fortitude");
    cast_with(g, c, first);
}

/// Seat 0's life total can't change until its turn `until` (as Teferi's Protection leaves it), for
/// tests in which seat 0 has no mana or needs its permanents.
fn lock(g: &mut Game, until: u32) {
    g.life_locked_until[0] = Some(until);
}

// ------------------------------- 1. Paying life while the life total can't change
//
// CR 119.8: "If an effect says that a player can't lose life, that player can't make an exchange such
// that the player's life total would become lower; [...] In addition, a cost that involves having that
// player pay life can't be paid."
// CR 119.4b: "Players can always pay 0 life, no matter what their (or their team's) life total is, and
// even if an effect says players can't pay life."
// Teferi's Protection (2017-08-25): "You can't pay a cost that includes the payment of any amount of life
// other than 0 life." Flare of Fortitude (2024-06-07) has the same ruling.

#[test]
fn no_pay_life_ability_can_be_activated_while_life_cant_change() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let fetch = put(&mut g, 0, "Wooded Foothills");
        let doom = put(&mut g, 0, "Doom Whisperer");
        let greed = put(&mut g, 0, "Greed");
        let wraith = hand(&mut g, 0, "Street Wraith");
        let theirs = put(&mut g, q, "Doom Whisperer");
        for x in [fetch, doom, greed, wraith] {
            assert!(may_do(&g, Action::Activate(x, 0)), "{}", g.def_of(x).name);
        }
        flare(&mut g);
        for x in [fetch, doom, greed, wraith] {
            assert!(!may_do(&g, Action::Activate(x, 0)), "{}", g.def_of(x).name);
        }
        // Only "your" life total: another player still pays.
        priority_to(&mut g, q);
        assert!(may_do(&g, Action::Activate(theirs, 0)));
        act(&mut g, Action::Activate(theirs, 0));
        assert_eq!(g.players[q].life, 38);
        run(&mut g, first);
        assert_eq!(g.players[0].life, 40);
        // "Until end of turn": the next turn, seat 0 can pay again.
        end_turn(&mut g);
        priority_to(&mut g, 0);
        assert!(may_do(&g, Action::Activate(doom, 0)));
    }
}

/// "As this land enters, you may pay 2 life. If you don't, it enters tapped."
#[test]
fn a_shock_land_enters_tapped_under_teferis_protection() {
    for n in [2, 4] {
        let mut g = multi(n);
        let tp = hand(&mut g, 0, "Teferi's Protection");
        cast_with(&mut g, tp, first);
        let shrine = hand(&mut g, 0, "Godless Shrine");
        act(&mut g, Action::PlayLand(shrine));
        run(&mut g, |g| {
            assert!(!may_do(g, Action::Yes), "2 life can't be paid");
            Action::No
        });
        assert_eq!(g.obj(shrine).zone, Zone::Battlefield);
        assert!(g.obj(shrine).tapped);
        assert_eq!(g.players[0].life, 40);
    }
}

/// CR 119.4: "... the player may do so only if their life total is greater than or equal to the amount
/// of the payment."
#[test]
fn a_shock_land_enters_tapped_at_1_life_and_may_be_paid_for_at_2() {
    for (life, pay) in [(1, false), (2, true)] {
        let mut g = game2();
        g.players[0].life = life;
        let shrine = hand(&mut g, 0, "Godless Shrine");
        act(&mut g, Action::PlayLand(shrine));
        assert!(matches!(g.decision, Some(Decision::ShockLand { .. })));
        assert_eq!(may_do(&g, Action::Yes), pay);
        act(&mut g, Action::No);
        assert!(g.obj(shrine).tapped);
        assert_eq!(g.players[0].life, life);
    }
}

#[test]
fn spells_that_cost_life_need_their_other_way_while_life_cant_change() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let dismember = hand(&mut g, 0, "Dismember"); // {1}{B/P}{B/P}
        let snuff = hand(&mut g, 0, "Snuff Out"); // {3}{B}, or 4 life
        let triumph = hand(&mut g, 0, "Bitter Triumph"); // discard a card or pay 3 life
        let deluge = hand(&mut g, 0, "Toxic Deluge"); // pay X life
        for a in [
            Action::CastAlternative(dismember),
            Action::CastAlternative(snuff),
            Action::Cast(triumph),
            Action::CastWith(triumph, deluge),
            Action::CastX(deluge, 3),
        ] {
            assert!(may_do(&g, a), "{a:?}");
        }
        flare(&mut g);
        for a in [
            Action::CastAlternative(dismember),
            Action::CastAlternative(snuff),
            Action::Cast(triumph),
            Action::CastX(deluge, 1),
        ] {
            assert!(!may_do(&g, a), "{a:?}");
        }
        for a in [
            Action::Cast(dismember),
            Action::Cast(snuff),
            Action::CastWith(triumph, deluge),
        ] {
            assert!(may_do(&g, a), "{a:?}");
        }
        // Paying 0 life stays legal (CR 119.4b).
        assert!(may_do(&g, Action::CastX(deluge, 0)));
        act(&mut g, Action::CastX(deluge, 0));
        run(&mut g, first);
        assert_eq!(g.obj(deluge).zone, Zone::Graveyard);
        cast_with(&mut g, dismember, pick(vec![obj(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(g.players[0].life, 40);
    }
}

#[test]
fn bolas_citadel_casts_nothing_but_free_cards_while_life_cant_change() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        flare(&mut g);
        let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
        assert!(!may_do(&g, Action::Cast(lions)), "1 life");
        let petal = g.add_card(0, cid("Lotus Petal"), Zone::Library);
        assert!(may_do(&g, Action::Cast(petal)), "0 life (CR 119.4b)");
        let plains = g.add_card(0, cid("Plains"), Zone::Library);
        assert!(may_do(&g, Action::PlayLand(plains)));
    }
}

/// "{T}, Pay 1 life: Add one mana of any color."
#[test]
fn a_land_that_costs_life_makes_no_mana_while_life_cant_change() {
    for n in [2, 4] {
        for (land, artifact) in [("Mana Confluence", None), ("Spire of Industry", Some("Sol Ring"))] {
            let mut g = game_with(n, 0);
            put(&mut g, 0, land);
            if let Some(a) = artifact {
                let a = put(&mut g, 0, a);
                g.objects[a.0 as usize].tapped = true;
            }
            let lions = hand(&mut g, 0, "Savannah Lions"); // {W}
            let ring = hand(&mut g, 0, "Sol Ring"); // {1}
            assert!(may_do(&g, Action::Cast(lions)), "{land}");
            let until = g.turn + 1;
            lock(&mut g, until);
            assert!(!may_do(&g, Action::Cast(lions)), "{land}");
            // Spire of Industry still has "{T}: Add {C}."
            assert_eq!(may_do(&g, Action::Cast(ring)), artifact.is_some(), "{land}");
        }
    }
}

/// K'rrik: "For each {B} in a cost, you may pay 2 life rather than pay that mana."
#[test]
fn krrik_pays_no_black_mana_with_life_while_life_cant_change() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 0, "K'rrik, Son of Yawgmoth");
        put(&mut g, 0, "Plains");
        let whisper = hand(&mut g, 0, "Night's Whisper"); // {1}{B}
        assert!(may_do(&g, Action::Cast(whisper)));
        let until = g.turn + 1;
        lock(&mut g, until);
        assert!(!may_do(&g, Action::Cast(whisper)));
        put(&mut g, 0, "Swamp");
        assert!(may_do(&g, Action::Cast(whisper)), "with mana");
    }
}

/// "For each of those cards, pay 4 life or put the card on top of your library."
#[test]
fn sylvan_library_puts_the_cards_back_while_life_cant_change() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Sylvan Library");
        let turn = 3 + n as u32;
        lock(&mut g, turn + 1);
        g.players[0].hand.clear(); // no cleanup discard
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::SylvanPayOrTop { .. }))
        });
        assert_eq!(g.turn, turn);
        assert_eq!(g.legal_actions(), vec![Action::No]);
        act(&mut g, Action::No);
        run(&mut g, no_or_first);
        assert_eq!(g.players[0].hand.len(), 1, "the turn's draw");
        assert_eq!(g.players[0].life, 40);
    }
}

/// "Whenever another creature you control dies, you may pay 2 life. If you do, draw a card."
#[test]
fn you_may_pay_life_isnt_offered_while_life_cant_change() {
    for n in [2, 4] {
        for locked in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Erebos, Bleak-Hearted");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let murder = hand(&mut g, 0, "Murder");
            if locked {
                let until = g.turn + 1;
                lock(&mut g, until);
            }
            let mut asked = false;
            act(&mut g, Action::Cast(murder));
            run(&mut g, |g| {
                if matches!(g.decision, Some(Decision::MayPayLife { .. })) {
                    asked = true;
                    return Action::Yes;
                }
                pick(vec![obj(bears)])(g)
            });
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            assert_eq!(asked, !locked);
            assert_eq!(g.players[0].life, if locked { 40 } else { 38 });
            assert_eq!(
                g.players[0].hand.len(),
                if locked { 0 } else { 1 } + start_hand(n)
            );
        }
    }
}

/// Seat 0's cards in hand as `multi(n)` begins.
fn start_hand(n: usize) -> usize {
    multi(n).players[0].hand.len()
}

/// "Ward—Pay 3 life."
#[test]
fn a_life_ward_counters_the_spell_while_life_cant_change() {
    for n in [2, 4] {
        for locked in [false, true] {
            let mut g = multi(n);
            let witch = put(&mut g, far(n), "Sedgemoor Witch");
            let murder = hand(&mut g, 0, "Murder");
            if locked {
                flare(&mut g);
            }
            act(&mut g, Action::Cast(murder));
            let mut asked = false;
            run(&mut g, |g| {
                if matches!(g.decision, Some(Decision::PayWardLife { .. })) {
                    asked = true;
                    assert_eq!(may_do(g, Action::Yes), !locked);
                    return yes_or_first(g);
                }
                pick(vec![obj(witch)])(g)
            });
            assert!(asked);
            let zone = if locked {
                Zone::Battlefield
            } else {
                Zone::Graveyard
            };
            assert_eq!(g.obj(witch).zone, zone);
            assert_eq!(g.players[0].life, if locked { 40 } else { 37 });
        }
    }
}

/// "Starting with you, each player may pay any amount of life."
#[test]
fn plague_of_vermin_takes_only_0_from_a_player_whose_life_cant_change() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        flare(&mut g);
        let plague = hand(&mut g, 0, "Plague of Vermin");
        act(&mut g, Action::Cast(plague));
        let mut asked = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if g.pending == Pending::Decide(0) {
                asked += 1;
                assert_eq!(l, vec![Action::Mode(0)], "0 life only (CR 119.4b)");
            } else if g.pending == Pending::Decide(q) && g.players[q].life == 40 {
                return Action::Mode(3);
            }
            l[0]
        });
        assert!(asked >= 2, "asked each time around");
        assert_eq!(tokens(&g, 0, "Rat").len(), 0);
        assert_eq!(tokens(&g, q, "Rat").len(), 3);
        assert_eq!((g.players[0].life, g.players[q].life), (40, 37));
    }
}

/// "When you cast this spell, any player may pay half their life, rounded up."
#[test]
fn temporal_extortion_doesnt_ask_a_player_whose_life_cant_change() {
    for n in [2, 4] {
        let mut g = multi(n);
        flare(&mut g);
        let extortion = hand(&mut g, 0, "Temporal Extortion");
        act(&mut g, Action::Cast(extortion));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            if let (Pending::Decide(p), Some(Decision::MayPayLife { .. })) = (g.pending, &g.decision) {
                asked.push(p);
            }
            no_or_first(g)
        });
        assert_eq!(asked, (1..n).collect::<Vec<_>>());
    }
}

/// "At the beginning of your end step, you may pay any amount of life. If you do, draw that many
/// cards."
#[test]
fn necrodominance_draws_nothing_while_life_cant_change() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Necrodominance");
        flare(&mut g);
        let turn = g.turn;
        advance(&mut g, |g| {
            assert!(
                !matches!(g.decision, Some(Decision::ChooseNumber { .. })),
                "0 at most"
            );
            g.turn > turn
        });
        assert_eq!(g.players[0].life, 40);
    }
}

/// Terror of the Peaks: "Spells your opponents cast that target this creature cost an additional 3 life
/// to cast." A total cost that can't be paid can't be chosen (CR 119.4, 601.2h).
#[test]
fn terror_of_the_peaks_cant_be_targeted_with_a_spell_by_a_player_who_cant_pay_3_life() {
    for n in [2, 4] {
        let q = far(n);
        for (life, locked, pays) in [
            (40, false, true),
            (40, true, false),
            (3, false, true),
            (2, false, false),
        ] {
            let mut g = multi(n);
            let terror = put(&mut g, q, "Terror of the Peaks");
            let murder = hand(&mut g, 0, "Murder");
            g.players[0].life = life;
            if locked {
                flare(&mut g);
            }
            // The only creature: without the life, there's no legal target.
            assert_eq!(
                may_do(&g, Action::Cast(murder)),
                pays,
                "life {life}, locked {locked}"
            );
            let bears = put(&mut g, q, "Grizzly Bears");
            act(&mut g, Action::Cast(murder));
            let targets = object_targets(&g);
            assert!(targets.contains(&bears));
            assert_eq!(targets.contains(&terror), pays, "life {life}, locked {locked}");
        }
    }
}

/// Perch Protection's gift: "until your next turn, your life total can't change".
#[test]
fn perch_protection_stops_paying_life_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let perch = hand(&mut g, 0, "Perch Protection"); // {4}{W}{W}
        let wraith = hand(&mut g, 0, "Street Wraith");
        assert!(may_do(&g, Action::Activate(wraith, 0)));
        act(&mut g, Action::CastKicked(perch));
        run(&mut g, first);
        assert_eq!(g.obj(perch).zone, Zone::Exile);
        assert!(!may_do(&g, Action::Activate(wraith, 0)));
    }
}

/// Indulgent Tormentor's 3 life is a payment, so "whenever you pay life" sees it (CR 119.4).
#[test]
fn indulgent_tormentors_3_life_is_paid() {
    for n in [2, 4] {
        for locked in [false, true] {
            let mut g = multi(n);
            let font = put(&mut g, 0, "Font of Agonies");
            put(&mut g, 1, "Indulgent Tormentor");
            if locked {
                lock(&mut g, 5);
            }
            // Seat 1's upkeep, aimed at seat 0, which has no creature to sacrifice.
            advance(&mut g, |g| {
                (g.turn, g.step) == (4, Step::Upkeep) && !matches!(g.pending, Pending::Priority(_))
                    || g.step == Step::Draw && g.turn == 4
            });
            assert_eq!(g.step, Step::Upkeep);
            run(&mut g, |g| {
                let l = g.legal_actions();
                let at = Action::Target(Target::Player(0));
                if l.contains(&at) {
                    return at;
                }
                yes_or_first(g)
            });
            assert_eq!(g.players[0].life, if locked { 40 } else { 37 });
            assert_eq!(g.obj(font).kind_counters, if locked { 0 } else { 3 });
        }
    }
}

/// Invigorate: "If you control a Forest, rather than pay this spell's mana cost, you may have an opponent
/// gain 3 life." Teferi's Protection (2017-08-25): "If a cost includes causing you to gain life (like the
/// alternative cost of an opponent's Invigorate does), that cost can't be paid."
#[test]
fn invigorates_cost_needs_an_opponent_who_can_gain_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let invigorate = hand(&mut g, 0, "Invigorate");
        let until = g.turn + 1;
        for q in 1..n {
            assert!(may_do(&g, Action::CastAlternative(invigorate)));
            g.life_locked_until[q] = Some(until);
        }
        assert!(!may_do(&g, Action::CastAlternative(invigorate)));
        // With one opponent left, that's the one who gains it.
        g.life_locked_until[n - 1] = None;
        act(&mut g, Action::CastAlternative(invigorate));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.power(bears), 6);
        let mut want = vec![40; n];
        want[n - 1] = 43;
        assert_eq!(life(&g), want);
    }
}

// ------------------------------- 2. Moraug: one combat for each landfall
//
// "Landfall — Whenever a land you control enters, if it's your main phase, there's an additional combat
// phase after this phase."
// CR 500.8: "Some effects can add phases to a turn. They do this by adding the phases directly after the
// specified phase. If multiple extra phases are created after the same phase, the most recently created
// phase will occur first."
// Moraug (2020-09-25): "There won't be an additional main phase after the additional combat phase. For
// example, if the landfall ability resolves twice during your postcombat main phase, you'll get two
// consecutive additional combat phases after your main phase (untapping your creatures at the beginning of
// each), followed by your ending phase."

/// Plays the rest of the turn without attacks: the combat ('c') and main ('m') phases that begin.
fn phases(g: &mut Game) -> String {
    let (turn, mut out, mut at) = (g.turn, String::new(), g.step);
    while g.turn == turn && g.step != Step::End {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
        if g.step != at {
            at = g.step;
            match at {
                Step::BeginCombat => out.push('c'),
                Step::Main1 | Step::Main2 => out.push('m'),
                _ => {}
            }
        }
    }
    out
}

/// Seat 0 with Moraug and `k` landfalls in the main phase it's in: fetch lands' and a land drop.
fn landfalls(g: &mut Game, k: usize) {
    for _ in 0..k {
        // Each fetch land finds a Mountain: one landfall.
        let fetch = put(g, 0, "Wooded Foothills");
        let mountain = g.add_card(0, cid("Mountain"), Zone::Library);
        act(g, Action::Activate(fetch, 0));
        run(g, |g| {
            let a = Action::Pick(mountain);
            if may_do(g, a) {
                a
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(mountain).zone, Zone::Battlefield);
    }
}

#[test]
fn moraug_adds_one_combat_for_each_landfall_in_the_first_main_phase() {
    for n in [2, 4] {
        for (k, want) in [(0, "cm"), (1, "ccm"), (2, "cccm"), (3, "ccccm")] {
            let mut g = multi(n);
            put(&mut g, 0, "Moraug, Fury of Akoum");
            landfalls(&mut g, k);
            assert_eq!(phases(&mut g), want, "{n} seats, {k} landfalls");
            assert_eq!(g.combats_this_turn as usize, k + 1);
        }
    }
}

#[test]
fn moraug_adds_one_combat_for_each_landfall_in_the_second_main_phase() {
    for n in [2, 4] {
        for (k, want) in [(1, "c"), (2, "cc"), (3, "ccc")] {
            let mut g = multi(n);
            put(&mut g, 0, "Moraug, Fury of Akoum");
            advance(&mut g, |g| {
                g.step == Step::Main2 && g.pending == Pending::Priority(0)
            });
            landfalls(&mut g, k);
            assert_eq!(phases(&mut g), want, "{n} seats, {k} landfalls");
        }
    }
}

/// "At the beginning of that combat, untap all creatures you control": each additional combat, not the
/// turn's own.
#[test]
fn moraug_untaps_the_team_for_each_added_combat() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Moraug, Fury of Akoum");
        let bears = put(&mut g, 0, "Grizzly Bears"); // 2/2
        landfalls(&mut g, 2);
        let mut attacks = 0;
        for _ in 0..3 {
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let a = if g.multi_combat {
                Action::AttackPlayer(bears, q)
            } else {
                Action::Attack(bears)
            };
            if may_do(&g, a) {
                attacks += 1;
                act(&mut g, a);
            }
            act(&mut g, Action::FinishAttacks);
        }
        assert_eq!(attacks, 2, "tapped in the turn's own combat");
        assert_eq!(g.players[q].life, 40 - 3 - 4, "+1/+0 for each attack");
    }
}

/// Aggravated Assault: "After this main phase, there is an additional combat phase followed by an
/// additional main phase." The most recently created phases occur first.
#[test]
fn moraug_and_a_combat_with_a_main_phase_come_in_the_order_of_cr_500_8() {
    for n in [2, 4] {
        for (assault_first, want) in [(true, "ccmcm"), (false, "cmccm")] {
            let mut g = multi(n);
            put(&mut g, 0, "Moraug, Fury of Akoum");
            let assault = put(&mut g, 0, "Aggravated Assault");
            if assault_first {
                activate(&mut g, assault, 0, None);
                landfalls(&mut g, 1);
            } else {
                landfalls(&mut g, 1);
                activate(&mut g, assault, 0, None);
            }
            assert_eq!(phases(&mut g), want, "{n} seats, assault first {assault_first}");
        }
    }
}

// ------------------------------- 3. Warden of the Grove: X as it last existed
//
// "Whenever another nontoken creature you control enters, it endures X, where X is the number of
// counters on this creature."
// CR 608.2h: "... if it's no longer in that zone, or if the effect has moved it from a public zone to a
// hidden zone, the effect uses the object's last known information."
// Warden of the Grove (2025-04-04): "If Warden of the Grove is no longer on the battlefield at that time,
// the number of counters on it as it last existed on the battlefield is used ..."

/// Seat 0's Warden with three +1/+1 counters; a creature enters, and with the
/// trigger on the stack seat 0 casts `answer` on the Warden. Returns X, if it was asked for.
fn warden_x(n: usize, answer: Option<&str>) -> Option<u8> {
    let mut g = multi(n);
    let warden = put(&mut g, 0, "Warden of the Grove");
    g.objects[warden.0 as usize].counters = 3;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let answer = answer.map(|a| hand(&mut g, 0, a));
    act(&mut g, Action::Cast(bears));
    let mut guard = 0;
    while !g.items.iter().any(|i| i.source == warden) {
        guard += 1;
        assert!(guard < 50, "no trigger");
        act(
            &mut g,
            match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => g.legal_actions()[0],
            },
        );
    }
    let mut x = None;
    if let Some(a) = answer {
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(a));
    }
    run(&mut g, |g| {
        if let Some(Decision::EndureOther { target, n, .. }) = g.decision {
            assert_eq!(target, bears);
            x = Some(n);
            return Action::Yes;
        }
        pick(vec![obj(warden)])(g)
    });
    if let Some(x) = x {
        assert_eq!(g.obj(bears).counters, x as i32);
    }
    x
}

#[test]
fn warden_of_the_groves_x_is_its_last_known_number_of_counters() {
    for n in [2, 4] {
        assert_eq!(warden_x(n, None), Some(3), "still there");
        assert_eq!(warden_x(n, Some("Swords to Plowshares")), Some(3), "exiled");
        assert_eq!(warden_x(n, Some("Murder")), Some(3), "died");
        // A new object: the ability looks at the one it came from (CR 400.7).
        assert_eq!(warden_x(n, Some("Cloudshift")), Some(3), "blinked");
    }
}
