//! Push 3 core, lane P: choices the player makes instead of the engine (bolt-core/src/game/w3c_p.rs),
//! and the cards that unlocks (src/scripts/w3_c_p.rs). Helpers copied from tests/w2_l8.rs.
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

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
}

/// The decision `f` recognizes is asked now; then there's something to answer, and only with actions
/// the bots' encoder knows (it doesn't know `TapForMana`; these are lane P's).
fn asked(g: &Game, f: impl Fn(&Decision) -> bool) -> bool {
    let yes = matches!(g.pending, Pending::Decide(_)) && g.decision.as_ref().is_some_and(f);
    if yes {
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "{:?}", g.decision);
        for a in legal {
            assert!(
                matches!(
                    a,
                    Action::Pick(_)
                        | Action::Mode(_)
                        | Action::Yes
                        | Action::No
                        | Action::Amount(_)
                        | Action::Target(_)
                ),
                "{a:?}"
            );
        }
    }
    yes
}

fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !f(g) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn every_scripted_card_is_supported() {
    for name in [
        "Kellogg, Dangerous Mind",
        "Super Combo",
        "Unstable Molecule Suit",
        "Lazotep Reaver",
        "Return the Favor",
        "Sentinel's Eyes",
    ] {
        supported(name);
    }
}

// ---- amass ----

/// One Army: no question. Two: the player picks, and only that one grows.
#[test]
fn amass_asks_which_of_two_armies_gets_the_counters() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let reaver = hand(&mut g, 0, "Lazotep Reaver");
        act(&mut g, Action::Cast(reaver));
        run(&mut g, |g| panic!("nothing to choose: {:?}", g.decision));
        let made = tokens(&g, 0, "Zombie Army");
        assert_eq!(made.len(), 1);
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (1, 1));

        let orc = token(&mut g, 0, "Orc Army");
        g.objects[orc.0 as usize].counters = 2;
        let theirs = token(&mut g, seats - 1, "Orc Army");
        g.objects[theirs.0 as usize].counters = 2;
        let again = hand(&mut g, 0, "Lazotep Reaver");
        act(&mut g, Action::Cast(again));
        pass_until(&mut g, |g| {
            asked(g, |d| matches!(d, Decision::W3cPAmassArmy { .. }))
        });
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(picks(&g), vec![made[0], orc], "your Armies only");
        act(&mut g, Action::Pick(orc));
        settle(&mut g);
        assert_eq!((g.power(orc), g.power(made[0]), g.power(theirs)), (3, 1, 2));
        assert!(g.has_subtype(orc, "Zombie") && g.has_subtype(orc, "Orc"));
    }
}

// ---- escape and delve ----

#[test]
fn escape_exiles_the_cards_the_player_picks() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let bear = put(&mut g, 0, "Llanowar Elves");
        let eyes = graveyard(&mut g, 0, "Sentinel's Eyes");
        let gy: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, "Plains")).collect();
        let theirs = graveyard(&mut g, seats - 1, "Plains");
        act(&mut g, Action::CastAlternative(eyes));
        assert!(asked(&g, |d| matches!(d, Decision::EscapeExile { need: 2, .. })));
        assert_eq!(picks(&g), gy);
        act(&mut g, Action::Pick(gy[3]));
        assert_eq!(picks(&g), gy[..3], "not one twice");
        act(&mut g, Action::Pick(gy[1]));
        act(&mut g, Action::Target(obj(bear)));
        let zones: Vec<Zone> = gy.iter().map(|&x| g.obj(x).zone).collect();
        let (gone, kept) = (Zone::Exile, Zone::Graveyard);
        assert_eq!(zones, [kept, gone, kept, gone]);
        assert_eq!(g.obj(theirs).zone, kept);
        settle(&mut g);
        assert_eq!(g.obj(eyes).attached_to.map(|a| a.0), Some(bear));
        assert_eq!((g.power(bear), g.toughness(bear)), (2, 2));
        assert!(g.keywords(bear).has(Keywords::VIGILANCE));
        assert_eq!(untapped_lands(&g, 0), 24, "{{W}}");
    }
}

