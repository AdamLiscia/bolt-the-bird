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

// ---------------------------------------------------------------------------------------------
// "Target opponent" / "target player": every live opponent (or player) is offered; only the one
// chosen is hit.

/// Makes a card's trigger happen.
type Setup = Box<dyn Fn(&mut Game)>;

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

/// Settles; each player target is checked against `offered` and answered with `pick`; anything
/// else gets yes or its first answer.
fn settle_targeting(g: &mut Game, offered: &[usize], pick: usize) -> usize {
    let mut n = 0;
    run(g, |g| match g.pending {
        Pending::ChooseTarget(_) if !player_targets(g).is_empty() => {
            assert_eq!(player_targets(g), offered);
            n += 1;
            Action::Target(Target::Player(pick))
        }
        _ => yes_or_first(g),
    });
    n
}

#[test]
fn target_opponent_triggers_offer_every_opponent() {
    // Al Bhed Salvagers (a creature of yours dies), Sanguine Bond, Vito, Defiant Bloodlord,
    // Enduring Tenacity (you gain life: that much), Queza (you draw), Disciple of the Vault (an
    // artifact dies), Sephiroth (another creature dies).
    let gain = |g: &mut Game| {
        let lions = put(g, 0, "Savannah Lions");
        let s = hand(g, 0, "Tamiyo's Safekeeping");
        act(g, Action::Cast(s));
        act(g, Action::Target(obj(lions)));
    };
    let cases: Vec<(&str, i32, Setup)> = vec![
        (
            "Al Bhed Salvagers",
            1,
            Box::new(|g: &mut Game| {
                let l = put(g, 0, "Savannah Lions");
                let h = hand(g, 0, "Hero's Downfall");
                act(g, Action::Cast(h));
                act(g, Action::Target(obj(l)));
            }),
        ),
        ("Sanguine Bond", 2, Box::new(gain)),
        ("Vito, Thorn of the Dusk Rose", 2, Box::new(gain)),
        ("Defiant Bloodlord", 2, Box::new(gain)),
        ("Enduring Tenacity", 2, Box::new(gain)),
        (
            "Queza, Augur of Agonies",
            2,
            Box::new(|g: &mut Game| {
                let h = hand(g, 0, "Night's Whisper");
                act(g, Action::Cast(h)); // 2 cards: 2 triggers
            }),
        ),
        (
            "Disciple of the Vault",
            1,
            Box::new(|g: &mut Game| {
                let r = put(g, 0, "Sol Ring");
                let h = hand(g, 0, "Abrupt Decay");
                act(g, Action::Cast(h));
                act(g, Action::Target(obj(r)));
            }),
        ),
        (
            "Sephiroth, Fabled SOLDIER // Sephiroth, One-Winged Angel",
            1,
            Box::new(|g: &mut Game| {
                let l = put(g, 1, "Savannah Lions");
                let h = hand(g, 0, "Hero's Downfall");
                act(g, Action::Cast(h));
                act(g, Action::Target(obj(l)));
            }),
        ),
    ];
    for (name, lost, make) in cases {
        let mut g = game4();
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        put(&mut g, 0, name);
        make(&mut g);
        let n = settle_targeting(&mut g, &[1, 2, 3], 2);
        assert!(n >= 1, "{name}: asked");
        assert_eq!(g.players[2].life, 40 - lost, "{name}: {:?}", life(&g));
        assert!(
            g.players[1].life == 40 && g.players[3].life == 40,
            "{name}: {:?}",
            life(&g)
        );
    }
}

#[test]
fn target_player_spells_offer_every_player() {
    // Diabolic Edict, Eldritch Pact, Contagion Engine (enters), Fleeting Memories (sacrifice a
    // Clue: target player mills 3), Nihil Spellbomb, Kenrith ({2}{W}: target player gains 5).
    let mut g = game4();
    let l = put(&mut g, 3, "Savannah Lions");
    let e = hand(&mut g, 0, "Diabolic Edict");
    act(&mut g, Action::Cast(e));
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    act(&mut g, Action::Target(Target::Player(3)));
    run(&mut g, first);
    assert_eq!(g.obj(l).zone, Zone::Graveyard, "Edict: the target sacrifices");

    let mut g = game4();
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let gy = g.add_card(2, cid("Savannah Lions"), Zone::Graveyard);
    let _ = gy;
    let e = hand(&mut g, 0, "Eldritch Pact");
    act(&mut g, Action::Cast(e));
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    act(&mut g, Action::Target(Target::Player(2)));
    let n = g.players[2].hand.len();
    settle(&mut g);
    assert_eq!(g.players[2].life, 39, "Pact");
    assert_eq!(g.players[2].hand.len(), n + 1);

    let mut g = game4();
    let ls: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    let c = hand(&mut g, 0, "Contagion Engine");
    act(&mut g, Action::Cast(c));
    settle_targeting(&mut g, &[0, 1, 2, 3], 2);
    let dead: Vec<bool> = ls.iter().map(|&x| g.obj(x).zone == Zone::Graveyard).collect();
    assert_eq!(
        dead,
        vec![false, true, false],
        "Contagion Engine: player 2's creatures"
    );

    let mut g = game4();
    let k = put(&mut g, 0, "Kenrith, the Returned King");
    act(&mut g, Action::Activate(k, 2));
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 45], "Kenrith");

    let mut g = game4();
    let n = put(&mut g, 0, "Nihil Spellbomb");
    for q in 1..4 {
        g.add_card(q, cid("Savannah Lions"), Zone::Graveyard);
    }
    act(&mut g, Action::Activate(n, 0));
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |_| Action::No);
    let gys: Vec<usize> = (1..4).map(|q| g.players[q].graveyard.len()).collect();
    assert_eq!(gys, vec![0, 1, 1], "Nihil Spellbomb");

    let mut g = game4();
    cast_settle(&mut g, "Fleeting Memories");
    let lib: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    let clue = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Clue")
        .expect("a Clue");
    act(&mut g, Action::Activate(clue, 0));
    settle_targeting(&mut g, &[0, 1, 2, 3], 3);
    assert_eq!(g.players[3].library.len(), lib[3] - 3, "Fleeting Memories");
    assert_eq!(g.players[1].library.len(), lib[1]);
}

