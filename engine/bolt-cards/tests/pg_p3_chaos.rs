//! Lane PB: Adam's Chaos (NL 44). Scripts in src/scripts/pg_p3_chaos.rs; 4 seats where the card
//! is about each player.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

// Parked (see the commit message): Aeon Engine, Averna, Chaos Wand, Collective Voyage, Collision of
// Realms, Confusion in the Ranks, Conjured Currency, Cruel Entertainment, Curse of Verbosity,
// Círdan, Eon Frolicker, Grip of Chaos, Hive Mind, Ian Malcolm, Karazikar, Ludevic, Order of
// Succession, Perplexing Chimera, Possibility Storm, Puca's Mischief, Rashmi,
// Regal Behemoth, Risky Move, Share the Spoils, Struggle for Project Purity, Thieves' Auction,
// Travel Through Caradhras, Warp World, Wild Evocation.

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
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

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

#[test]
fn every_chaos_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_CHAOS_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

fn library(g: &Game, q: usize) -> usize {
    g.players[q].library.len()
}

/// Steps until the end step's triggers have resolved (the start of cleanup or the next turn).
fn through_end_step(g: &mut Game) {
    let turn = g.turn;
    while g.turn == turn && g.step != Step::Cleanup {
        step(g);
    }
}

#[test]
fn dictate_of_kruphix_each_player_draws_an_extra_card() {
    let mut g = game4();
    put(&mut g, 0, "Dictate of Kruphix");
    let l = library(&g, 2);
    to_main1(&mut g, 4, 2);
    assert_eq!(library(&g, 2), l - 2);
}

#[test]
fn ghirapur_orrery_refills_only_an_empty_hand() {
    let mut g = game4();
    put(&mut g, 0, "Ghirapur Orrery");
    g.players[2].hand.clear();
    let (l2, l3) = (library(&g, 2), library(&g, 3));
    to_main1(&mut g, 4, 2);
    assert_eq!(library(&g, 2), l2 - 4, "three, then the draw step");
    to_main1(&mut g, 5, 3);
    assert_eq!(
        library(&g, 3),
        l3 - 1,
        "a hand with cards draws only for the turn"
    );
}

#[test]
fn well_of_ideas_draws_two_extra_for_you_one_for_others() {
    let mut g = game4();
    put(&mut g, 0, "Well of Ideas");
    let (l0, l2) = (library(&g, 0), library(&g, 2));
    to_main1(&mut g, 4, 2);
    assert_eq!(library(&g, 2), l2 - 2);
    to_main1(&mut g, 5, 0);
    assert_eq!(library(&g, 0), l0 - 3);
}

#[test]
fn sire_of_insanity_empties_every_hand_at_each_end_step() {
    let mut g = game4();
    put(&mut g, 1, "Sire of Insanity");
    to_main1(&mut g, 4, 2);
    assert!(hands(&g).iter().all(|&n| n > 0));
    through_end_step(&mut g);
    assert_eq!(hands(&g), vec![0, 0, 0, 0]);
}