#[test]
fn escape_with_no_card_to_spare_asks_nothing_and_no_takes_it_back() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let eyes = graveyard(&mut g, 0, "Sentinel's Eyes");
    let gy: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Plains")).collect();
    act(&mut g, Action::CastAlternative(eyes));
    act(&mut g, Action::Target(obj(elf)));
    assert!(gy.iter().all(|&x| g.obj(x).zone == Zone::Exile));
    settle(&mut g);

    let mut g = game2();
    put(&mut g, 0, "Llanowar Elves");
    let eyes = graveyard(&mut g, 0, "Sentinel's Eyes");
    let gy: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Plains")).collect();
    let before = g.legal_actions();
    act(&mut g, Action::CastAlternative(eyes));
    act(&mut g, Action::Pick(gy[0]));
    act(&mut g, Action::No);
    assert_eq!(g.legal_actions(), before, "as before the cast");
    assert!(gy.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    assert_eq!((g.obj(eyes).zone, untapped_lands(&g, 0)), (Zone::Graveyard, 25));
}

#[test]
fn delve_exiles_the_cards_the_player_picks() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let cruise = hand(&mut g, 0, "Treasure Cruise");
        let gy: Vec<ObjId> = (0..5).map(|_| graveyard(&mut g, 0, "Plains")).collect();
        act(&mut g, Action::Cast(cruise));
        assert!(asked(&g, |d| matches!(d, Decision::ChooseDelve { .. })));
        act(&mut g, Action::Amount(3));
        assert!(asked(&g, |d| matches!(d, Decision::EscapeExile { need: 3, .. })));
        for k in [4, 2, 1] {
            act(&mut g, Action::Pick(gy[k]));
        }
        let left: Vec<ObjId> = gy
            .iter()
            .copied()
            .filter(|&x| g.obj(x).zone == Zone::Graveyard)
            .collect();
        assert_eq!(left, [gy[0], gy[3]]);
        assert_eq!(untapped_lands(&g, 0), 20, "{{7}}{{U}} less three");
        // All of them: nothing to pick.
        let mut g = game_n(seats);
        let cruise = hand(&mut g, 0, "Treasure Cruise");
        for _ in 0..5 {
            graveyard(&mut g, 0, "Plains");
        }
        act(&mut g, Action::Cast(cruise));
        act(&mut g, Action::Amount(5));
        assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.decision);
        assert_eq!(untapped_lands(&g, 0), 22);
    }
}

// ---- "Sacrifice N [subtype]s" ----

#[test]
fn kellogg_sacrifices_the_five_treasures_picked_and_takes_a_creature() {
    for seats in [2, 4] {
        let them = seats - 2 + (seats == 2) as usize; // seat 1 of 2, seat 2 of 4
        let mut g = game_n(seats);
        let kellogg = put(&mut g, 0, "Kellogg, Dangerous Mind");
        let elf = put(&mut g, them, "Llanowar Elves");
        let t: Vec<ObjId> = (0..7).map(|_| token(&mut g, 0, "Treasure")).collect();
        let firsts: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateWith(k, 0, v) if k == kellogg => Some(v),
                _ => None,
            })
            .collect();
        assert_eq!(firsts, t, "any of them first");
        act(&mut g, Action::ActivateWith(kellogg, 0, t[6]));
        for k in [1, 3, 4, 5] {
            assert!(asked(&g, |d| matches!(
                d,
                Decision::PayWithObjects { need: 5, .. }
            )));
            assert!(!picks(&g).contains(&t[6]));
            act(&mut g, Action::Pick(t[k]));
        }
        act(&mut g, Action::Target(obj(elf)));
        let left: Vec<ObjId> = tokens(&g, 0, "Treasure");
        assert_eq!(left, [t[0], t[2]]);
        settle(&mut g);
        assert_eq!(g.obj(elf).controller, 0);
        // As long as you control Kellogg.
        g.objects[kellogg.0 as usize].damage = 5;
        let other = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(other));
        settle(&mut g);
        assert_eq!(g.obj(kellogg).zone, Zone::Graveyard);
        assert_eq!(g.obj(elf).controller, them);
    }
}