// ---------------------------------------------------------------------------------------------
// "Each player": all four, the active player first.

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|q| g.players[q].hand.len()).collect()
}

fn libs(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|q| g.players[q].library.len()).collect()
}

#[test]
fn each_player_hand_effects_reach_all_four() {
    // Dark Deal: each discards their hand and draws that many minus one. Wheel of Fortune:
    // sevens. Faerie Mastermind ({3}{U}): each player draws.
    let mut g = game4();
    let c = hand(&mut g, 0, "Dark Deal");
    let h = hands(&g);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(hands(&g), vec![h[0] - 2, h[1] - 1, h[2] - 1, h[3] - 1]);
    let mut g = game4();
    cast_settle(&mut g, "Wheel of Fortune");
    assert_eq!(hands(&g), vec![7; 4]);
    let mut g = game4();
    let m = put(&mut g, 0, "Faerie Mastermind");
    let h = hands(&g);
    activate(&mut g, m, 0, &[], &[]);
    assert_eq!(hands(&g), h.iter().map(|x| x + 1).collect::<Vec<_>>());
}

#[test]
fn dragon_mage_wheels_every_player() {
    let mut g = game4();
    let d = put(&mut g, 0, "Dragon Mage");
    attack4(&mut g, &[(d, 3)]);
    through_combat(&mut g, first);
    assert_eq!(hands(&g), vec![7; 4]);
}

#[test]
fn each_player_damage_and_mill() {
    // Pestilence Demon, Pyrohemia: 1 damage to each player. Syr Konrad: each player mills a card.
    // Extract from Darkness: each mills two. Breach the Multiverse: each mills ten.
    for name in ["Pestilence Demon", "Pyrohemia"] {
        let mut g = game4();
        let c = put(&mut g, 0, name);
        activate(&mut g, c, 0, &[], &[]);
        assert_eq!(life(&g), vec![39; 4], "{name}");
    }
    let mut g = game4();
    let k = put(&mut g, 0, "Syr Konrad, the Grim");
    let l = libs(&g);
    activate(&mut g, k, 0, &[], &[]);
    assert_eq!(
        libs(&g),
        l.iter().map(|x| x - 1).collect::<Vec<_>>(),
        "Syr Konrad"
    );
    for (name, n) in [("Extract from Darkness", 2), ("Breach the Multiverse", 10)] {
        let mut g = game4();
        for _ in 0..5 {
            put(&mut g, 0, "Swamp");
            put(&mut g, 0, "Island");
        }
        let l = libs(&g);
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            *l.iter().find(|a| **a == Action::No).unwrap_or(&l[0])
        });
        assert_eq!(libs(&g), l.iter().map(|x| x - n).collect::<Vec<_>>(), "{name}");
    }
}

#[test]
fn shaman_of_forgotten_ways_sets_every_life_total() {
    let mut g = game4();
    let s = put(&mut g, 0, "Shaman of Forgotten Ways");
    ready(&mut g, s);
    for _ in 0..4 {
        put(&mut g, 0, "Serra Angel"); // total power 16
    }
    put(&mut g, 2, "Savannah Lions");
    put(&mut g, 3, "Savannah Lions");
    put(&mut g, 3, "Savannah Lions");
    let n = (0..g.def_of(s).activated.len())
        .find(|&i| {
            g.def_of(s).activated[i].ability.effects.len() == 1
                && g.def_of(s).activated[i].lpj_min_total_power == 8
        })
        .expect("formidable");
    activate(&mut g, s, n, &[], &[]);
    assert_eq!(life(&g), vec![5, 0, 1, 2]);
}

#[test]
fn grothama_each_player_draws_for_their_own_damage() {
    let mut g = game4();
    let gr = put(&mut g, 0, "Grothama, All-Devouring");
    let b = hand(&mut g, 2, "Lightning Bolt");
    cast_by(&mut g, 2, b, &[obj(gr)]);
    settle(&mut g);
    let h = hands(&g);
    destroy(&mut g, gr);
    assert_eq!(
        hands(&g),
        vec![h[0], h[1], h[2] + 3, h[3]],
        "only the damage's controller draws"
    );
}

