//! Multiplayer phase 2, lane PA: each card in lane PA's script files (pg_d2, pg_t7, blc_c, pg_lp_p,
//! pg_lp_gu, pg_lp_j, pg_s13, pg_s16) whose text mentions opponents or players, at 4 seats: who is
//! hit, who chooses, who is asked.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 4-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with 5 of each basic land. Every priority stop is visible.
fn game4() -> Game {
    game_n(4)
}

fn game_n(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
    ];
    let cmd: Vec<Vec<usize>> = names[..n].iter().map(|c| vec![cid(c)]).collect();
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
}

/// Passes priority (answering nothing) until the stack is empty.
fn settle(g: &mut Game) {
    resolve_all(g, &[]);
}

/// Resolves the stack, answering each decision or target with the next of `answers`.
fn answer(g: &mut Game, answers: &[Action]) {
    resolve_all(g, answers);
}

/// Casts `card` from hand with `targets`, then resolves everything with `answers`.
fn cast(g: &mut Game, card: ObjId, targets: &[Target], answers: &[Action]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

/// Activates ability `n` of `src` with `targets`, then resolves everything with `answers`.
fn activate(g: &mut Game, src: ObjId, n: usize, targets: &[Target], answers: &[Action]) {
    act(g, Action::Activate(src, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    resolve_all(g, answers);
}

/// Kills `c` (a creature) as a destroy effect would.
fn kill(g: &mut Game, c: ObjId) {
    g.move_card(c, Zone::Graveyard);
}

/// Whether the pending decision is `ChooseOpponent` for `p`, offering exactly `offered`.
fn asked_opponent(g: &Game, p: usize, offered: &[usize]) -> bool {
    let mut got: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ChoosePlayer(q) => Some(q),
            _ => None,
        })
        .collect();
    got.sort_unstable();
    g.pending == Pending::Decide(p)
        && matches!(g.decision, Some(Decision::ChooseOpponent { .. }))
        && got == offered
}

#[test]
fn the_four_seat_table_loads() {
    let g = game4();
    assert_eq!(g.n_players(), 4);
    assert_eq!(life(&g), vec![40; 4]);
    assert_eq!(g.active, 0);
}

// ---------------------------------------------------------------------------------------------
// "Each opponent loses N life" (and gains): every opponent, never you.

/// Each card's trigger, made to happen: the card is on player 0's battlefield.
fn drain_each_opponent(name: &str, setup: impl Fn(&mut Game, ObjId), lost: i32) {
    let mut g = game4();
    let c = put(&mut g, 0, name);
    setup(&mut g, c);
    settle(&mut g);
    let l = life(&g);
    for q in 1..4 {
        assert_eq!(l[q], 40 - lost, "{name}: opponent {q} {l:?}");
    }
}

/// Passes priority until the stack is empty; each target or decision is answered by `f` (which
/// panics on what the test doesn't expect).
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

/// `run`, answering every target with `t` and every yes/no with yes.
fn settle_to(g: &mut Game, t: Target) {
    run(g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(t),
        _ if g.legal_actions().contains(&Action::Yes) => Action::Yes,
        _ => g.legal_actions()[0],
    });
}

/// Hero's Downfall (with three more Swamps for it) on `target`, then settles: any target toward
/// player 2, any yes/no with yes.
fn destroy(g: &mut Game, target: ObjId) {
    for _ in 0..3 {
        put(g, 0, "Swamp");
    }
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(target)));
    settle_to(g, Target::Player(2));
    assert_eq!(g.obj(target).zone, Zone::Graveyard);
}

/// Casts `name` from player 0's hand and settles toward player 2.
fn cast_settle(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    settle_to(g, Target::Player(2));
    c
}

fn opp_life_all(g: &Game, v: i32) -> bool {
    (1..g.n_players()).all(|q| g.players[q].life == v)
}

#[test]
fn creature_dies_each_opponent_loses() {
    // Poison-Tip Archer: another creature dies. Cruel Celebrant, Elas il-Kor: another creature you
    // control dies. Syr Konrad: another creature dies (1 damage). Every opponent, never you.
    for (name, gain) in [
        ("Poison-Tip Archer", 0),
        ("Cruel Celebrant", 1),
        ("Elas il-Kor, Sadistic Pilgrim", 0),
        ("Syr Konrad, the Grim", 0),
    ] {
        let mut g = game4();
        put(&mut g, 0, name);
        let lions = put(&mut g, 0, "Savannah Lions");
        destroy(&mut g, lions);
        assert!(opp_life_all(&g, 39), "{name}: {:?}", life(&g));
        assert_eq!(g.players[0].life, 40 + gain, "{name}");
    }
}