#[test]
fn exactly_enough_treasures_ask_nothing() {
    let mut g = game2();
    let kellogg = put(&mut g, 0, "Kellogg, Dangerous Mind");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let t: Vec<ObjId> = (0..5).map(|_| token(&mut g, 0, "Treasure")).collect();
    act(&mut g, Action::ActivateWith(kellogg, 0, t[2]));
    act(&mut g, Action::Target(obj(elf)));
    assert!(tokens(&g, 0, "Treasure").is_empty());
    settle(&mut g);
    assert_eq!(g.obj(elf).controller, 0);
    // Attacking makes one.
    act(&mut g, Action::PassPriority);
    pass_until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(kellogg));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

// ---- copies ----

/// Super Combo replicated twice: the original and each copy hit a different creature, the copies'
/// targets all chosen before anyone gets priority; at four seats, the last at seat 2.
#[test]
fn replicated_copies_get_new_targets() {
    for seats in [2, 4] {
        let them = seats / 2; // seat 1 of 2, seat 2 of 4
        let mut g = game_n(seats);
        let mine = put(&mut g, 0, "Serra Angel");
        let mut foes: Vec<ObjId> = (0..2).map(|_| put(&mut g, 1, "Serra Angel")).collect();
        foes.push(put(&mut g, them, "Serra Angel"));
        let combo = hand(&mut g, 0, "Super Combo");
        act(&mut g, Action::CastX(combo, 2));
        act(&mut g, Action::Target(obj(mine)));
        act(&mut g, Action::Target(obj(foes[0])));
        assert_eq!(untapped_lands(&g, 0), 19, "{{1}}{{G}} and {{2}} twice");
        pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        for foe in [foes[2], foes[1]] {
            assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
            act(&mut g, Action::Target(obj(mine)));
            assert!(object_targets(&g).contains(&foes[0]), "or the same one");
            act(&mut g, Action::Target(obj(foe)));
        }
        assert!(matches!(g.pending, Pending::Priority(_)));
        assert_eq!(g.items.len(), 3);
        settle(&mut g);
        assert!(foes.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
        assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    }
}

#[test]
fn replicated_copies_with_no_other_target_ask_nothing() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let foe = put(&mut g, 1, "Serra Angel");
    let combo = hand(&mut g, 0, "Super Combo");
    act(&mut g, Action::CastX(combo, 2));
    act(&mut g, Action::Target(obj(mine)));
    act(&mut g, Action::Target(obj(foe)));
    run(&mut g, |g| {
        panic!("nothing to choose: {:?} {:?}", g.pending, g.decision)
    });
    assert_eq!(g.obj(foe).damage, 3);
}

/// Pyromatics' copy at a player who isn't next to you.
#[test]
fn a_copy_can_be_aimed_at_any_player() {
    let mut g = game_n(4);
    let pyro = hand(&mut g, 0, "Pyromatics");
    act(&mut g, Action::CastX(pyro, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    for q in 0..4 {
        assert!(g.legal_actions().contains(&Action::Target(Target::Player(q))));
    }
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 39, 39, 40]);
}