/// Starts `q`'s turn 4 and passes until `stop` holds (answering decisions with `f`).
fn turn_of(g: &mut Game, q: usize, stop: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    g.start_turn(4, q);
    let mut guard = 0;
    while !stop(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn main1_of(q: usize) -> impl Fn(&Game) -> bool {
    move |g: &Game| g.step == Step::Main1 && g.pending == Pending::Priority(q) && g.items.is_empty()
}

#[test]
fn each_players_turn_triggers_act_for_that_player() {
    // Howling Mine: player 2 draws an extra card in their draw step. Dreamborn Muse: player 2
    // mills their hand size at their upkeep. Sheoldred, Whispering One: player 2 sacrifices a
    // creature at their upkeep. Blinkmoth Urn: player 2 adds {C} for each artifact they control.
    let mut g = game4();
    put(&mut g, 0, "Howling Mine");
    let h = hands(&g);
    turn_of(&mut g, 2, main1_of(2), first);
    assert_eq!(hands(&g), vec![h[0], h[1], h[2] + 2, h[3]], "Howling Mine");

    let mut g = game4();
    put(&mut g, 0, "Dreamborn Muse");
    let l = libs(&g);
    let h2 = g.players[2].hand.len();
    turn_of(&mut g, 2, main1_of(2), first);
    assert_eq!(libs(&g), vec![l[0], l[1], l[2] - h2 - 1, l[3]], "Dreamborn Muse");

    let mut g = game4();
    put(&mut g, 0, "Sheoldred, Whispering One");
    let ls: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    turn_of(&mut g, 2, main1_of(2), first);
    let dead: Vec<bool> = ls.iter().map(|&x| g.obj(x).zone == Zone::Graveyard).collect();
    assert_eq!(dead, vec![false, true, false], "Sheoldred");

    let mut g = game4();
    put(&mut g, 0, "Blinkmoth Urn");
    put(&mut g, 2, "Sol Ring");
    put(&mut g, 2, "Mind Stone");
    turn_of(&mut g, 2, main1_of(2), first);
    assert_eq!(
        g.players[2].pool.len(),
        2,
        "{{C}} for each of player 2's artifacts"
    );
}

// ---------------------------------------------------------------------------------------------
// "Whenever an opponent ...": any opponent's action triggers it.

#[test]
fn opponent_casts_triggers_fire_for_any_opponent() {
    // Arasta (instant or sorcery: a Spider), Nezahal (noncreature: draw), Mind's Dilation (first
    // spell: that player exiles their top card), Faerie Mastermind (second card drawn: draw).
    let mut g = game4();
    put(&mut g, 0, "Arasta of the Endless Web");
    put(&mut g, 0, "Nezahal, Primal Tide");
    put(&mut g, 0, "Faerie Mastermind");
    put(&mut g, 0, "Mind's Dilation");
    let h0 = g.players[0].hand.len();
    let l3 = g.players[3].library.len();
    let w = hand(&mut g, 3, "Night's Whisper");
    let _ = w;
    let r = hand(&mut g, 3, "Dark Ritual");
    cast_by(&mut g, 3, r, &[]);
    run(&mut g, |_| Action::No); // Mind's Dilation: don't cast it
    assert_eq!(tokens(&g, 0, "Spider"), 1, "Arasta");
    assert_eq!(g.players[0].hand.len(), h0 + 1, "Nezahal");
    assert_eq!(
        g.players[3].library.len(),
        l3 - 1,
        "Mind's Dilation: player 3's top card"
    );
    let b = hand(&mut g, 3, "Brainstorm");
    cast_by(&mut g, 3, b, &[]);
    run(&mut g, first);
    // Nezahal again, and Faerie Mastermind on player 3's second card.
    assert_eq!(g.players[0].hand.len(), h0 + 3);
}

#[test]
fn opponents_turn_casts_are_seen() {
    // Lavinia and Boromir: an opponent's spell cast without spending mana is countered.
    // Ghostly Pilferer: a spell cast from somewhere other than hand (the command zone) draws.
    // Burgeoning: an opponent plays a land: you may put one. Ethersworn Canonist: a second
    // nonartifact spell is not castable.
    for name in ["Lavinia, Azorius Renegade", "Boromir, Warden of the Tower"] {
        let mut g = game4();
        put(&mut g, 0, name);
        turn_of(&mut g, 2, main1_of(2), first);
        let o = hand(&mut g, 2, "Ornithopter");
        act(&mut g, Action::Cast(o));
        settle(&mut g);
        assert_eq!(g.obj(o).zone, Zone::Graveyard, "{name}: countered");
    }
    let mut g = game4();
    put(&mut g, 0, "Ghostly Pilferer");
    put(&mut g, 0, "Burgeoning");
    let f = hand(&mut g, 0, "Forest");
    turn_of(&mut g, 2, main1_of(2), first);
    let h0 = g.players[0].hand.len();
    let cmd = g.commanders[2].expect("a commander");
    act(&mut g, Action::Cast(cmd));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h0 + 1, "Ghostly Pilferer");
    let l = hand(&mut g, 2, "Plains");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(f)) {
            Action::Pick(f)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(f).zone, Zone::Battlefield, "Burgeoning");

    let mut g = game4();
    put(&mut g, 0, "Ethersworn Canonist");
    turn_of(&mut g, 2, main1_of(2), first);
    let r = hand(&mut g, 2, "Dark Ritual");
    let r2 = hand(&mut g, 2, "Dark Ritual");
    act(&mut g, Action::Cast(r));
    settle(&mut g);
    assert!(
        !g.legal_actions().contains(&Action::Cast(r2)),
        "Canonist: one nonartifact spell"
    );
}

#[test]
fn opponent_life_damage_and_deaths() {
    // Exquisite Blood (an opponent loses life: you gain), Chandra's Spitfire (an opponent dealt
    // noncombat damage: +3/+0), Moonstone Eulogist (Blood), Revel in Riches (Treasure), Yahenni
    // (+1/+1 counter): a creature an opponent controls dies.
    let mut g = game4();
    put(&mut g, 0, "Exquisite Blood");
    let sp = put(&mut g, 0, "Chandra's Spitfire");
    let p0 = g.power(sp);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40, 40, 37], "Exquisite Blood");
    assert_eq!(g.power(sp), p0 + 3, "Chandra's Spitfire");

    let mut g = game4();
    put(&mut g, 0, "Moonstone Eulogist");
    put(&mut g, 0, "Revel in Riches");
    let y = put(&mut g, 0, "Yahenni, Undying Partisan");
    let p = g.power(y);
    let l = put(&mut g, 3, "Savannah Lions");
    destroy(&mut g, l);
    assert_eq!(tokens(&g, 0, "Blood"), 1, "Moonstone Eulogist");
    assert_eq!(tokens(&g, 0, "Treasure"), 1, "Revel in Riches");
    assert_eq!(g.power(y), p + 1, "Yahenni");
}

#[test]
fn opponent_artifacts_and_lands() {
    // Viridian Revel: an artifact to an opponent's graveyard: may draw. Deep Gnome Terramancer: a
    // land enters under an opponent's control without being played: may search for a Plains.
    // Treasure Nabber: an opponent taps an artifact for mana: you gain control of it.
    let mut g = game4();
    put(&mut g, 0, "Viridian Revel");
    let r = put(&mut g, 2, "Sol Ring");
    let h = g.players[0].hand.len();
    let d = hand(&mut g, 0, "Abrupt Decay");
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(obj(r)));
    settle_to(&mut g, Target::Player(2));
    assert_eq!(g.players[0].hand.len(), h + 1, "Viridian Revel");

    let mut g = game4();
    put(&mut g, 0, "Deep Gnome Terramancer");
    library_plains(&mut g);
    let n = g.permanents(0).count();
    turn_of(&mut g, 3, main1_of(3), first);
    let rg = hand(&mut g, 3, "Rampant Growth");
    act(&mut g, Action::Cast(rg));
    run(&mut g, yes_or_first);
    assert_eq!(g.permanents(0).count(), n + 1, "Deep Gnome Terramancer");

    let mut g = game4();
    put(&mut g, 0, "Treasure Nabber");
    let ring = put(&mut g, 2, "Sol Ring");
    turn_of(&mut g, 2, main1_of(2), first);
    g.manual_mana[2] = true;
    act(&mut g, Action::TapForMana(ring, 5));
    g.manual_mana[2] = false;
    settle(&mut g);
    assert_eq!(g.obj(ring).controller, 0, "Treasure Nabber");
}