/// Makes `c` able to tap this turn (no summoning sickness).
fn ready(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].since_turn = 0;
}

/// A Treasure for player 0: Pitiless Plunderer sees a Savannah Lions die.
fn treasure(g: &mut Game) -> ObjId {
    let pp = put(g, 0, "Pitiless Plunderer");
    let lions = put(g, 0, "Savannah Lions");
    destroy(g, lions);
    let t = g
        .permanents(0)
        .find(|&x| g.is_token(x) && g.def_of(x).name == "Treasure")
        .expect("a Treasure");
    g.move_card(pp, Zone::Exile);
    t
}

#[test]
fn token_made_or_left_each_opponent_loses() {
    // Mirkwood Bats (create or sacrifice a token), Nadier's Nightblade (a token leaves): each
    // opponent loses 1.
    let mut g = game4();
    put(&mut g, 0, "Mirkwood Bats");
    put(&mut g, 0, "Nadier's Nightblade");
    let t = treasure(&mut g); // Bats: created
    assert!(opp_life_all(&g, 39), "{:?}", life(&g));
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(t, 0));
    g.manual_mana[0] = false;
    settle(&mut g);
    assert!(opp_life_all(&g, 37), "sacrificed and left: {:?}", life(&g));
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn spell_cast_each_opponent_drained() {
    // Witherbloom Apprentice (instant: 1 each, gain 1), Vivi Ornitier (noncreature: 1 damage each),
    // Y'shtola (noncreature mana value 3+: 2 damage each, gain 2), Psychosis Crawler (each card
    // drawn: 1 each).
    for (name, spell, lost, gained) in [
        ("Witherbloom Apprentice", "Dark Ritual", 1, 1),
        ("Vivi Ornitier", "Dark Ritual", 1, 0),
        ("Y'shtola, Night's Blessed", "Read the Bones", 2, 2 - 2),
        ("Psychosis Crawler", "Night's Whisper", 2, -2),
    ] {
        let mut g = game4();
        put(&mut g, 0, name);
        cast_settle(&mut g, spell);
        assert!(opp_life_all(&g, 40 - lost), "{name}: {:?}", life(&g));
        assert_eq!(g.players[0].life, 40 + gained, "{name}");
    }
}

#[test]
fn life_gained_each_opponent_loses() {
    // Starscape Cleric (1 each), Oloro (pay {1}: draw, 1 each), Vizkopa Guildmage's delayed
    // trigger (that much each), on Tamiyo's Safekeeping's 2 life.
    for (name, lost) in [
        ("Starscape Cleric", 1),
        ("Oloro, Ageless Ascetic", 1),
        ("Vizkopa Guildmage", 2),
    ] {
        let mut g = game4();
        let c = put(&mut g, 0, name);
        if name == "Vizkopa Guildmage" {
            activate(&mut g, c, 1, &[], &[]);
        }
        let s = hand(&mut g, 0, "Tamiyo's Safekeeping");
        act(&mut g, Action::Cast(s));
        act(&mut g, Action::Target(obj(c)));
        settle_to(&mut g, Target::Player(2));
        assert!(opp_life_all(&g, 40 - lost), "{name}: {:?}", life(&g));
    }
}

#[test]
fn entering_and_landfall_hit_each_opponent() {
    // Sabotender, Tannuk (landfall: 1 damage each), Altar of the Brood (another permanent: each
    // mills 1), Glaring Fleshraker (another colorless creature: 1 damage each).
    for name in ["Sabotender", "Tannuk, Memorial Ensign", "Altar of the Brood"] {
        let mut g = game4();
        put(&mut g, 0, name);
        let lib: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
        let f = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(f));
        settle(&mut g);
        if name == "Altar of the Brood" {
            for q in 1..4 {
                assert_eq!(g.players[q].library.len(), lib[q] - 1, "{name}: {q} mills");
            }
            assert_eq!(g.players[0].library.len(), lib[0]);
        } else {
            assert!(opp_life_all(&g, 39), "{name}: {:?}", life(&g));
            assert_eq!(g.players[0].life, 40);
        }
    }
    let mut g = game4();
    put(&mut g, 0, "Glaring Fleshraker");
    cast_settle(&mut g, "Ornithopter"); // and the Eldrazi Spawn it makes
    assert!(opp_life_all(&g, 38), "Fleshraker: {:?}", life(&g));
}