#[test]
fn thousand_year_storms_copies_get_new_targets() {
    let mut g = game_n(4);
    put(&mut g, 0, "Thousand-Year Storm");
    for _ in 0..2 {
        let first_bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(first_bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        let mut aims = [2, 3].into_iter();
        run(&mut g, |_| Action::Target(Target::Player(aims.next().unwrap())));
    }
    assert_eq!(
        life(&g),
        [40, 34, 37, 40],
        "two Bolts, and one copy of the second"
    );
}

// ---- equip commander ----

#[test]
fn equip_commander_asks_which_of_two_commanders() {
    for (seats, name) in [
        (2, "Unstable Molecule Suit"),
        (4, "Unstable Molecule Suit"),
        (2, "Commander's Plate"),
    ] {
        let mut g = game_n(seats);
        let suit = put(&mut g, 0, name);
        let a = put(&mut g, 0, "Bello, Bard of the Brambles");
        g.commanders[0] = Some(a);
        act(&mut g, Action::Activate(suit, 0));
        run(&mut g, |g| panic!("one commander: {:?}", g.decision));
        assert_eq!(g.obj(suit).attached_to.map(|x| x.0), Some(a));

        let b = put(&mut g, 0, "Ms. Bumbleflower");
        g.partners[0] = Some(b);
        let theirs = put(&mut g, seats - 1, "Ms. Bumbleflower");
        g.commanders[seats - 1] = Some(theirs);
        act(&mut g, Action::Activate(suit, 0));
        assert!(asked(&g, |d| matches!(d, Decision::W3cPEquipCommander { .. })));
        assert_eq!(picks(&g), [b, a], "yours, the other one first");
        act(&mut g, Action::Pick(b));
        settle(&mut g);
        assert_eq!(g.obj(suit).attached_to.map(|x| x.0), Some(b));
        // Chosen as it's activated: one that's gone by then leaves it where it was.
        act(&mut g, Action::Activate(suit, 0));
        act(&mut g, Action::Pick(a));
        g.objects[a.0 as usize].damage = 99;
        settle(&mut g);
        assert_eq!(g.obj(suit).attached_to.map(|x| x.0), Some(b));
    }
}

#[test]
fn unstable_molecule_suit_protects_its_wearer() {
    let mut g = game2();
    let suit = put(&mut g, 0, "Unstable Molecule Suit");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert!(
        !g.legal_actions().contains(&Action::Activate(suit, 0)),
        "no commander"
    );
    act(&mut g, Action::Activate(suit, 1));
    settle(&mut g);
    assert_eq!((g.power(elf), g.toughness(elf)), (3, 3));
    assert!(g.keywords(elf).has(Keywords::INDESTRUCTIBLE));
}

// ---- abilities on the stack ----

/// Two abilities of one Top: the opponent (seat 2 of 4) counters the lower one.
#[test]
fn voidslime_counters_the_ability_the_player_picks() {
    for seats in [2, 4] {
        let them = seats / 2;
        for pick in [0u8, 1] {
            let mut g = game_n(seats);
            let top = put(&mut g, 0, "Sensei's Divining Top");
            let slime = hand(&mut g, them, "Voidslime");
            let cards = g.players[0].hand.len();
            act(&mut g, Action::Activate(top, 0)); // look
            act(&mut g, Action::Activate(top, 1)); // draw, on top of it
            for _ in 0..them {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.pending, Pending::Priority(them));
            act(&mut g, Action::Cast(slime));
            act(&mut g, Action::Target(obj(top)));
            assert!(asked(
                &g,
                |d| matches!(d, Decision::W3cPStackAbility { options, .. } if options.len() == 2)
            ));
            assert_eq!(g.pending, Pending::Decide(them));
            assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
            act(&mut g, Action::Mode(pick));
            let mut looked = false;
            run(&mut g, |g| {
                looked = true;
                first(g)
            });
            let drew = g.players[0].hand.len() > cards;
            assert_eq!(
                (drew, looked),
                (pick == 1, pick == 0),
                "seats {seats}, pick {pick}"
            );
        }
    }
}

/// One ability: nothing is asked. And a picked ability that has resolved by then isn't replaced by
/// the source's other one.
#[test]
fn a_picked_ability_that_is_gone_is_not_replaced() {
    let mut g = game2();
    let top = put(&mut g, 0, "Sensei's Divining Top");
    let (one, two) = (hand(&mut g, 1, "Voidslime"), hand(&mut g, 1, "Voidslime"));
    act(&mut g, Action::Activate(top, 0));
    act(&mut g, Action::Activate(top, 1));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(one));
    act(&mut g, Action::Target(obj(top)));
    act(&mut g, Action::Mode(0));
    act(&mut g, Action::Cast(two));
    act(&mut g, Action::Target(obj(top)));
    act(&mut g, Action::Mode(0)); // the same one
    let mut looked = false;
    run(&mut g, |g| {
        looked = true;
        first(g)
    });
    assert!(looked, "the look ability resolved: only the draw was countered");
    assert_eq!(g.obj(top).zone, Zone::Battlefield);
}

// ---- "change the target" ----