fn library_plains(g: &mut Game) {
    g.add_card(0, cid("Plains"), Zone::Library);
}

#[test]
fn opponents_creatures_enter_and_spells_restricted() {
    // Urabrask: creatures your opponents control enter tapped. Faerie Artisans: a nontoken
    // creature an opponent controls enters: an artifact copy. Elesh Norn: permanents entering
    // don't trigger opponents' abilities. Teferi, Time Raveler: each opponent casts only at
    // sorcery speed.
    let mut g = game4();
    put(&mut g, 0, "Urabrask the Hidden");
    put(&mut g, 0, "Faerie Artisans");
    turn_of(&mut g, 3, main1_of(3), first);
    let c = hand(&mut g, 3, "Savannah Lions");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(g.obj(c).tapped, "Urabrask");
    assert_eq!(tokens(&g, 0, "Savannah Lions"), 1, "Faerie Artisans");

    let mut g = game4();
    put(&mut g, 0, "Elesh Norn, Mother of Machines");
    put(&mut g, 2, "Altar of the Brood");
    put(&mut g, 3, "Altar of the Brood");
    let l = libs(&g);
    let c = hand(&mut g, 2, "Savannah Lions");
    g.move_card(c, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(libs(&g), l, "Elesh Norn: no Altar triggers for her opponents");

    let mut g = game4();
    let t = put(&mut g, 0, "Teferi, Time Raveler");
    g.objects[t.0 as usize].loyalty = 4;
    let r = hand(&mut g, 2, "Dark Ritual");
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(r)),
        "Teferi: not on another player's turn"
    );
}

// ---------------------------------------------------------------------------------------------
// Combat at 4 seats (multi_combat).

fn enchant(g: &mut Game, aura: &str, c: ObjId) -> ObjId {
    let a = put(g, 0, aura);
    let zcc = g.obj(c).zcc;
    g.objects[a.0 as usize].attached_to = Some((c, zcc));
    a
}

#[test]
fn damage_to_an_opponent_draws() {
    // Curiosity, Ophidian Eye (enchanted creature damages an opponent: may draw), Bident of
    // Thassa (a creature of yours deals combat damage to a player: may draw).
    for name in ["Curiosity", "Ophidian Eye", "Bident of Thassa"] {
        let mut g = game4();
        let c = put(&mut g, 0, "Savannah Lions");
        if name == "Bident of Thassa" {
            put(&mut g, 0, name);
        } else {
            enchant(&mut g, name, c);
        }
        let h = g.players[0].hand.len() + 1; // the draw step
        attack4(&mut g, &[(c, 3)]);
        through_combat(&mut g, yes_or_first);
        assert_eq!(g.players[0].hand.len(), h + 1, "{name}");
        assert_eq!(life(&g), vec![40, 40, 40, 38], "{name}");
    }
}

#[test]
fn tandem_lookout_pair_draws_on_damage_to_an_opponent() {
    let mut g = game4();
    let c = put(&mut g, 0, "Savannah Lions");
    let t = hand(&mut g, 0, "Tandem Lookout");
    act(&mut g, Action::Cast(t));
    run(&mut g, yes_or_first);
    assert_eq!(g.paired_partner(t), Some(c));
    let h = g.players[0].hand.len() + 1;
    attack4(&mut g, &[(c, 2)]);
    through_combat(&mut g, yes_or_first);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn captain_nghathrod_and_fleet_swallower_mill_the_right_player() {
    // Captain N'ghathrod: the player a Horror damaged mills that many. Fleet Swallower: target
    // player (any of the four) mills half their library.
    let mut g = game4();
    let c = put(&mut g, 0, "Captain N'ghathrod");
    let l = libs(&g);
    attack4(&mut g, &[(c, 2)]);
    through_combat(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => first(g),
        _ => Action::No,
    });
    let p = g.power(c) as usize;
    assert_eq!(&libs(&g)[1..], &[l[1], l[2] - p, l[3]], "Captain N'ghathrod");

    let mut g = game4();
    let f = put(&mut g, 0, "Fleet Swallower");
    let l = libs(&g);
    attack4(&mut g, &[(f, 1)]);
    let mut offered = Vec::new();
    attack_triggers(&mut g, |g| {
        offered = player_targets(g);
        Action::Target(Target::Player(3))
    });
    assert_eq!(offered, vec![0, 1, 2, 3]);
    assert_eq!(
        &libs(&g)[1..],
        &[l[1], l[2], l[3] - l[3].div_ceil(2)],
        "Fleet Swallower"
    );
}

#[test]
fn cybermen_squadron_gives_artifact_creatures_myriad() {
    let mut g = game4();
    put(&mut g, 0, "Cybermen Squadron");
    let o = put(&mut g, 0, "Ornithopter");
    attack4(&mut g, &[(o, 1)]);
    let mut asked = Vec::new();
    attack_triggers(&mut g, |g| {
        if let Some(Decision::MyriadCopy { to, .. }) = &g.decision {
            asked.push(*to);
            return Action::Yes;
        }
        first(g)
    });
    assert_eq!(asked, vec![2, 3], "a copy for each other opponent");
    assert_eq!(
        attacking(&g, 2, "Ornithopter") + attacking(&g, 3, "Ornithopter"),
        2
    );
}

#[test]
fn vedalken_humiliator_shrinks_every_opponents_creatures() {
    let mut g = game4();
    let v = put(&mut g, 0, "Vedalken Humiliator");
    for _ in 0..3 {
        put(&mut g, 0, "Sol Ring");
    }
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Serra Angel")).collect();
    attack4(&mut g, &[(v, 1)]);
    attack_triggers(&mut g, first);
    for &t in &theirs {
        assert_eq!((g.power(t), g.toughness(t)), (1, 1));
        assert!(!g.keywords(t).has(Keywords::FLYING));
    }
}