#[test]
fn activated_each_opponent_drains() {
    // Lobber Crew ({T}: 1 damage each opponent), Bontu ({1}{B}, sacrifice another: scry 1, each
    // opponent loses 1, you gain 1).
    let mut g = game4();
    let lc = put(&mut g, 0, "Lobber Crew");
    ready(&mut g, lc);
    activate(&mut g, lc, 0, &[], &[]);
    assert!(opp_life_all(&g, 39), "Lobber Crew: {:?}", life(&g));
    let mut g = game4();
    let b = put(&mut g, 0, "Bontu the Glorified");
    let lions = put(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::ActivateWith(b, 0, lions));
    run(&mut g, |g| g.legal_actions()[0]);
    assert!(opp_life_all(&g, 39), "Bontu: {:?}", life(&g));
    assert_eq!(g.players[0].life, 41);
}

/// Passes from player 0's first main phase to the end of the turn (no attacks).
fn to_end_of_turn(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    while g.turn == turn && g.step != Step::Cleanup {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn end_step_each_opponent_loses() {
    // Lunar Convocation (you gained life: 1 each), Warlock Class (a creature died: 1 each), Wound
    // Reflection (each opponent loses what they lost this turn).
    let mut g = game4();
    put(&mut g, 0, "Lunar Convocation");
    put(&mut g, 0, "Warlock Class");
    let lions = put(&mut g, 0, "Savannah Lions");
    let s = hand(&mut g, 0, "Tamiyo's Safekeeping");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(lions)));
    settle(&mut g);
    let lions2 = put(&mut g, 1, "Savannah Lions");
    destroy(&mut g, lions2);
    to_end_of_turn(&mut g, |g| g.legal_actions()[0]);
    assert!(opp_life_all(&g, 38), "{:?}", life(&g));
    let mut g = game4();
    put(&mut g, 0, "Wound Reflection");
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    to_end_of_turn(&mut g, |g| g.legal_actions()[0]);
    assert_eq!(
        life(&g),
        vec![40, 40, 34, 40],
        "only the player who lost life loses it again"
    );
}

#[test]
fn poison_each_opponent() {
    // Infectious Inquiry, Prologue to Phyresis, Phyresis Outbreak, Vraska's Fall: each opponent
    // gets a poison counter; Ichor Rats: each player.
    for name in ["Infectious Inquiry", "Prologue to Phyresis", "Phyresis Outbreak"] {
        let mut g = game4();
        cast_settle(&mut g, name);
        for q in 1..4 {
            assert_eq!(g.players[q].poison, 1, "{name}: {q}");
        }
        assert_eq!(g.players[0].poison, 0, "{name}");
    }
    let mut g = game4();
    cast_settle(&mut g, "Ichor Rats");
    assert_eq!(
        (0..4).map(|q| g.players[q].poison).collect::<Vec<_>>(),
        vec![1; 4]
    );
}

#[test]
fn vraskas_fall_each_opponent_chooses_in_turn() {
    let mut g = game4();
    let mine: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    let c = hand(&mut g, 0, "Vraska's Fall");
    act(&mut g, Action::Cast(c));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        let Pending::Decide(q) = g.pending else { panic!() };
        asked.push(q);
        g.legal_actions()[0]
    });
    let _ = asked;
    for (q, &l) in mine.iter().enumerate() {
        assert_eq!(g.obj(l).zone, Zone::Graveyard, "{}", q + 1);
        assert_eq!(g.players[q + 1].poison, 1);
    }
}

#[test]
fn infectious_bite_poisons_each_opponent() {
    let mut g = game4();
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 3, "Savannah Lions");
    let c = hand(&mut g, 0, "Infectious Bite");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    for q in 1..4 {
        assert_eq!(g.players[q].poison, 1);
    }
}

#[test]
fn mill_each_opponent() {
    // Maddening Cacophony: each opponent mills eight (kicked: half their library, rounded up).
    let mut g = game4();
    let lib: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    cast_settle(&mut g, "Maddening Cacophony");
    for q in 1..4 {
        assert_eq!(g.players[q].library.len(), lib[q] - 8);
    }
    assert_eq!(g.players[0].library.len(), lib[0]);
    let mut g = game4();
    let lib: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    let c = hand(&mut g, 0, "Maddening Cacophony");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    for q in 1..4 {
        assert_eq!(g.players[q].library.len(), lib[q] / 2, "{q}");
    }
}

// ---------------------------------------------------------------------------------------------
// Opponents acting, and combat, at 4 seats.