/// A Bolt aimed at its caster's victim (seat 0) goes to seat 2 of 4, and it has to go somewhere.
#[test]
fn return_the_favor_must_change_the_target() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let bad = hand(&mut g, 0, "Return the Favor");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        act(&mut g, Action::CastModal(bad, 1));
        act(&mut g, Action::Target(obj(bolt)));
        pass_until(&mut g, |g| {
            asked(g, |d| matches!(d, Decision::ChooseNewTarget { .. }))
        });
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::No) && !legal.contains(&Action::Target(Target::Player(1))));
        for q in (0..seats).filter(|&q| q != 1) {
            assert!(legal.contains(&Action::Target(Target::Player(q))));
        }
        let to = if seats == 2 { 0 } else { 2 };
        act(&mut g, Action::Target(Target::Player(to)));
        settle(&mut g);
        let lost: Vec<usize> = (0..seats).filter(|&q| life(&g)[q] == 37).collect();
        assert_eq!(lost, [to]);
    }
}

/// A Counterspell pointed at your spell can be turned on Return the Favor itself, and with a
/// source's two abilities, the one picked is changed.
#[test]
fn return_the_favor_turns_a_counterspell_on_itself() {
    let mut g = game2();
    let elf = hand(&mut g, 0, "Llanowar Elves");
    let bad = hand(&mut g, 0, "Return the Favor");
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(elf));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(elf)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::CastModal(bad, 1));
    act(&mut g, Action::Target(obj(counter)));
    pass_until(&mut g, |g| {
        asked(g, |d| matches!(d, Decision::ChooseNewTarget { .. }))
    });
    assert_eq!(g.legal_actions(), [Action::Target(obj(bad))]);
    act(&mut g, Action::Target(obj(bad)));
    settle(&mut g);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert_eq!(g.obj(counter).zone, Zone::Graveyard);
}

// ---- convoke ----

fn convoking(g: &Game) -> bool {
    asked(g, |d| matches!(d, Decision::W3cPConvoke { .. }))
}

fn tapped(g: &Game, of: &[ObjId]) -> Vec<bool> {
    of.iter().map(|&x| g.obj(x).tapped).collect()
}

/// Scatter the Seeds ({3}{G}{G}) with lands to spare: any number of creatures, summoning sick and
/// mana creatures too, the rest with mana.
#[test]
fn convoke_taps_the_creatures_picked_and_lands_for_the_rest() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let angel = put(&mut g, 0, "Serra Angel");
        let bear = g.add_card(0, cid("Serra Angel"), Zone::Battlefield); // summoning sick
        let elf = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, seats - 1, "Serra Angel");
        let mine = [angel, bear, elf];

        // None at all.
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(seeds));
        assert!(convoking(&g));
        assert_eq!(g.pending, Pending::Decide(0));
        let offered = picks(&g);
        assert!(mine.iter().all(|x| offered.contains(x)) && !offered.contains(&theirs));
        act(&mut g, Action::Yes);
        assert_eq!(tapped(&g, &mine), [false; 3]);
        assert_eq!(untapped_lands(&g, 0), 20);
        settle(&mut g);

        // Two of them.
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(seeds));
        act(&mut g, Action::Pick(bear));
        assert!(g.legal_actions().contains(&Action::Yes));
        act(&mut g, Action::Pick(elf));
        assert!(!picks(&g).contains(&elf));
        act(&mut g, Action::Yes);
        assert_eq!(tapped(&g, &mine), [false, true, true]);
        assert_eq!(untapped_lands(&g, 0), 17);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Saproling").len(), 6);
        assert!(!g.obj(theirs).tapped);
    }
}