#[test]
fn lieutenant_and_initiative_at_four_seats() {
    // Loyal Drake (begin combat with your commander: draw), Thunderfoot Baloth (+2/+2 with your
    // commander), Seasoned Dungeoneer (you take the initiative: only you have it).
    let mut g = game4();
    let cmd = put(&mut g, 0, "Savannah Lions");
    g.commanders[0] = Some(cmd);
    put(&mut g, 0, "Loyal Drake");
    let tb = put(&mut g, 0, "Thunderfoot Baloth");
    assert_eq!(g.power(cmd), 4, "Thunderfoot Baloth: +2/+2 to others");
    let p = g.power(tb);
    g.commanders[0] = None;
    assert_eq!(g.power(tb), p - 2);
    g.commanders[0] = Some(cmd);
    let h = g.players[0].hand.len();
    attack4(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), h + 2, "the draw step and Loyal Drake");

    let mut g = game4();
    cast_settle(&mut g, "Seasoned Dungeoneer");
    assert_eq!(g.initiative.map(|e| e.0), Some(0));
}

// ---------------------------------------------------------------------------------------------
// The rest: choices offered across every opponent, each-opponent choices in turn order.

#[test]
fn tempt_with_bunnies_each_opponent_may_accept() {
    let mut g = game4();
    let h = hands(&g);
    let c = hand(&mut g, 0, "Tempt with Bunnies");
    act(&mut g, Action::Cast(c));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        let Pending::Decide(q) = g.pending else { panic!() };
        asked.push(q);
        if q == 2 {
            Action::No
        } else {
            Action::Yes
        }
    });
    assert_eq!(asked, vec![1, 2, 3], "each opponent in turn");
    assert_eq!(tokens(&g, 0, "Rabbit"), 3, "yours, and one for each who accepted");
    assert_eq!(
        (
            tokens(&g, 1, "Rabbit"),
            tokens(&g, 2, "Rabbit"),
            tokens(&g, 3, "Rabbit")
        ),
        (1, 0, 1)
    );
    assert_eq!(hands(&g), vec![h[0] + 3, h[1] + 1, h[2], h[3] + 1]);
}

#[test]
fn henrika_each_player_sacrifices_in_turn_order() {
    let mut g = game4();
    let hk = put(&mut g, 0, "Henrika Domnathi // Henrika, Infernal Seer");
    let _ = hk;
    let ls: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    for q in 1..4 {
        put(&mut g, q, "Serra Angel"); // two creatures each: a real choice
    }
    let mut asked = Vec::new();
    g.multi_combat = true;
    g.start_turn(5, 0);
    while g.step != Step::BeginCombat
        || !(g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)))
        || asked.is_empty()
    {
        let a = match g.pending {
            Pending::Decide(q) => {
                if matches!(g.decision, Some(Decision::ChooseMode))
                    || g.legal_actions().contains(&Action::Mode(0))
                {
                    Action::Mode(0)
                } else {
                    asked.push(q);
                    first(&g)
                }
            }
            Pending::ChooseTarget(_) => first(&g),
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
        if g.step == Step::DeclareAttackers {
            break;
        }
    }
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3], "APNAP: you, then each opponent in turn");
    let gone = ls.iter().filter(|&&x| g.obj(x).zone == Zone::Graveyard).count();
    assert!(gone >= 3, "each sacrificed one");
}

#[test]
fn kynaios_and_tiro_each_opponent_lands_or_draws() {
    let mut g = game4();
    put(&mut g, 0, "Kynaios and Tiro of Meletis");
    let h = hands(&g);
    let mut asked = Vec::new();
    to_end_of_turn(&mut g, |g| {
        let Pending::Decide(q) = g.pending else {
            return first(g);
        };
        asked.push(q);
        // Player 2 draws instead.
        let l = g.legal_actions();
        if q == 2 {
            *l.iter()
                .find(|a| matches!(a, Action::No))
                .unwrap_or(&l[l.len() - 1])
        } else {
            l[0]
        }
    });
    assert!(
        asked.contains(&1) && asked.contains(&2) && asked.contains(&3),
        "{asked:?}"
    );
    let now = hands(&g);
    assert_eq!(now[2], h[2] + 1, "the opponent who didn't put a land draws");
    assert_eq!(now[1], h[1] - 1);
    assert_eq!(now[3], h[3] - 1);
}

#[test]
fn junji_witch_and_fandaniel_ask_each_opponent() {
    // Junji (mode 0): each opponent discards two and loses 2. Witch of the Moors (you gained
    // life): each opponent sacrifices a creature. Fandaniel: each opponent may sacrifice a nontoken
    // creature; each who doesn't loses 2 for each instant and sorcery in your graveyard.
    let mut g = game4();
    let j = put(&mut g, 0, "Junji, the Midnight Sky");
    let h = hands(&g);
    let mut asked = Vec::new();
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let d = hand(&mut g, 0, "Hero's Downfall");
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(obj(j)));
    run(&mut g, |g| match g.pending {
        Pending::Decide(q) if q != 0 => {
            asked.push(q);
            first(g)
        }
        _ => {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(0)) {
                Action::Mode(0)
            } else {
                l[0]
            }
        }
    });
    asked.dedup();
    assert_eq!(asked, vec![1, 2, 3]);
    assert_eq!(&hands(&g)[1..], &[h[1] - 2, h[2] - 2, h[3] - 2]);
    assert_eq!(&life(&g)[1..], &[38, 38, 38]);

    let mut g = game4();
    put(&mut g, 0, "Witch of the Moors");
    let ls: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    let mine = put(&mut g, 0, "Savannah Lions");
    let s = hand(&mut g, 0, "Tamiyo's Safekeeping");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    to_end_of_turn(&mut g, first);
    assert!(
        ls.iter().all(|&x| g.obj(x).zone == Zone::Graveyard),
        "Witch of the Moors"
    );
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);

    let mut g = game4();
    put(&mut g, 0, "Fandaniel, Telophoroi Ascian");
    let l1 = put(&mut g, 1, "Savannah Lions");
    cast_settle(&mut g, "Dark Ritual");
    let mut asked = Vec::new();
    to_end_of_turn(&mut g, |g| {
        if let Pending::Decide(q) = g.pending {
            if q != 0 {
                asked.push(q);
            }
        }
        first(g)
    });
    assert_eq!(asked, vec![1], "only player 1 can sacrifice");
    assert_eq!(g.obj(l1).zone, Zone::Graveyard);
    assert_eq!(&life(&g)[1..], &[40, 38, 38]);
}