/// Passes priority until player `q` has it (same step), then casts `card` from their hand with
/// `targets`.
fn cast_by(g: &mut Game, q: usize, card: ObjId, targets: &[Target]) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
}

/// Player 0's turn 5 under multi_combat: declares `attacks` (creature, player) and finishes.
fn attack4(g: &mut Game, attacks: &[(ObjId, usize)]) {
    g.multi_combat = true;
    g.start_turn(5, 0);
    attack_now(g, attacks);
}

/// From the current turn's first main phase (or earlier): declares `attacks`.
fn attack_now(g: &mut Game, attacks: &[(ObjId, usize)]) {
    let p = g.active;
    while g.pending != Pending::DeclareAttackers(p) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    act(g, Action::FinishAttacks);
}

/// Passes to the active player's second main phase: no blocks, each target or decision answered
/// by `f`.
fn through_combat(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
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

#[test]
fn kambal_talion_and_sheoldred_hit_only_the_opponent_who_acted() {
    // Kambal: "that player loses 2 life"; Talion: "that player loses 2 life"; Sheoldred, the
    // Apocalypse: "they lose 2 life" (each card drawn).
    let mut g = game4();
    put(&mut g, 0, "Kambal, Consul of Allocation");
    let ritual = hand(&mut g, 2, "Dark Ritual");
    cast_by(&mut g, 2, ritual, &[]);
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40, 38, 40], "Kambal");

    let mut g = game4();
    let t = put(&mut g, 0, "Talion, the Kindly Lord");
    g.objects[t.0 as usize].chosen_number = Some(1);
    let ritual = hand(&mut g, 3, "Dark Ritual");
    cast_by(&mut g, 3, ritual, &[]);
    let n = g.players[0].hand.len();
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 38], "Talion");
    assert_eq!(g.players[0].hand.len(), n + 1);

    let mut g = game4();
    put(&mut g, 0, "Sheoldred, the Apocalypse");
    let w = hand(&mut g, 1, "Night's Whisper");
    let ritual = hand(&mut g, 1, "Dark Ritual");
    cast_by(&mut g, 1, ritual, &[]);
    settle(&mut g);
    let _ = w;
    let brainstorm = hand(&mut g, 1, "Brainstorm");
    cast_by(&mut g, 1, brainstorm, &[]);
    run(&mut g, first);
    assert_eq!(
        life(&g),
        vec![40, 34, 40, 40],
        "Sheoldred: three cards drawn by player 1"
    );
}

#[test]
fn bloodchief_ascension_drains_the_graveyards_owner() {
    let mut g = game4();
    let b = put(&mut g, 0, "Bloodchief Ascension");
    g.objects[b.0 as usize].quest = 3;
    let lions = put(&mut g, 2, "Savannah Lions");
    destroy(&mut g, lions);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn duskmantle_guildmage_drains_the_graveyards_owner() {
    let mut g = game4();
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
        put(&mut g, 0, "Island");
    }
    let dg = put(&mut g, 0, "Duskmantle Guildmage");
    activate(&mut g, dg, 0, &[], &[]);
    activate(&mut g, dg, 1, &[Target::Player(2)], &[]);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn kokusho_gains_what_each_opponent_lost() {
    let mut g = game4();
    let k = put(&mut g, 0, "Kokusho, the Evening Star");
    destroy(&mut g, k);
    assert_eq!(life(&g), vec![55, 35, 35, 35]);
}

#[test]
fn intellectual_offering_asks_each_opponent_choice() {
    let mut g = game4();
    let lions: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    for &l in &lions {
        g.objects[l.0 as usize].tapped = true;
    }
    let hands: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    let c = hand(&mut g, 0, "Intellectual Offering");
    act(&mut g, Action::Cast(c));
    let mut asked = 0;
    run(&mut g, |g| {
        assert!(asked_opponent(g, 0, &[1, 2, 3]), "{:?}", g.decision);
        asked += 1;
        Action::ChoosePlayer(if asked == 1 { 2 } else { 3 })
    });
    assert_eq!(asked, 2, "one choice for each \"choose an opponent\"");
    let now: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    assert_eq!(now, vec![hands[0] + 3, hands[1], hands[2] + 3, hands[3]]);
    let tapped: Vec<bool> = lions.iter().map(|&l| g.obj(l).tapped).collect();
    assert_eq!(tapped, vec![false, true, true, false]);
}

#[test]
fn charismatic_conqueror_token_is_yours_when_they_dont_tap() {
    let mut g = game4();
    put(&mut g, 0, "Charismatic Conqueror");
    g.start_turn(4, 2);
    while !(g.step == Step::Main1 && g.pending == Pending::Priority(2)) {
        act(&mut g, Action::PassPriority);
    }
    let o = hand(&mut g, 2, "Ornithopter");
    act(&mut g, Action::Cast(o));
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(2), "the creature's controller chooses");
        Action::No
    });
    assert_eq!(tokens(&g, 0, "Vampire"), 1, "you create it");
    assert!(!g.obj(o).tapped);
}