/// {3}{G}{G} with four lands that can't make green and creatures of which two are green: a white
/// creature first would leave a {G} unpaid once the lands and the Saprolings can't cover it.
#[test]
fn convoke_never_offers_a_pick_that_cant_be_paid() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        for _ in 0..3 {
            put(&mut g, 0, "Plains");
        }
        let white = put(&mut g, 0, "Serra Angel");
        let green: Vec<ObjId> = (0..3).map(|_| token(&mut g, 0, "Elf Warrior")).collect();
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(seeds));
        // {3} from Plains or Angel; both {G} from Elf Warriors.
        assert!(convoking(&g));
        assert!(
            !g.legal_actions().contains(&Action::Yes),
            "not without two green ones"
        );
        let mut offered = picks(&g);
        offered.sort_by_key(|x| x.0);
        let mut all = vec![white];
        all.extend(&green);
        all.sort_by_key(|x| x.0);
        assert_eq!(offered, all);
        act(&mut g, Action::Pick(green[2]));
        act(&mut g, Action::Pick(white));
        assert!(!g.legal_actions().contains(&Action::Yes), "a {{G}} is left");
        act(&mut g, Action::Pick(green[0]));
        assert!(g.legal_actions().contains(&Action::Yes));
        act(&mut g, Action::Yes);
        assert_eq!(tapped(&g, &green), [true, false, true]);
        assert!(g.obj(white).tapped);
        assert_eq!(untapped_lands(&g, 0), 1);

        // Now a wrong pick: two lands, two white and two green creatures. Only two others fit.
        let mut g = game_with(seats, 0);
        for _ in 0..2 {
            put(&mut g, 0, "Plains");
        }
        let white: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Serra Angel")).collect();
        let green: Vec<ObjId> = (0..2).map(|_| token(&mut g, 0, "Elf Warrior")).collect();
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(seeds));
        // The green ones have to: they aren't asked about, only which white one helps.
        assert_eq!(picks(&g), white);
        assert!(!g.legal_actions().contains(&Action::Yes));
        act(&mut g, Action::Pick(white[1]));
        act(&mut g, Action::Yes); // or the other one too, for a Plains
        assert_eq!(tapped(&g, &green), [true, true]);
        assert_eq!(tapped(&g, &white), [false, true]);
        assert_eq!(untapped_lands(&g, 0), 0);
    }
}

#[test]
fn convoke_that_needs_every_creature_asks_nothing() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Forest");
    }
    let two: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Serra Angel")).collect();
    let seeds = hand(&mut g, 0, "Scatter the Seeds");
    act(&mut g, Action::Cast(seeds));
    assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.decision);
    assert_eq!((tapped(&g, &two), untapped_lands(&g, 0)), (vec![true; 2], 0));
    // Nor two mana creatures and no land: both are tapped whichever way. With a third, one is spared.
    for (elves, asks) in [(2, false), (3, true)] {
        let mut g = game_with(2, 0);
        for _ in 0..elves {
            put(&mut g, 0, "Llanowar Elves");
        }
        let swarm = hand(&mut g, 0, "Sprout Swarm");
        act(&mut g, Action::Cast(swarm));
        assert_eq!(convoking(&g), asks, "{:?}", g.decision);
    }
    // And with no creature.
    let mut g = game2();
    let seeds = hand(&mut g, 0, "Scatter the Seeds");
    act(&mut g, Action::Cast(seeds));
    assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.decision);
}
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn settle(g: &mut Game) {
    run(g, first);
}

#[test]
fn ox_of_agonas_escapes_and_refills_the_hand() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let ox = graveyard(&mut g, 0, "Ox of Agonas");
        let mut gy: Vec<ObjId> = (0..7).map(|_| graveyard(&mut g, 0, "Plains")).collect();
        assert!(!g.legal_actions().contains(&Action::CastAlternative(ox)));
        gy.push(graveyard(&mut g, 0, "Plains"));
        let held = hand(&mut g, 0, "Plains");
        let theirs = g.players[1].hand.len();
        act(&mut g, Action::CastAlternative(ox));
        settle(&mut g);
        assert!(gy.iter().all(|&x| g.obj(x).zone == Zone::Exile));
        assert_eq!((g.power(ox), g.toughness(ox)), (5, 3));
        assert_eq!(g.obj(held).zone, Zone::Graveyard);
        assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), (3, theirs));
        assert_eq!(untapped_lands(&g, 0), 23);
    }
}