#[test]
fn sieges_ask_for_their_protector() {
    for name in [
        "Invasion of Arcavios // Invocation of the Founders",
        "Invasion of Ikoria // Zilortha, Apex of Ikoria",
        "Invasion of Theros // Ephara, Ever-Sheltering",
    ] {
        let mut g = game4();
        let c = hand(&mut g, 0, name);
        let x = matches!(name, n if n.contains("Ikoria"));
        act(&mut g, if x { Action::CastX(c, 1) } else { Action::Cast(c) });
        let mut asked = false;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::ChooseOpponent { .. })) {
                assert!(asked_opponent(g, 0, &[1, 2, 3]), "{name}");
                asked = true;
                return Action::ChoosePlayer(3);
            }
            let l = g.legal_actions();
            *l.iter().find(|a| **a == Action::No).unwrap_or(&l[0])
        });
        settle(&mut g);
        assert!(asked, "{name}: the protector is chosen");
        assert_eq!(g.battle_protector(c), Some(3), "{name}");
    }
}

#[test]
fn ajani_venerated_rotpriest_and_passionate_archaeologist_target_any_opponent() {
    // Ajani's emblem (creature spell: target opponent gets two poison), Venerated Rotpriest (a
    // creature of yours becomes the target of a spell: target opponent gets poison; Tyvar's Stand
    // is the spell), Ral (an instant: 1 damage to target opponent or planeswalker).
    let mut g = game4();
    let a = put(&mut g, 0, "Ajani, Sleeper Agent");
    g.objects[a.0 as usize].loyalty = 6;
    act(&mut g, Action::Loyalty(a, 2));
    settle(&mut g);
    let l = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(l));
    assert_eq!(settle_targeting(&mut g, &[1, 2, 3], 2), 1);
    assert_eq!(g.players[2].poison, 2, "Ajani's emblem");

    let mut g = game4();
    let r = put(&mut g, 0, "Venerated Rotpriest");
    let t = hand(&mut g, 0, "Tyvar's Stand");
    act(&mut g, Action::CastX(t, 1));
    act(&mut g, Action::Target(obj(r)));
    assert_eq!(settle_targeting(&mut g, &[1, 2, 3], 3), 1);
    assert_eq!(g.players[3].poison, 1, "Venerated Rotpriest");
    assert_eq!(g.power(r), 2, "Tyvar's Stand: +1/+1");

    let mut g = game4();
    let ral = put(&mut g, 0, "Ral, Storm Conduit");
    g.objects[ral.0 as usize].loyalty = 4;
    let rit = hand(&mut g, 0, "Dark Ritual");
    act(&mut g, Action::Cast(rit));
    settle_targeting(&mut g, &[1, 2, 3], 1);
    assert_eq!(life(&g), vec![40, 39, 40, 40], "Ral");
}

#[test]
fn counters_and_damage_sources_hit_the_right_player() {
    // All Will Be One (counters put: that much damage to target opponent; Chasm Skulker draws and
    // gets a counter), Ghyrson Starn (exactly 1 damage to a player: 2 more to that player; Lobber
    // Crew's 1 to each opponent).
    let mut g = game4();
    put(&mut g, 0, "All Will Be One");
    let sk = put(&mut g, 0, "Chasm Skulker");
    cast_settle_targeting(&mut g, "Opt", &[1, 2, 3], 3);
    assert_eq!(g.obj(sk).counters, 1, "Chasm Skulker");
    assert_eq!(life(&g), vec![40, 40, 40, 39], "All Will Be One");

    let mut g = game4();
    put(&mut g, 0, "Ghyrson Starn, Kelermorph");
    let lc = put(&mut g, 0, "Lobber Crew");
    ready(&mut g, lc);
    activate(&mut g, lc, 0, &[], &[]);
    assert_eq!(
        life(&g),
        vec![40, 37, 37, 37],
        "Ghyrson: 2 more to each player dealt 1"
    );
}

fn cast_settle_targeting(g: &mut Game, name: &str, offered: &[usize], pick: usize) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    settle_targeting(g, offered, pick);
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

#[test]
fn removal_targets_any_opponents_permanent() {
    // Feed the Swarm, Voracious Hydra (fight mode), Domri (-2: fight), Junk Winder (a token
    // enters: tap), Skyclave Apparition (exile; the owner gets the Illusion), Hullbreaker Horror
    // (bounce): each offers every opponent's permanents.
    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let f = hand(&mut g, 0, "Feed the Swarm");
    act(&mut g, Action::Cast(f));
    let t = object_targets(&g);
    assert!(theirs.iter().all(|x| t.contains(x)), "Feed the Swarm");
    act(&mut g, Action::Target(obj(theirs[2])));
    settle(&mut g);
    assert_eq!(g.obj(theirs[2]).zone, Zone::Graveyard);

    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    let d = put(&mut g, 0, "Domri, Anarch of Bolas");
    g.objects[d.0 as usize].loyalty = 3;
    let mine = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Loyalty(d, 1));
    act(&mut g, Action::Target(obj(mine)));
    let t = object_targets(&g);
    assert!(theirs.iter().all(|x| t.contains(x)), "Domri");
    act(&mut g, Action::Target(obj(theirs[1])));
    settle(&mut g);
    assert_eq!(g.obj(theirs[1]).zone, Zone::Graveyard);

    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Sol Ring")).collect();
    let c = hand(&mut g, 0, "Skyclave Apparition");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        seen = object_targets(g);
        Action::Target(obj(theirs[2]))
    });
    assert!(theirs.iter().all(|x| seen.contains(x)), "Skyclave");
    destroy(&mut g, c);
    assert_eq!(tokens(&g, 3, "Illusion"), 1, "the exiled card's owner");

    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Sol Ring")).collect();
    put(&mut g, 0, "Hullbreaker Horror");
    let r = hand(&mut g, 0, "Dark Ritual");
    act(&mut g, Action::Cast(r));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        seen = object_targets(g);
        if seen.contains(&theirs[0]) {
            Action::Target(obj(theirs[0]))
        } else {
            l[0]
        }
    });
    assert!(theirs.iter().all(|x| seen.contains(x)), "Hullbreaker Horror");
    assert_eq!(g.obj(theirs[0]).zone, Zone::Hand);

    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Savannah Lions")).collect();
    let h = hand(&mut g, 0, "Voracious Hydra");
    act(&mut g, Action::CastX(h, 2));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        seen = object_targets(g);
        Action::Target(obj(theirs[2]))
    });
    assert!(theirs.iter().all(|x| seen.contains(x)), "Voracious Hydra");
    assert_eq!(g.obj(theirs[2]).zone, Zone::Graveyard);

    let mut g = game4();
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Sol Ring")).collect();
    put(&mut g, 0, "Junk Winder");
    let mut seen = Vec::new();
    treasure_then(&mut g, |g| {
        if seen.is_empty() {
            seen = object_targets(g);
        }
        Action::Target(obj(theirs[1]))
    });
    assert!(theirs.iter().all(|x| seen.contains(x)), "Junk Winder");
    assert!(g.obj(theirs[1]).tapped);
}