#[test]
fn archaeomancers_map_compares_lands_with_that_player() {
    let mut g = game4();
    put(&mut g, 0, "Archaeomancer's Map");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains"); // 27 lands
    for _ in 0..5 {
        put(&mut g, 2, "Plains"); // 30
    }
    hand(&mut g, 0, "Forest");
    let l = hand(&mut g, 1, "Forest");
    g.move_card(l, Zone::Battlefield); // player 1: 26
    let mut asked = 0;
    settle_to_count(&mut g, &mut asked);
    assert_eq!(asked, 0, "player 1 doesn't control more lands than you");
    let l = hand(&mut g, 2, "Forest");
    g.move_card(l, Zone::Battlefield);
    settle_to_count(&mut g, &mut asked);
    assert_eq!(asked, 1, "player 2 does");
}

/// Settles, answering each decision with its first answer and counting them.
fn settle_to_count(g: &mut Game, n: &mut usize) {
    run(g, |g| {
        *n += 1;
        yes_or_first(g)
    });
}

fn attacking(g: &Game, q: usize, name: &str) -> usize {
    let c = g.combat.as_ref().expect("in combat");
    c.attacked
        .iter()
        .filter(|e| e.1 == q && g.def_of(e.0).name == name)
        .count()
}

/// Resolves the declare-attackers triggers (answering with `f`), staying in that step.
fn attack_triggers(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    run(g, f);
}

#[test]
fn adeline_makes_a_human_attacking_each_opponent() {
    let mut g = game4();
    let a = put(&mut g, 0, "Adeline, Resplendent Cathar");
    attack4(&mut g, &[(a, 1)]);
    attack_triggers(&mut g, first);
    for q in 1..4 {
        assert_eq!(attacking(&g, q, "Human"), 1, "a Human attacks {q}");
    }
    assert_eq!(tokens(&g, 0, "Human"), 3);
}

#[test]
fn attack_a_player_triggers_once_for_each_player_attacked() {
    // Horizon Explorer: a Lander for each player attacked; Soaring Lightbringer: a Glimmer
    // attacking each of them.
    let mut g = game4();
    put(&mut g, 0, "Horizon Explorer");
    put(&mut g, 0, "Soaring Lightbringer");
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 0, "Savannah Lions");
    let c = put(&mut g, 0, "Savannah Lions");
    attack4(&mut g, &[(a, 1), (b, 3), (c, 3)]);
    attack_triggers(&mut g, first);
    assert_eq!(tokens(&g, 0, "Lander"), 2, "players 1 and 3 attacked");
    assert_eq!(attacking(&g, 1, "Glimmer"), 1);
    assert_eq!(attacking(&g, 3, "Glimmer"), 1);
    assert_eq!(attacking(&g, 2, "Glimmer"), 0);
}

#[test]
fn helm_of_the_ghastlord_makes_the_damaged_player_discard() {
    let mut g = game4();
    let c = put(&mut g, 0, "Vampire Nighthawk");
    let h = put(&mut g, 0, "Helm of the Ghastlord");
    let zcc = g.obj(c).zcc;
    g.objects[h.0 as usize].attached_to = Some((c, zcc));
    let hands: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    attack4(&mut g, &[(c, 2)]);
    through_combat(&mut g, first);
    let now: Vec<usize> = (1..4).map(|q| g.players[q].hand.len()).collect();
    assert_eq!(now, vec![hands[1], hands[2] - 1, hands[3]]);
}

#[test]
fn it_that_betrays_annihilator_hits_the_defending_player() {
    let mut g = game4();
    let c = put(&mut g, 0, "It That Betrays");
    let perms: Vec<usize> = (0..4).map(|q| g.permanents(q).count()).collect();
    attack4(&mut g, &[(c, 3)]);
    attack_triggers(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(3), "the defending player sacrifices");
        first(g)
    });
    let now: Vec<usize> = (1..4).map(|q| g.permanents(q).count()).collect();
    assert_eq!(now, vec![perms[1], perms[2], perms[3] - 2]);
}