#[test]
fn charred_graverobber_returns_an_outlaw_card() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Charred Graverobber"); // a Mercenary
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 1, "Charred Graverobber");
    let c = hand(&mut g, 0, "Charred Graverobber");
    act(&mut g, Action::Cast(c));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.legal_actions(), [Action::Target(obj(dead))]);
    settle(&mut g);
    assert_eq!(g.obj(dead).zone, Zone::Hand);
    assert_eq!((g.power(c), g.toughness(c)), (3, 1));

    // Escaped, with a counter.
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Charred Graverobber");
    for _ in 0..4 {
        graveyard(&mut g, 0, "Plains");
    }
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (4, 2));
    assert!(g.players[0].graveyard.is_empty());
}

#[test]
fn peter_parkers_camera_copies_an_ability_three_times() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let camera = hand(&mut g, 0, "Peter Parker's Camera");
        act(&mut g, Action::Cast(camera));
        settle(&mut g);
        assert_eq!(g.obj(camera).kind_counters, 3);
        for left in [2, 1, 0] {
            g.objects[camera.0 as usize].tapped = false;
            let faeries = put(&mut g, 0, "Thornwind Faeries");
            let before = life(&g);
            act(&mut g, Action::Activate(faeries, 0));
            act(&mut g, Action::Target(Target::Player(1)));
            act(&mut g, Action::Activate(camera, 0));
            act(&mut g, Action::Target(obj(faeries)));
            assert_eq!(g.obj(camera).kind_counters, left);
            let last = Target::Player(seats - 1);
            let aim = if seats == 2 { obj(faeries) } else { last };
            run(&mut g, |g| {
                assert!(g.legal_actions().contains(&Action::Target(aim)));
                Action::Target(aim)
            });
            assert_eq!(life(&g)[1], before[1] - 1);
            if seats == 4 {
                assert_eq!(life(&g)[3], before[3] - 1);
            } else {
                assert_eq!(g.obj(faeries).zone, Zone::Graveyard);
            }
        }
        // Out of film.
        g.objects[camera.0 as usize].tapped = false;
        let faeries = put(&mut g, 0, "Thornwind Faeries");
        act(&mut g, Action::Activate(faeries, 0));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(!g.legal_actions().contains(&Action::Activate(camera, 0)));
    }
}

#[test]
fn return_the_favor_copies_and_changes_targets() {
    for seats in [2, 4] {
        let them = seats / 2;
        for (mode, mana) in [(0u8, 3), (1, 3), (2, 4)] {
            let mut g = game_n(seats);
            let bolt = hand(&mut g, them, "Lightning Bolt");
            let favor = hand(&mut g, 0, "Return the Favor");
            for _ in 0..them {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Player(0)));
            while g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::CastModal(favor, mode));
            for _ in 0..=(mode == 2) as usize {
                act(&mut g, Action::Target(obj(bolt)));
            }
            assert_eq!(untapped_lands(&g, 0), 25 - mana);
            run(&mut g, |_| Action::Target(Target::Player(them)));
            let lost: Vec<i32> = (0..seats).map(|q| 40 - life(&g)[q]).collect();
            let mut want = vec![0; seats];
            want[0] = if mode == 0 { 3 } else { 0 };
            want[them] = if mode == 2 { 6 } else { 3 };
            assert_eq!(lost, want, "mode {mode}, seats {seats}");
        }

        // An opponent's ability: the copy is yours.
        let mut g = game_n(seats);
        let faeries = put(&mut g, them, "Thornwind Faeries");
        let favor = hand(&mut g, 0, "Return the Favor");
        for _ in 0..them {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(faeries, 0));
        act(&mut g, Action::Target(Target::Player(0)));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::CastModal(favor, 0));
        act(&mut g, Action::Target(obj(faeries)));
        pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(g.pending, Pending::ChooseTarget(0), "you choose");
        act(&mut g, Action::Target(obj(faeries)));
        settle(&mut g);
        assert_eq!(g.obj(faeries).zone, Zone::Graveyard);
        assert_eq!(life(&g)[0], 39);
    }
}

/// The decision which kind of counter to remove, with these kinds (0: +1/+1, 1: -1/-1, 2: stun, 9:
/// its own kind), the engine's old pick first.
fn removing(g: &Game, want: &[u8]) -> bool {
    asked(
        g,
        |d| matches!(d, Decision::W3cPRemoveCounter { kinds, .. } if kinds == want),
    )
}