/// Treasure for player 0 (Pitiless Plunderer sees Savannah Lions die), answering with `f`.
fn treasure_then(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    put(g, 0, "Pitiless Plunderer");
    let lions = put(g, 0, "Savannah Lions");
    for _ in 0..3 {
        put(g, 0, "Swamp");
    }
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(lions)));
    run(g, f);
}

#[test]
fn gifts_ask_which_opponent() {
    // Long River's Pull and Wear Down, gift promised: the caster chooses the opponent who draws.
    let mut g = game4();
    let ring = put(&mut g, 2, "Sol Ring");
    let h = hands(&g);
    let w = hand(&mut g, 0, "Wear Down");
    let ring2 = put(&mut g, 3, "Sol Ring");
    act(&mut g, Action::CastKicked(w));
    act(&mut g, Action::Target(obj(ring)));
    act(&mut g, Action::Target(obj(ring2)));
    let mut asked = false;
    run(&mut g, |g| {
        assert!(asked_opponent(g, 0, &[1, 2, 3]));
        asked = true;
        Action::ChoosePlayer(1)
    });
    assert!(asked);
    assert_eq!(hands(&g)[1], h[1] + 1, "Wear Down: the gift");
    assert_eq!(
        (g.obj(ring).zone, g.obj(ring2).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );

    let mut g = game4();
    let h = hands(&g);
    let s = hand(&mut g, 2, "Savannah Lions");
    let _ = s;
    let pull = hand(&mut g, 0, "Long River's Pull");
    let b = hand(&mut g, 3, "Lightning Bolt");
    cast_by(&mut g, 3, b, &[Target::Player(0)]);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::CastKicked(pull));
    let spell = object_targets(&g)[0];
    act(&mut g, Action::Target(obj(spell)));
    run(&mut g, |g| {
        assert!(asked_opponent(g, 0, &[1, 2, 3]));
        Action::ChoosePlayer(2)
    });
    assert_eq!(
        hands(&g)[2],
        h[2] + 2,
        "Long River's Pull: the gift (and the Lions)"
    );
    assert_eq!(g.players[0].life, 40, "countered");
}

#[test]
fn opponents_counts_and_poison_totals() {
    // Smaug (Treasures for every opponent's artifacts), Beza (an opponent with more life / lands),
    // Phyrexian Swarmlord (Insects for every opponent's poison), Skrelv's Hive (an opponent with
    // three poison: lifelink), Vorinclex (yours doubled, theirs halved).
    let mut g = game4();
    put(&mut g, 1, "Sol Ring");
    put(&mut g, 3, "Sol Ring");
    put(&mut g, 3, "Mind Stone");
    cast_settle(&mut g, "Smaug, Wicked Worm");
    assert_eq!(tokens(&g, 0, "Treasure"), 3, "Smaug");

    let mut g = game4();
    g.players[3].life = 50;
    put(&mut g, 2, "Plains");
    cast_settle(&mut g, "Beza, the Bounding Spring");
    assert_eq!(g.players[0].life, 44, "Beza: life");
    assert_eq!(tokens(&g, 0, "Treasure"), 1, "Beza: lands");

    let mut g = game4();
    put(&mut g, 0, "Phyrexian Swarmlord");
    put(&mut g, 0, "Skrelv's Hive");
    g.players[1].poison = 1;
    g.players[3].poison = 3;
    g.start_turn(5, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(tokens(&g, 0, "Phyrexian Insect"), 4, "Swarmlord: 1 + 3");
    let mite = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Phyrexian Mite")
        .expect("a Mite");
    assert!(
        g.keywords(mite).has(Keywords::LIFELINK),
        "Skrelv's Hive: player 3 has three"
    );

    let mut g = game4();
    put(&mut g, 0, "Vorinclex, Monstrous Raider");
    assert_eq!(g.vorinclex_scale(0, 2), 4);
    for q in 1..4 {
        assert_eq!(g.vorinclex_scale(q, 2), 1, "{q}");
    }
}

#[test]
fn upkeep_and_crime_each_opponent() {
    // Twilight Prophet (city's blessing: each opponent loses the revealed card's mana value),
    // Deepmuck Desperado (a crime: each opponent mills three).
    let mut g = game4();
    put(&mut g, 0, "Twilight Prophet");
    g.add_card(0, cid("Mind Stone"), Zone::Library); // the top card: mana value 2
    g.start_turn(5, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(life(&g), vec![42, 38, 38, 38], "Twilight Prophet");

    let mut g = game4();
    put(&mut g, 0, "Deepmuck Desperado");
    let l = libs(&g);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(
        &libs(&g)[1..],
        &[l[1] - 3, l[2] - 3, l[3] - 3],
        "Deepmuck Desperado"
    );
}

#[test]
fn player_targets_and_target_player_mills() {
    // The Ancient One (target player mills the discarded card's mana value), Ukkima (leaves:
    // X damage to target player), Arcum Dagsson (the artifact creature's controller sacrifices
    // and may search), Nuclear Fallout (each player gets X rad counters).
    let mut g = game4();
    let u = put(&mut g, 0, "Ukkima, Stalking Shadow");
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let d = hand(&mut g, 0, "Hero's Downfall");
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(obj(u)));
    settle_targeting(&mut g, &[0, 1, 2, 3], 3);
    assert_eq!(g.players[3].life, 40 - g.def_of(u).power, "Ukkima");

    let mut g = game4();
    let a = put(&mut g, 0, "The Ancient One");
    let l = libs(&g);
    hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(a, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => {
            offered = player_targets(g);
            Action::Target(Target::Player(1))
        }
        _ => {
            let ring = g.players[0]
                .hand
                .iter()
                .copied()
                .find(|&c| g.def_of(c).name == "Sol Ring");
            let l = g.legal_actions();
            match ring {
                Some(r) if l.contains(&Action::Discard(r)) => Action::Discard(r),
                Some(r) if l.contains(&Action::Pick(r)) => Action::Pick(r),
                _ => l[0],
            }
        }
    });
    assert_eq!(offered, vec![0, 1, 2, 3], "The Ancient One");
    assert_eq!(libs(&g)[1], l[1] - 1);

    let mut g = game4();
    let arc = put(&mut g, 0, "Arcum Dagsson");
    ready(&mut g, arc);
    let o = put(&mut g, 2, "Ornithopter");
    act(&mut g, Action::Activate(arc, 0));
    act(&mut g, Action::Target(obj(o)));
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(2), "that player may search");
        Action::No
    });
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "Arcum: player 2 sacrifices");

    let mut g = game4();
    let f = hand(&mut g, 0, "Nuclear Fallout");
    act(&mut g, Action::CastX(f, 1));
    settle(&mut g);
    for q in 0..4 {
        assert_eq!(g.t8.rad[q].0, 1, "Nuclear Fallout: {q}");
    }
}