#[test]
fn marisi_goads_only_the_damaged_players_creatures() {
    let mut g = game4();
    let m = put(&mut g, 0, "Marisi, Breaker of the Coil");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    for &t in &theirs {
        g.objects[t.0 as usize].tapped = true; // no blocks
    }
    attack4(&mut g, &[(m, 2)]);
    through_combat(&mut g, first);
    let goaded: Vec<bool> = theirs.iter().map(|&t| g.is_goaded(t)).collect();
    assert_eq!(goaded, vec![false, true, false]);
}

#[test]
fn norns_decree_poisons_the_attacking_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Norn's Decree");
    let c = put(&mut g, 2, "Savannah Lions");
    g.multi_combat = true;
    g.start_turn(4, 2);
    attack_now(&mut g, &[(c, 0)]);
    through_combat(&mut g, first);
    let poison: Vec<i32> = (0..4).map(|q| g.players[q].poison).collect();
    assert_eq!(poison, vec![0, 0, 1, 0]);
}

#[test]
fn norns_decree_attacking_player_draws_if_an_attacked_player_is_poisoned() {
    let mut g = game4();
    put(&mut g, 0, "Norn's Decree");
    g.players[3].poison = 1;
    let c = put(&mut g, 2, "Savannah Lions");
    g.multi_combat = true;
    g.start_turn(4, 2);
    let n = g.players[2].hand.len() + 1; // and the draw step
    attack_now(&mut g, &[(c, 3)]);
    attack_triggers(&mut g, first);
    assert_eq!(g.players[2].hand.len(), n + 1, "the attacking player draws");
}

#[test]
fn contaminant_grafter_proliferates_once_for_one_or_more_players() {
    let mut g = game4();
    let gr = put(&mut g, 0, "Contaminant Grafter");
    let b = put(&mut g, 0, "Savannah Lions");
    g.players[1].poison = 1;
    attack4(&mut g, &[(gr, 1), (b, 2)]);
    let mut asked = 0;
    through_combat(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            asked += 1;
        }
        g.legal_actions()[g.legal_actions().len() - 1]
    });
    assert_eq!(asked, 1, "one trigger for both players hit");
}

#[test]
fn kediss_deals_the_commanders_damage_to_each_other_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Kediss, Emberclaw Familiar");
    let c = put(&mut g, 0, "Savannah Lions");
    g.commanders[0] = Some(c);
    attack4(&mut g, &[(c, 1)]);
    through_combat(&mut g, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    // A creature that isn't a commander: nothing more.
    let mut g = game4();
    put(&mut g, 0, "Kediss, Emberclaw Familiar");
    let c = put(&mut g, 0, "Savannah Lions");
    attack4(&mut g, &[(c, 1)]);
    through_combat(&mut g, first);
    assert_eq!(life(&g), vec![40, 38, 40, 40]);
}

#[test]
fn saskia_chooses_a_player_and_redirects_to_them() {
    let mut g = game4();
    let s = hand(&mut g, 0, "Saskia the Unyielding");
    act(&mut g, Action::Cast(s));
    let mut asked = false;
    run(&mut g, |g| {
        assert!(
            matches!(g.decision, Some(Decision::ChoosePlayer { .. })),
            "{:?}",
            g.decision
        );
        let mut offered: Vec<Action> = g.legal_actions();
        offered.sort_by_key(|a| format!("{a:?}"));
        assert_eq!(offered.len(), 4, "any player, you included");
        asked = true;
        Action::ChoosePlayer(3)
    });
    assert!(asked);
    let c = put(&mut g, 0, "Savannah Lions");
    attack4(&mut g, &[(c, 1)]);
    through_combat(&mut g, first);
    assert_eq!(
        life(&g),
        vec![40, 38, 40, 38],
        "the Lions' 2 to the chosen player too"
    );
}

#[test]
fn angel_of_destiny_each_player_it_attacked_loses() {
    let mut g = game4();
    let a = put(&mut g, 0, "Angel of Destiny");
    g.players[0].life = 60;
    attack4(&mut g, &[(a, 2)]);
    through_combat(&mut g, first);
    // Double strike: 2 and 2, each gained back by player 2 and gained by you.
    assert_eq!(life(&g), vec![64, 40, 40, 40], "you and that player each gain");
    to_end_of_turn(&mut g, first);
    assert!(g.has_left(2), "the player it attacked lost");
    assert!(!g.has_left(1) && !g.has_left(3));
}