/// Glen Elendra Guardian with these -1/-1 and stun counters, its ability activated at a spell.
fn guardian(seats: usize, minus: i32, stun: i32) -> (Game, ObjId, ObjId) {
    let mut g = game_n(seats);
    let guardian = put(&mut g, 0, "Glen Elendra Guardian");
    g.objects[guardian.0 as usize].counters = -minus;
    g.objects[guardian.0 as usize].stun = stun;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(guardian, 0));
    (g, guardian, bolt)
}

#[test]
fn glen_elendra_guardian_removes_the_kind_picked() {
    for seats in [2, 4] {
        for (pick, left) in [(2, (-2, 0)), (1, (-1, 1))] {
            let (mut g, guardian, bolt) = guardian(seats, 2, 1);
            assert!(removing(&g, &[1, 2]), "{:?}", g.decision);
            act(&mut g, Action::Mode(pick));
            act(&mut g, Action::Target(obj(bolt)));
            assert_eq!((g.obj(guardian).counters, g.obj(guardian).stun), left);
            settle(&mut g);
            assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
            assert_eq!(life(&g)[1], 40, "countered");
        }
        // One kind: no question.
        for (minus, stun) in [(2, 0), (0, 2)] {
            let (mut g, guardian, bolt) = guardian(seats, minus, stun);
            assert_eq!(g.pending, Pending::ChooseTarget(0));
            act(&mut g, Action::Target(obj(bolt)));
            let o = g.obj(guardian);
            assert_eq!(-o.counters + o.stun, 1);
        }
    }
}

#[test]
fn reaping_willow_removes_the_two_kinds_picked() {
    // (-1/-1 and stun counters on it, the picks, what's left)
    for (minus, stun, picks, left) in [
        (3, 1, &[2u8][..], (-2, 0)), // then only -1/-1 counters are left: not asked again
        (3, 1, &[1, 2], (-2, 0)),
        (3, 2, &[1, 1], (-1, 2)),
        (3, 2, &[2, 2], (-3, 0)),
        (3, 0, &[], (-1, 0)),
    ] {
        let mut g = game2();
        let willow = put(&mut g, 0, "Reaping Willow");
        g.objects[willow.0 as usize].counters = -minus;
        g.objects[willow.0 as usize].stun = stun;
        let elf = graveyard(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Activate(willow, 0));
        for &k in picks {
            assert!(removing(&g, &[1, 2]) || removing(&g, &[2, 1]), "{:?}", g.decision);
            act(&mut g, Action::Mode(k));
        }
        act(&mut g, Action::Target(obj(elf)));
        assert_eq!((g.obj(willow).counters, g.obj(willow).stun), left, "{picks:?}");
        settle(&mut g);
        assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    }
}

#[test]
fn tekuthal_removes_the_kind_picked_from_each_permanent() {
    let mut g = game2();
    let tekuthal = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
    let elf = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].counters = 3;
    g.objects[elf.0 as usize].stun = 1;
    act(&mut g, Action::Activate(tekuthal, 0));
    act(&mut g, Action::Pick(elf));
    assert!(removing(&g, &[0, 2]), "{:?}", g.decision);
    act(&mut g, Action::Mode(2));
    assert_eq!((g.obj(elf).counters, g.obj(elf).stun), (3, 0));
    act(&mut g, Action::Pick(elf)); // one kind now: no more questions
    act(&mut g, Action::Pick(elf));
    assert_eq!(g.obj(elf).counters, 1);
    settle(&mut g);
    assert!(g.keywords(tekuthal).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn a_charge_counter_cost_offers_no_other_kind() {
    let mut g = game2();
    let pit = put(&mut g, 0, "Spawning Pit");
    g.objects[pit.0 as usize].kind_counters = 2;
    g.objects[pit.0 as usize].stun = 1;
    act(&mut g, Action::Activate(pit, 1));
    assert!(matches!(g.pending, Pending::Priority(0)), "{:?}", g.decision);
}