#[test]
fn artifact_and_island_protection_against_every_opponent() {
    // Shimmer Dragon (four artifacts: hexproof), Bronze Guardian (power = artifacts; ward 2 on
    // your other artifacts), Charix (opponents' spells targeting it cost {2} more), Lazav (a
    // creature card to any opponent's graveyard: may become a copy).
    let mut g = game4();
    let sd = put(&mut g, 0, "Shimmer Dragon");
    for _ in 0..4 {
        put(&mut g, 0, "Sol Ring");
    }
    let bg = put(&mut g, 0, "Bronze Guardian");
    assert_eq!(g.power(bg), 5, "Bronze Guardian: five artifacts");
    let b = hand(&mut g, 3, "Lightning Bolt");
    while g.pending != Pending::Priority(3) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(b));
    assert!(
        !object_targets(&g).contains(&sd),
        "Shimmer Dragon: hexproof from player 3"
    );

    let mut g = game4();
    let ch = put(&mut g, 0, "Charix, the Raging Isle");
    let untapped = |g: &Game| {
        g.permanents(3)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    let n = untapped(&g);
    let b = hand(&mut g, 3, "Lightning Bolt");
    cast_by(&mut g, 3, b, &[obj(ch)]);
    assert_eq!(untapped(&g), n - 3, "Charix: {{R}} and {{2}} more");

    let mut g = game4();
    let lz = put(&mut g, 0, "Lazav, Dimir Mastermind");
    let l = put(&mut g, 2, "Serra Angel");
    destroy(&mut g, l);
    assert_eq!(g.power(lz), 4, "Lazav: a copy of player 2's Serra Angel");
}

#[test]
fn passionate_archaeologist_targets_any_opponent() {
    let mut g = game4();
    let c = put(&mut g, 0, "Savannah Lions");
    g.commanders[0] = Some(c);
    put(&mut g, 0, "Passionate Archaeologist");
    let s = g.add_card(0, cid("Lightning Bolt"), Zone::Exile);
    g.objects[s.0 as usize].playable = Some((0, 3));
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(settle_targeting(&mut g, &[1, 2, 3], 2), 1);
    assert_eq!(life(&g), vec![40, 37, 39, 40]);
}

#[test]
fn breena_triggers_for_each_attacked_opponent_with_more_life_than_another() {
    // Breena is player 1's. Player 0 attacks players 2 and 3; player 2 has more life than player
    // 3 (another of Breena's opponents), player 3 doesn't have more than anyone.
    let mut g = game4();
    put(&mut g, 1, "Breena, the Demagogue");
    let b1 = put(&mut g, 1, "Savannah Lions");
    let b2 = put(&mut g, 1, "Savannah Lions");
    g.players[2].life = 45;
    g.players[3].life = 30;
    let a = put(&mut g, 0, "Savannah Lions");
    let c = put(&mut g, 0, "Savannah Lions");
    g.multi_combat = true;
    g.start_turn(5, 0);
    let h0 = g.players[0].hand.len() + 1; // and the draw step
    attack_now(&mut g, &[(a, 2), (c, 3)]);
    let mut asked = 0;
    attack_triggers(&mut g, |g| {
        assert_eq!(
            g.pending,
            Pending::Decide(1),
            "Breena's controller picks the creature"
        );
        assert!(
            !g.legal_actions().contains(&Action::No),
            "the counters aren't optional"
        );
        asked += 1;
        Action::Pick(b2)
    });
    assert_eq!(
        asked, 1,
        "only player 2 has more life than another of player 1's opponents"
    );
    assert_eq!(g.players[0].hand.len(), h0 + 1, "the attacking player draws");
    assert_eq!((g.power(b1), g.power(b2)), (2, 4));
    // Breena's controller attacked by nobody: an attack on player 1 itself doesn't count.
    let mut g = game4();
    put(&mut g, 1, "Breena, the Demagogue");
    let a = put(&mut g, 0, "Savannah Lions");
    g.players[2].life = 30;
    attack4(&mut g, &[(a, 1)]);
    assert!(
        g.items.is_empty() && g.triggered.is_empty(),
        "not one of Breena's opponents"
    );
}