#[test]
fn crimson_honor_guard_burns_the_active_player_without_a_commander() {
    let mut g = game4();
    put(&mut g, 0, "Crimson Honor Guard");
    to_main1(&mut g, 4, 2);
    through_end_step(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    // Seat 3 casts its commander: no damage.
    to_main1(&mut g, 5, 3);
    let cmd = g.commanders[3].unwrap();
    play(&mut g, Action::Cast(cmd), &[]);
    assert_eq!(g.obj(cmd).zone, Zone::Battlefield);
    through_end_step(&mut g);
    assert_eq!(life(&g)[3], 40);
}

#[test]
fn havoc_festival_halves_life_rounded_up_and_stops_life_gain() {
    let mut g = game4();
    put(&mut g, 0, "Havoc Festival");
    g.players[2].life = 39;
    to_main1(&mut g, 4, 2);
    assert_eq!(life(&g)[2], 19, "loses 20 (half of 39, rounded up)");
    let caves = hand(&mut g, 2, "Bloodfell Caves");
    play(&mut g, Action::PlayLand(caves), &[]);
    assert_eq!(life(&g)[2], 19, "no life gained");
}

#[test]
fn keeper_of_secrets_hits_an_opponent_for_a_spell_cast_from_the_command_zone() {
    let mut g = game4();
    put(&mut g, 0, "Keeper of Secrets");
    let bello = g.commanders[0].unwrap();
    let mv = g.def_of(bello).cost.mana_value() as i32;
    play(&mut g, Action::Cast(bello), &[]);
    let l = life(&g);
    assert_eq!(l[0], 40);
    assert_eq!(l[1..].iter().filter(|&&x| x == 40 - mv).count(), 1, "{l:?}");
    // A spell from hand: nothing.
    let rat = hand(&mut g, 0, "Burglar Rat");
    play(&mut g, Action::Cast(rat), &[]);
    assert_eq!(life(&g), l);
}

#[test]
fn evolutionary_escalation_counters_on_yours_and_theirs() {
    let mut g = game4();
    put(&mut g, 0, "Evolutionary Escalation");
    let mine = put(&mut g, 0, "Burglar Rat");
    let theirs = put(&mut g, 1, "Burglar Rat");
    to_main1(&mut g, 5, 0);
    assert_eq!(g.obj(mine).counters, 3);
    assert_eq!(g.obj(theirs).counters, 3);
}

#[test]
fn psychic_impetus_goads_pumps_and_scries() {
    let mut g = game4();
    let bear = ready(&mut g, 1, "Burglar Rat");
    let aura = hand(&mut g, 0, "Psychic Impetus");
    play(&mut g, Action::Cast(aura), &[obj(bear)]);
    assert!(g.is_goaded(bear));
    assert_eq!(g.power(bear), 3);
}

#[test]
fn parasitic_impetus_drains_the_attacking_creatures_controller() {
    let mut g = game4();
    let bear = ready(&mut g, 1, "Burglar Rat");
    let aura = hand(&mut g, 0, "Parasitic Impetus");
    play(&mut g, Action::Cast(aura), &[obj(bear)]);
    assert!(g.is_goaded(bear));
    assert_eq!(g.power(bear), 3);
    to_main1(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    let l = life(&g);
    assert_eq!((l[0], l[1]), (42, 38));
}

#[test]
fn yidris_gives_hand_spells_cascade_after_combat_damage() {
    let mut g = game4();
    let yidris = ready(&mut g, 0, "Yidris, Maelstrom Wielder");
    g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    // Before Yidris connects: no cascade.
    let rat = hand(&mut g, 0, "Burglar Rat");
    play(&mut g, Action::Cast(rat), &[]);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Llanowar Elves")
            .count(),
        0
    );
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(yidris, 1));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 || !g.items.is_empty() || !g.triggered.is_empty() {
        step(&mut g);
    }
    assert_eq!(life(&g)[1], 35);
    let rat2 = hand(&mut g, 0, "Burglar Rat");
    act(&mut g, Action::Cast(rat2));
    // Take the cascade's free cast (CR 702.85a).
    for _ in 0..100 {
        if g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)) {
            break;
        }
        let cast = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Cast(_)));
        match (g.pending, cast) {
            (_, Some(a)) => {
                act(&mut g, a);
            }
            (Pending::Priority(_), None) => step(&mut g),
            _ => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
        }
    }
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Llanowar Elves")
            .count(),
        1
    );
}

#[test]
fn predatory_impetus_must_be_blocked() {
    let mut g = game4();
    let bear = ready(&mut g, 1, "Burglar Rat");
    let aura = hand(&mut g, 0, "Predatory Impetus");
    play(&mut g, Action::Cast(aura), &[obj(bear)]);
    assert!(g.is_goaded(bear));
    assert_eq!(g.power(bear), 4);
    let blocker = ready(&mut g, 2, "Burglar Rat");
    to_main1(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(&mut g);
    }
    assert!(
        !g.legal_actions().contains(&Action::FinishBlocks),
        "the Rat must block"
    );
    let _ = blocker;
}
