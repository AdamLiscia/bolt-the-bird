//! Cards push 3, core lane C: copy effects. Scripts in src/scripts/w3_c_c.rs; the engine piece is
//! bolt-core/src/game/w3c_c.rs. Helpers copied from tests/w2_l8.rs.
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
use common::act;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

#[test]
fn every_core_lane_c_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_C_SCRIPTED {
        supported(name);
    }
}

// ------------------------------------------------------------------------------------ helpers

fn on(id: ObjId) -> Target {
    Target::Object(id)
}

/// Attacks with `who`: seat 0's, at `q` (2 players: at the opponent).
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Answers `want` targets first, `Yes` to every yes/no, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

fn to_step(g: &mut Game, step: Step) {
    advance(g, |g| g.step == step);
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default()
}

fn has(g: &Game, id: ObjId, s: &str) -> bool {
    g.def_of(id).subtypes.iter().any(|x| x == s)
}

/// Casts `card` as a clone and copies `of`.
fn clone_of(g: &mut Game, card: ObjId, of: ObjId) {
    act(g, Action::Cast(card));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
}

/// A token of `p`'s with `of`'s card that entered this turn.
fn token_of(g: &mut Game, p: usize, of: ObjId) -> ObjId {
    let id = g.add_card(p, obj(g, of).def, Zone::Battlefield);
    let turn = g.turn;
    let o = &mut g.objects[id.0 as usize];
    o.copy_token = true;
    o.entered_turn = turn;
    id
}

// ------------------------------------------------------------------------------- token copies

#[test]
fn endless_evil_copies_the_enchanted_creature_as_a_one_one_and_returns_for_a_horror() {
    let mut g = game2();
    let horror = put(&mut g, 0, "Phyrexian Gargantua");
    g.objects[horror.0 as usize].counters = 2; // not copied (CR 707.2)
    let aura = hand(&mut g, 0, "Endless Evil");
    cast_with(&mut g, aura, pick(vec![on(horror)]));
    assert_eq!(obj(&g, aura).attached_to.map(|a| a.0), Some(horror));
    advance(&mut g, |g| (g.turn, g.step) == (5, Step::Draw));
    let t = tokens(&g, 0, "Phyrexian Gargantua");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
    // The token dying does nothing; the enchanted Horror returns it.
    g.move_card(t[0], Zone::Graveyard);
    settle(&mut g);
    assert_eq!(obj(&g, aura).zone, Zone::Battlefield);
    g.objects[horror.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(obj(&g, horror).zone, Zone::Graveyard);
    assert_eq!(obj(&g, aura).zone, Zone::Hand);
}

#[test]
fn endless_evil_stays_in_the_graveyard_when_no_horror_died() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let aura = hand(&mut g, 0, "Endless Evil");
    cast_with(&mut g, aura, pick(vec![on(elf)]));
    g.objects[elf.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(obj(&g, elf).zone, Zone::Graveyard);
    assert_eq!(obj(&g, aura).zone, Zone::Graveyard);
}

#[test]
fn mirrorworks_copies_a_nontoken_artifact_for_two_mana() {
    let mut g = game2();
    put(&mut g, 0, "Mirrorworks");
    let d = hand(&mut g, 0, "Sky Diamond");
    cast_with(&mut g, d, yes_or_first);
    // One copy: the token itself doesn't trigger it again.
    assert_eq!(named(&g, 0, "Sky Diamond").len(), 2);
    assert_eq!(tokens(&g, 0, "Sky Diamond").len(), 1);
    let d = hand(&mut g, 0, "Moss Diamond");
    cast_with(&mut g, d, no_or_first);
    assert_eq!(named(&g, 0, "Moss Diamond").len(), 1);
}

#[test]
fn mirrorworks_copies_an_artifact_that_has_left() {
    let mut g = game2();
    put(&mut g, 0, "Mirrorworks");
    let d = hand(&mut g, 0, "Sky Diamond");
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.items.len(), 1);
    g.move_card(d, Zone::Graveyard);
    run(&mut g, yes_or_first);
    assert_eq!(tokens(&g, 0, "Sky Diamond").len(), 1);
}

#[test]
fn cleaver_skaab_makes_two_copies_of_the_sacrificed_zombie() {
    let mut g = game2();
    let skaab = put(&mut g, 0, "Cleaver Skaab");
    let wretch = put(&mut g, 0, "Withered Wretch");
    let other = put(&mut g, 0, "Fire Elemental");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(skaab, 0, skaab)));
    assert!(!l.contains(&Action::ActivateWith(skaab, 0, other)));
    act(&mut g, Action::ActivateWith(skaab, 0, wretch));
    settle(&mut g);
    assert_eq!(obj(&g, wretch).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Withered Wretch").len(), 2);
}

#[test]
fn fractured_identity_gives_everyone_but_its_controller_a_copy() {
    for (n, who) in [(2, 1), (4, 2), (4, 0)] {
        let mut g = game_n(n);
        let elf = put(&mut g, who, "Fire Elemental");
        let c = hand(&mut g, 0, "Fractured Identity");
        cast_with(&mut g, c, pick(vec![on(elf)]));
        assert_eq!(obj(&g, elf).zone, Zone::Exile);
        for p in 0..n {
            let want = usize::from(p != who);
            assert_eq!(tokens(&g, p, "Fire Elemental").len(), want, "{n} seats, seat {p}");
        }
    }
}

#[test]
fn tempt_with_reflections_copies_for_each_opponent_who_accepts() {
    for (n, yes) in [(2, vec![1]), (2, vec![]), (4, vec![2]), (4, vec![1, 3])] {
        let mut g = game_n(n);
        let elf = put(&mut g, 0, "Fire Elemental");
        let c = hand(&mut g, 0, "Tempt with Reflections");
        let mut asked = Vec::new();
        cast_with(&mut g, c, |g| match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                if yes.contains(&p) {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => Action::Target(on(elf)),
        });
        assert_eq!(asked, (1..n).collect::<Vec<_>>());
        assert_eq!(
            tokens(&g, 0, "Fire Elemental").len(),
            1 + yes.len(),
            "{n}, {yes:?}"
        );
        for p in 1..n {
            assert_eq!(
                tokens(&g, p, "Fire Elemental").len(),
                usize::from(yes.contains(&p))
            );
        }
    }
}

#[test]
fn skitterbeam_battalion_copies_itself_only_when_cast_and_keeps_its_prototype_size() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Skitterbeam Battalion");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    let t = tokens(&g, 0, "Skitterbeam Battalion");
    assert_eq!(t.len(), 2);
    for x in t {
        // CR 702.160c: the prototyped characteristics are copiable.
        assert_eq!((g.power(x), g.toughness(x)), (2, 2));
        assert_eq!(g.def_of(x).cost.mana_value(), 5);
    }
    let mut g = game2();
    let c = hand(&mut g, 0, "Skitterbeam Battalion");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let t = tokens(&g, 0, "Skitterbeam Battalion");
    assert_eq!(t.iter().map(|&x| g.power(x)).collect::<Vec<_>>(), [4, 4]);
}

#[test]
fn devastating_onslaught_makes_x_hasty_copies_for_the_turn() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Devastating Onslaught");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![on(elf)]));
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!(t.len(), 3);
    assert!(t.iter().all(|&x| g.keywords(x).has(Keywords::HASTE)));
    assert!(!g.keywords(elf).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Fire Elemental"), [elf]);
}

#[test]
fn renewed_solidarity_copies_the_chosen_types_tokens_that_entered_this_turn() {
    let mut g = game2();
    let r = put(&mut g, 0, "Renewed Solidarity");
    g.objects[r.0 as usize].chosen_type = Some("Goblin".to_string());
    let card = put(&mut g, 0, "Swab Goblin");
    assert_eq!(g.power(card), 3);
    let old = token_of(&mut g, 0, card);
    g.objects[old.0 as usize].entered_turn = 1;
    let new = token_of(&mut g, 0, card);
    assert_eq!(obj(&g, new).entered_turn, g.turn);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Swab Goblin").len(), 3);
}

#[test]
fn loki_the_deceiver_makes_an_attacking_illusion_until_the_end_step() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let loki = put(&mut g, 0, "Loki, the Deceiver");
        put(&mut g, q, "Swab Goblin"); // there is a blockers step
        let ghost = put(&mut g, 0, "Ghost, Spectral Saboteur");
        attack(&mut g, &[loki], q);
        assert_eq!(object_targets(&g), [ghost]);
        let mut chose = false;
        while g.items.is_empty() || !matches!(g.pending, Pending::DeclareBlockers(_)) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => break,
                _ => {
                    let l = g.legal_actions();
                    if l.contains(&Action::ChoosePlayer(q)) {
                        chose = true;
                        Action::ChoosePlayer(q)
                    } else {
                        l[0]
                    }
                }
            };
            act(&mut g, a);
        }
        assert_eq!(chose, n > 2);
        let t = tokens(&g, 0, "Ghost, Spectral Saboteur");
        assert_eq!(t.len(), 1);
        assert!(has(&g, t[0], "Illusion") && has(&g, t[0], "Villain") && !g.types_of(t[0]).legendary);
        assert!(obj(&g, t[0]).tapped && attackers(&g).contains(&t[0]));
        assert_eq!(g.defending_player(t[0]), q);
        let cards = g.players[0].hand.len();
        advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
        // Loki's 4 and the copy's 2, one card for the batch, and only that player was hit.
        let hit = 40 - 4 - g.power(ghost);
        for p in 1..n {
            assert_eq!(life(&g)[p], if p == q { hit } else { 40 });
        }
        assert_eq!(g.players[0].hand.len(), cards + 1);
        turn_of(&mut g, 4, 1);
        assert_eq!(named(&g, 0, "Ghost, Spectral Saboteur"), [ghost]);
    }
}

#[test]
fn astral_dragon_makes_two_dragons_of_a_noncreature_permanent() {
    let mut g = game2();
    let d = put(&mut g, 1, "Sky Diamond");
    let elf = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Astral Dragon");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered = object_targets(g);
        Action::Target(on(d))
    });
    assert!(!offered.contains(&elf) && !offered.contains(&c));
    let t = tokens(&g, 0, "Sky Diamond");
    assert_eq!(t.len(), 2);
    for x in t {
        let ty = g.types_of(x);
        assert!(ty.artifact && ty.creature && has(&g, x, "Dragon"));
        assert_eq!((g.power(x), g.toughness(x)), (3, 3));
        assert!(g.keywords(x).has(Keywords::FLYING));
        assert!(g.def_of(x).mana.is_some());
    }
    assert!(!g.types_of(d).creature);
}

#[test]
fn jurati_copies_an_artifact_token_when_artifact_creatures_hit_a_player() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let j = put(&mut g, 0, "Jurati, Cordial Queen");
        let d = put(&mut g, 0, "Sky Diamond");
        let token = token_of(&mut g, 0, d);
        attack(&mut g, &[j], q);
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(object_targets(&g), [token]);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Sky Diamond").len(), 2);
        assert_eq!(life(&g)[q], 37);
        assert_eq!(life(&g).iter().filter(|&&l| l == 40).count(), n - 1);
    }
}

#[test]
fn reg_barclay_copies_another_creature_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Reg Barclay, Fidgety Fantasist");
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let before = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert!(g.players[0].hand.len() >= before + 2);
    let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
    assert_eq!(t.len(), 1);
    let ty = g.types_of(t[0]);
    assert!(
        ty.artifact && ty.creature && !ty.legendary && has(&g, t[0], "Illusion") && has(&g, t[0], "Frog")
    );
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Yargle, Goliath of Otaria"), [y]);
}

#[test]
fn living_laser_attacks_with_a_copy_for_each_card_discarded() {
    let mut g = game2();
    put(&mut g, 1, "Swab Goblin"); // there is a blockers step
    let l = put(&mut g, 0, "Living Laser");
    for _ in 0..2 {
        let c = hand(&mut g, 0, "Plains");
        g.move_card(c, Zone::Graveyard);
    }
    attack(&mut g, &[l], 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let t = tokens(&g, 0, "Living Laser");
    assert_eq!(t.len(), 2);
    assert_eq!(attackers(&g).len(), 3);
    assert!(g.types_of(l).legendary && !g.types_of(t[0]).legendary);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 40 - 12);
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Living Laser"), [l]);
}

#[test]
fn littjara_mirrorlake_copies_your_creature_with_a_counter() {
    let mut g = game2();
    let lake = put(&mut g, 0, "Littjara Mirrorlake");
    let elf = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Swab Goblin");
    act(&mut g, Action::Activate(lake, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![on(elf)]));
    assert_eq!(obj(&g, lake).zone, Zone::Graveyard);
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!((g.power(t[0]), obj(&g, t[0]).counters), (6, 1));
    // It's a land that enters tapped.
    let lake = hand(&mut g, 0, "Littjara Mirrorlake");
    act(&mut g, Action::PlayLand(lake));
    assert!(obj(&g, lake).tapped);
}

#[test]
fn clone_legion_copies_each_creature_of_the_target_player() {
    let mut g = game_n(4);
    for p in 1..4 {
        put(&mut g, p, "Fire Elemental");
        put(&mut g, p, "Swab Goblin");
    }
    let extra = put(&mut g, 2, "Highborn Vampire");
    let c = hand(&mut g, 0, "Clone Legion");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Player(0))));
        Action::Target(Target::Player(2))
    });
    for name in ["Fire Elemental", "Swab Goblin", "Highborn Vampire"] {
        assert_eq!(tokens(&g, 0, name).len(), 1, "{name}");
        assert_eq!(tokens(&g, 2, name).len(), 0);
    }
    assert_eq!(obj(&g, extra).controller, 2);
}

#[test]
fn bloodforged_battle_axe_copies_itself_on_combat_damage() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let axe = put(&mut g, 0, "Bloodforged Battle-Axe");
        let elf = put(&mut g, 0, "Fire Elemental");
        act(&mut g, Action::Activate(axe, 0));
        run(&mut g, pick(vec![on(elf)]));
        assert_eq!(g.power(elf), 7);
        attack(&mut g, &[elf], q);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(tokens(&g, 0, "Bloodforged Battle-Axe").len(), 1);
        for p in 1..n {
            assert_eq!(life(&g)[p], if p == q { 33 } else { 40 });
            assert!(named(&g, p, "Bloodforged Battle-Axe").is_empty());
        }
    }
}

#[test]
fn mishra_eminent_one_makes_a_warform_for_the_turn() {
    let mut g = game2();
    put(&mut g, 0, "Mishra, Eminent One");
    let d = put(&mut g, 0, "Sky Diamond");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [d]);
    settle(&mut g);
    let t = tokens(&g, 0, "Mishra's Warform");
    assert_eq!(t.len(), 1);
    let ty = g.types_of(t[0]);
    assert!(ty.artifact && ty.creature && has(&g, t[0], "Construct"));
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
    assert!(g.def_of(t[0]).mana.is_some());
    turn_of(&mut g, 4, 1);
    assert!(named(&g, 0, "Mishra's Warform").is_empty());
}

#[test]
fn hashaton_makes_a_black_zombie_of_a_discarded_creature_card() {
    let mut g = game2();
    put(&mut g, 0, "Hashaton, Scarab's Fist");
    let land = hand(&mut g, 0, "Plains");
    g.move_card(land, Zone::Graveyard);
    assert!(g.triggered.is_empty());
    let c = hand(&mut g, 0, "Fire Elemental");
    g.move_card(c, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    g.move_card(c, Zone::Exile); // the copy is of the card as it was
    run(&mut g, yes_or_first);
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!(t.len(), 1);
    assert!(obj(&g, t[0]).tapped);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
    assert_eq!(g.colors_of(t[0]), [false, false, true, false, false]);
    assert_eq!(g.def_of(t[0]).subtypes, ["Zombie"]);
}

#[test]
fn redoubled_stormsinger_copies_the_creature_tokens_of_this_turn() {
    let mut g = game2();
    put(&mut g, 1, "Highborn Vampire"); // there is a blockers step
    let s = put(&mut g, 0, "Redoubled Stormsinger");
    let elf = put(&mut g, 0, "Fire Elemental");
    let goblin = put(&mut g, 0, "Swab Goblin");
    let old = token_of(&mut g, 0, goblin);
    g.objects[old.0 as usize].entered_turn = 1;
    let new = token_of(&mut g, 0, elf);
    attack(&mut g, &[s], 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 2);
    assert_eq!(tokens(&g, 0, "Swab Goblin"), [old]);
    assert_eq!(attackers(&g).len(), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Fire Elemental"), [new]);
}

#[test]
fn nightmare_shepherd_exiles_the_dead_creature_for_a_small_copy() {
    let mut g = game2();
    put(&mut g, 0, "Nightmare Shepherd");
    let elf = put(&mut g, 0, "Fire Elemental");
    let gob = put(&mut g, 0, "Swab Goblin");
    let theirs = put(&mut g, 1, "Highborn Vampire");
    for x in [elf, theirs] {
        g.objects[x.0 as usize].damage = 50;
    }
    act(&mut g, Action::PassPriority);
    run(&mut g, yes_or_first);
    assert_eq!(obj(&g, elf).zone, Zone::Exile);
    assert_eq!(obj(&g, theirs).zone, Zone::Graveyard);
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
    assert!(has(&g, t[0], "Nightmare") && has(&g, t[0], "Elemental"));
    // A card that already left the graveyard can't be exiled: no token.
    g.objects[gob.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    g.move_card(gob, Zone::Hand);
    run(&mut g, yes_or_first);
    assert!(tokens(&g, 0, "Swab Goblin").is_empty());
}

#[test]
fn replicator_makes_a_food_and_copies_a_token_tapped() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Replicator");
    cast_with(&mut g, r, first);
    let food = named(&g, 0, "Food");
    assert_eq!(food.len(), 1);
    act(&mut g, Action::Activate(r, 0));
    assert_eq!(object_targets(&g), food);
    settle(&mut g);
    let foods = named(&g, 0, "Food");
    assert_eq!(foods.len(), 2);
    assert_eq!(foods.iter().filter(|&&f| obj(&g, f).tapped).count(), 1);
}

#[test]
fn skyclave_relic_makes_two_tapped_copies_when_kicked() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Skyclave Relic");
    cast_with(&mut g, r, first);
    assert_eq!(named(&g, 0, "Skyclave Relic").len(), 1);
    let r = hand(&mut g, 0, "Skyclave Relic");
    act(&mut g, Action::CastKicked(r));
    settle(&mut g);
    let t = tokens(&g, 0, "Skyclave Relic");
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|&x| obj(&g, x).tapped));
    assert!(g.keywords(t[0]).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn aggressive_biomancys_copies_fight() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let a = put(&mut g, 1, "Highborn Vampire");
    let b = put(&mut g, 1, "Swab Goblin");
    let c = hand(&mut g, 0, "Aggressive Biomancy");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(on(elf)));
    let mut next = vec![b, a];
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => {
            assert!(!object_targets(g).contains(&elf));
            Action::Target(on(next.pop().expect("two fights")))
        }
        _ => first(g),
    });
    assert_eq!(obj(&g, a).zone, Zone::Graveyard);
    assert_eq!(obj(&g, b).zone, Zone::Graveyard);
    assert_eq!(obj(&g, elf).damage, 0);
}

#[test]
fn face_yourself_copies_until_the_end_step_without_a_planeswalker() {
    for walker in [false, true] {
        let mut g = game_n(4);
        put(&mut g, 1, "Swab Goblin");
        put(&mut g, 2, "Fire Elemental");
        if walker {
            let w = put(&mut g, 0, "Jace, Mirror Mage");
            g.objects[w.0 as usize].loyalty = 4;
        }
        let c = hand(&mut g, 0, "Face Yourself");
        cast_with(&mut g, c, pick(vec![Target::Player(2)]));
        let t = tokens(&g, 0, "Fire Elemental");
        assert_eq!(t.len(), 1);
        assert!(tokens(&g, 0, "Swab Goblin").is_empty());
        assert!(g.keywords(t[0]).has(Keywords::HASTE));
        turn_of(&mut g, 4, 1);
        assert_eq!(tokens(&g, 0, "Fire Elemental").len(), usize::from(walker));
    }
}

#[test]
fn sphinx_of_false_conclusions_leaves_one_copy() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sphinx of False Conclusions");
    g.objects[s.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    let t = tokens(&g, 0, "Sphinx of False Conclusions");
    assert_eq!(t.len(), 1);
    g.objects[t[0].0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert!(named(&g, 0, "Sphinx of False Conclusions").is_empty());
}

#[test]
fn sphinx_of_false_conclusions_loots_as_it_attacks() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sphinx of False Conclusions");
    let (h, y) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    attack(&mut g, &[s], 1);
    settle(&mut g);
    assert_eq!(
        (g.players[0].hand.len(), g.players[0].graveyard.len()),
        (h, y + 1)
    );
}

#[test]
fn gray_and_adira_copy_after_a_noncreature_spell() {
    for cast in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Gray and Adira, Forever Joined");
        let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
        if cast {
            let d = hand(&mut g, 0, "Sky Diamond");
            cast_with(&mut g, d, first);
        }
        attack_step(&mut g, y);
        let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
        assert_eq!(t.len(), usize::from(cast));
        if cast {
            assert!(!g.types_of(t[0]).legendary && g.keywords(t[0]).has(Keywords::HASTE));
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(named(&g, 0, "Yargle, Goliath of Otaria"), [y]);
    }
}

/// To the declaration of attackers, answering any target with `t` and any yes/no with `Yes`.
fn attack_step(g: &mut Game, t: ObjId) {
    let mut f = yes_pick(vec![on(t)]);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// --------------------------------------------------------------------------- becoming a copy

#[test]
fn mirrorweave_makes_everything_a_copy_until_end_of_turn() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let gob = put(&mut g, 0, "Swab Goblin");
    let vamp = put(&mut g, 1, "Highborn Vampire");
    let yargle = put(&mut g, 1, "Yargle, Goliath of Otaria");
    g.objects[gob.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Mirrorweave");
    cast_with(&mut g, c, |g| {
        assert!(!object_targets(g).contains(&yargle));
        Action::Target(on(elf))
    });
    for x in [gob, vamp, yargle] {
        assert_eq!(g.def_of(x).name, "Fire Elemental");
    }
    assert_eq!((g.power(gob), g.power(vamp)), (6, 5));
    assert_eq!(obj(&g, vamp).controller, 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(gob).name, "Swab Goblin");
    assert_eq!(g.def_of(vamp).name, "Highborn Vampire");
    assert!(g.types_of(yargle).legendary);
    assert_eq!(g.power(gob), 3);
}

#[test]
fn nanogene_conversion_makes_nonlegendary_copies() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let gob = put(&mut g, 0, "Swab Goblin");
    let vamp = put(&mut g, 1, "Highborn Vampire");
    let c = hand(&mut g, 0, "Nanogene Conversion");
    cast_with(&mut g, c, |g| {
        assert!(!object_targets(g).contains(&vamp));
        Action::Target(on(y))
    });
    for x in [gob, vamp] {
        assert_eq!(g.def_of(x).name, "Yargle, Goliath of Otaria");
        assert!(!g.types_of(x).legendary);
        assert_eq!(obj(&g, x).zone, Zone::Battlefield); // no legend rule
    }
    assert!(g.types_of(y).legendary);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(gob).name, "Swab Goblin");
}

#[test]
fn masterful_replication_makes_golems_or_copies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Masterful Replication");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    let golems = named(&g, 0, "Golem");
    assert_eq!(golems.len(), 2);
    let d = put(&mut g, 0, "Sky Diamond");
    let theirs = put(&mut g, 1, "Moss Diamond");
    let c = hand(&mut g, 0, "Masterful Replication");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![on(golems[0])]));
    assert_eq!(g.def_of(d).name, "Golem");
    assert_eq!((g.power(d), g.def_of(theirs).name.as_str()), (3, "Moss Diamond"));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(d).name, "Sky Diamond");
    assert!(!g.types_of(d).creature);
}

#[test]
fn shapesharer_lasts_until_your_next_turn_at_four_seats() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Shapesharer");
    let theirs = put(&mut g, 2, "Impostor of the Sixth Pride");
    let elf = put(&mut g, 3, "Fire Elemental");
    act(&mut g, Action::Activate(s, 0));
    assert!(object_targets(&g).contains(&theirs) && !object_targets(&g).contains(&elf));
    act(&mut g, Action::Target(on(theirs)));
    act(&mut g, Action::Target(on(elf)));
    settle(&mut g);
    assert_eq!(g.def_of(theirs).name, "Fire Elemental");
    for (t, q) in [(4, 1), (5, 2), (6, 3)] {
        turn_of(&mut g, t, q);
        assert_eq!(g.def_of(theirs).name, "Fire Elemental", "turn {t}");
    }
    turn_of(&mut g, 7, 0);
    assert_eq!(g.def_of(theirs).name, "Impostor of the Sixth Pride");
    assert_eq!(g.def_of(s).name, "Shapesharer");
}

#[test]
fn shore_leave_planet_becomes_a_robot_until_end_of_turn() {
    let mut g = game2();
    let land = put(&mut g, 0, "Shore Leave Planet");
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    act(&mut g, Action::Activate(land, 0));
    run(&mut g, pick(vec![on(y)]));
    let ty = g.types_of(land);
    assert!(ty.artifact && ty.creature && !ty.land && !ty.legendary);
    assert!(has(&g, land, "Robot") && has(&g, land, "Frog"));
    assert_eq!(obj(&g, y).zone, Zone::Battlefield);
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(land).land && !g.types_of(land).creature);
}

#[test]
fn cephalid_facetaker_stays_small_and_unblockable() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cephalid Facetaker");
    let elf = put(&mut g, 1, "Fire Elemental");
    attack_step(&mut g, elf);
    assert_eq!(g.def_of(c).name, "Fire Elemental");
    assert_eq!((g.power(c), g.toughness(c)), (1, 4));
    assert!(g.keywords(c).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(c).name, "Cephalid Facetaker");
}

#[test]
fn sunfrill_imitator_keeps_its_name_and_ability() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunfrill Imitator");
    let big = put(&mut g, 0, "Earthshaker Dreadmaw");
    let raptor = put(&mut g, 0, "Regal Imperiosaur");
    let elf = put(&mut g, 0, "Fire Elemental");
    attack(&mut g, &[s], 1);
    assert!(!object_targets(&g).contains(&elf) && !object_targets(&g).contains(&s));
    run(&mut g, yes_pick(vec![on(big)]));
    assert_eq!((g.def_of(s).name.as_str(), g.power(s)), ("Sunfrill Imitator", 7));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(s), 7); // for good (6, and +1 from Regal Imperiosaur)
    attack(&mut g, &[s], 1);
    run(&mut g, yes_pick(vec![on(raptor)]));
    assert_eq!(
        (g.def_of(s).name.as_str(), g.toughness(s)),
        ("Sunfrill Imitator", 5)
    );
}

#[test]
fn irma_becomes_a_copy_and_grows_each_combat() {
    let mut g = game2();
    let i = put(&mut g, 0, "Irma, Part-Time Mutant");
    let elf = put(&mut g, 0, "Fire Elemental");
    attack_step(&mut g, elf);
    assert_eq!(
        (g.def_of(i).name.as_str(), g.power(i)),
        ("Irma, Part-Time Mutant", 6)
    );
    turn_of(&mut g, 5, 0);
    attack_step(&mut g, elf);
    assert_eq!((g.power(i), obj(&g, i).counters), (7, 2));
}

#[test]
fn identity_thief_borrows_a_creature_until_the_end_step() {
    let mut g = game2();
    let t = put(&mut g, 0, "Identity Thief");
    let elf = put(&mut g, 1, "Fire Elemental");
    attack(&mut g, &[t], 1);
    run(&mut g, yes_pick(vec![on(elf)]));
    assert_eq!(obj(&g, elf).zone, Zone::Exile);
    assert_eq!((g.def_of(t).name.as_str(), g.power(t)), ("Fire Elemental", 5));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 35);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (obj(&g, elf).zone, obj(&g, elf).controller),
        (Zone::Battlefield, 1)
    );
    assert_eq!(g.def_of(t).name, "Identity Thief");
}

// ------------------------------------------------------------------------ entering as a copy

#[test]
fn deceptive_frostkite_copies_a_big_creature_of_yours() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let small = put(&mut g, 0, "Swab Goblin");
    let theirs = put(&mut g, 1, "Highborn Vampire");
    let c = hand(&mut g, 0, "Deceptive Frostkite");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(small)) && !l.contains(&Action::Pick(theirs)));
        Action::Pick(elf)
    });
    assert_eq!((g.def_of(c).name.as_str(), g.power(c)), ("Fire Elemental", 5));
    assert!(has(&g, c, "Dragon") && has(&g, c, "Elemental") && g.keywords(c).has(Keywords::FLYING));
    // Itself, when declined; and the card is itself again off the battlefield.
    g.move_card(c, Zone::Hand);
    assert_eq!(g.def_of(c).name, "Deceptive Frostkite");
    act(&mut g, Action::Cast(c));
    run(&mut g, no_or_first);
    assert_eq!(
        (g.def_of(c).name.as_str(), g.power(c)),
        ("Deceptive Frostkite", 1)
    );
}

#[test]
fn malleable_impostor_copies_an_opponents_creature() {
    let mut g = game_with(4, 9);
    let mine = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 2, "Highborn Vampire");
    let c = hand(&mut g, 0, "Malleable Impostor");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(mine)));
        Action::Pick(theirs)
    });
    assert_eq!((g.def_of(c).name.as_str(), g.power(c)), ("Highborn Vampire", 4));
    for s in ["Vampire", "Faerie", "Shapeshifter"] {
        assert!(has(&g, c, s), "{s}");
    }
    assert!(g.keywords(c).has(Keywords::FLYING));
    // A copy of the copy has the exceptions too (CR 707.9b), by another lane's effect as well.
    let legion = hand(&mut g, 0, "Clone Legion");
    cast_with(&mut g, legion, pick(vec![Target::Player(0)]));
    let t = tokens(&g, 0, "Highborn Vampire")[0];
    assert!(has(&g, t, "Faerie") && g.keywords(t).has(Keywords::FLYING));
    let quasi = hand(&mut g, 0, "Quantum Misalignment");
    cast_with(&mut g, quasi, pick(vec![on(c)]));
    let all = tokens(&g, 0, "Highborn Vampire");
    assert_eq!(all.len(), 2);
    assert!(all
        .iter()
        .all(|&t| has(&g, t, "Faerie") && g.keywords(t).has(Keywords::FLYING)));
}

#[test]
fn synth_infiltrator_is_an_artifact_and_gets_the_enters_trigger() {
    let mut g = game2();
    let rager = put(&mut g, 1, "Phyrexian Rager");
    let c = hand(&mut g, 0, "Synth Infiltrator");
    let n = g.players[0].hand.len();
    clone_of(&mut g, c, rager);
    let ty = g.types_of(c);
    assert!(ty.artifact && ty.creature && has(&g, c, "Synth") && has(&g, c, "Horror"));
    assert_eq!((g.players[0].hand.len(), life(&g)[0]), (n, 39)); // it drew its card
}

#[test]
fn auton_soldier_has_myriad_at_four_seats() {
    let mut g = multi(4);
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Auton Soldier");
    clone_of(&mut g, c, y);
    assert!(!g.types_of(c).legendary && g.types_of(c).artifact);
    g.objects[c.0 as usize].since_turn = 0;
    attack(&mut g, &[c], 2);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 50);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
    let mut hit: Vec<usize> = t.iter().map(|&x| g.defending_player(x)).collect();
    hit.sort();
    assert_eq!(hit, [1, 3]);
    assert!(t.iter().all(|&x| g.types_of(x).artifact));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 37, 37, 37]);
    assert!(tokens(&g, 0, "Yargle, Goliath of Otaria").is_empty());
}

#[test]
fn copy_land_is_a_land_and_an_enchantment() {
    let mut g = game2();
    let plains = named(&g, 1, "Plains")[0];
    let elf = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Copy Land");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(elf)));
        Action::Pick(plains)
    });
    let ty = g.types_of(c);
    assert!(ty.land && ty.enchantment && g.def_of(c).mana.is_some());
    assert_eq!(g.def_of(c).name, "Plains");
}

#[test]
fn wall_of_stolen_identity_holds_the_copied_creature_while_you_control_it() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Fire Elemental");
    let gob = put(&mut g, 1, "Swab Goblin");
    g.objects[gob.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Wall of Stolen Identity");
    clone_of(&mut g, c, elf);
    assert!(has(&g, c, "Wall") && g.keywords(c).has(Keywords::DEFENDER));
    assert!(obj(&g, elf).tapped && !obj(&g, c).tapped);
    turn_of(&mut g, 4, 1);
    assert!(obj(&g, elf).tapped && !obj(&g, gob).tapped);
    g.move_card(c, Zone::Graveyard);
    turn_of(&mut g, 6, 1);
    assert!(!obj(&g, elf).tapped);
}

#[test]
fn ezri_dax_copies_a_creature_that_died_this_turn() {
    let mut g = game2();
    let old = graveyard(&mut g, 0, "Highborn Vampire");
    let elf = put(&mut g, 0, "Fire Elemental");
    let live = put(&mut g, 0, "Swab Goblin");
    g.objects[elf.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    assert_eq!(obj(&g, elf).zone, Zone::Graveyard);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let c = hand(&mut g, 0, "Ezri Dax, Newly Joined");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(old)) && !l.contains(&Action::Pick(live)));
        Action::Pick(elf)
    });
    assert_eq!(
        (g.def_of(c).name.as_str(), g.power(c)),
        ("Ezri Dax, Newly Joined", 5)
    );
    assert!(g.types_of(c).legendary && has(&g, c, "Trill") && has(&g, c, "Elemental"));
    assert_eq!(obj(&g, elf).zone, Zone::Graveyard);
}

#[test]
fn a_clone_that_enters_without_being_cast_is_asked_too() {
    let mut g = game2();
    let rager = put(&mut g, 1, "Phyrexian Rager");
    let c = graveyard(&mut g, 0, "Synth Infiltrator");
    g.move_card(c, Zone::Battlefield);
    let n = g.players[0].hand.len();
    act(&mut g, Action::PassPriority);
    assert_eq!(obj(&g, c).zone, Zone::Battlefield);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(rager)) {
            Action::Pick(rager)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(c).name, "Phyrexian Rager");
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn a_copys_own_dies_trigger_works_as_the_copy() {
    // Sphinx's "when this creature dies" on a clone: the card isn't a token, so a copy comes back.
    let mut g = game2();
    let s = put(&mut g, 1, "Sphinx of False Conclusions");
    let c = hand(&mut g, 0, "Synth Infiltrator");
    clone_of(&mut g, c, s);
    g.objects[c.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(obj(&g, c).zone, Zone::Graveyard);
    assert_eq!(g.def_of(c).name, "Synth Infiltrator");
    let t = tokens(&g, 0, "Sphinx of False Conclusions");
    assert_eq!(t.len(), 1);
    assert!(g.types_of(t[0]).artifact); // with the clone's exceptions
}

#[test]
fn the_latest_copy_effect_wins_and_the_older_shows_again() {
    // Shapesharer's (until your next turn), then Mirrorweave's (until end of turn) over it.
    let mut g = game2();
    let s = put(&mut g, 0, "Shapesharer");
    let elf = put(&mut g, 1, "Fire Elemental");
    let gob = put(&mut g, 1, "Swab Goblin");
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::Target(on(s)));
    act(&mut g, Action::Target(on(elf)));
    settle(&mut g);
    let c = hand(&mut g, 0, "Mirrorweave");
    cast_with(&mut g, c, pick(vec![on(gob)]));
    assert_eq!(g.def_of(s).name, "Swab Goblin");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(s).name, "Fire Elemental");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.def_of(s).name, "Shapesharer");
}

// ------------------------------------------------------------------ the hooks, for existing cards

#[test]
fn existing_cards_are_unchanged_at_every_hook() {
    // No card of this lane is in the game: its flags stay off, and other lanes' copies, enters,
    // dies and discard triggers work as they did.
    let mut g = game2();
    let vamp = put(&mut g, 1, "Highborn Vampire");
    let elf = put(&mut g, 0, "Fire Elemental");
    // A clone enters as a copy, is copied by a token spell, and is its own card once it's gone.
    let clone = hand(&mut g, 0, "Progenitor Mimic");
    clone_of(&mut g, clone, vamp);
    assert_eq!(g.def_of(clone).name, "Highborn Vampire");
    let q = hand(&mut g, 0, "Quantum Misalignment");
    cast_with(&mut g, q, pick(vec![on(clone)]));
    assert_eq!(tokens(&g, 0, "Highborn Vampire").len(), 1);
    g.objects[clone.0 as usize].damage = 50;
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(obj(&g, clone).zone, Zone::Graveyard);
    assert_eq!(g.def_of(clone).name, "Progenitor Mimic");
    // Until end of turn, and the discard hook.
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let shift = put(&mut g, 0, "Mirage Mirror");
    act(&mut g, Action::Activate(shift, 0));
    run(&mut g, pick(vec![on(elf)]));
    assert_eq!(g.def_of(shift).name, "Fire Elemental");
    let card = hand(&mut g, 0, "Swab Goblin");
    g.move_card(card, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(shift).name, "Mirage Mirror");
    turn_of(&mut g, 5, 0);
    assert!(!g.w3cc.on && g.w3cc.forms.is_empty());
    assert!(g.objects.iter().all(|o| o.w3cc == Default::default()));
}

// -------------------------------------------------------------------------- copies of spells

/// Every answer a target of `want` in turn (each used once), `No` to a yes/no, else the first.
fn in_turn(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(want.next().expect("another target")),
        _ => no_or_first(g),
    }
}

#[test]
fn arcane_bombardment_casts_a_copy_of_each_card_it_has_exiled() {
    let mut g = game2();
    put(&mut g, 0, "Arcane Bombardment");
    let shock = graveyard(&mut g, 0, "Shock");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let elf = graveyard(&mut g, 0, "Fire Elemental");
    let d = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(d));
    // The first spell: the only instant or sorcery card in your graveyard is exiled, and its copy
    // may be cast free.
    let mut cast = 0;
    let mut answer = |g: &Game| {
        let l = g.legal_actions();
        if let Some(&a) = l.iter().find(|a| matches!(a, Action::Cast(_))) {
            cast += 1;
            return a;
        }
        pick(vec![Target::Player(1)])(g)
    };
    run(&mut g, &mut answer);
    assert_eq!(obj(&g, shock).zone, Zone::Exile);
    assert_eq!(obj(&g, theirs).zone, Zone::Graveyard);
    assert_eq!(obj(&g, elf).zone, Zone::Graveyard);
    assert_eq!((cast, life(&g)[1]), (1, 38));
    // The second spell this turn does nothing.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 35);
    // Next turn: one of Divination and Bolt is exiled too, and both exiled cards are copied.
    turn_of(&mut g, 5, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    let mut answer = |g: &Game| {
        let l = g.legal_actions();
        let copy = l.iter().find(|a| matches!(a, Action::Cast(_)));
        copy.copied().unwrap_or_else(|| pick(vec![Target::Player(1)])(g))
    };
    run(&mut g, &mut answer);
    let exiled = g
        .objects
        .iter()
        .filter(|o| o.zone == Zone::Exile && !o.card_copy)
        .count();
    assert_eq!(exiled, 2);
    assert!(life(&g)[1] <= 35 - 3 - 2);
}

#[test]
fn double_vision_copies_the_first_spell_of_each_turn() {
    let mut g = game_n(4);
    put(&mut g, 0, "Double Vision");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, in_turn(vec![Target::Player(1), Target::Player(2)]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, in_turn(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 37, 37, 37]);
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt"); // an opponent's isn't copied
    act(&mut g, Action::Cast(bolt));
    run(&mut g, in_turn(vec![Target::Player(0)]));
    assert_eq!(life(&g)[0], 37);
}

#[test]
fn thunderclap_drake_copies_the_next_spell_per_commander_cast() {
    let mut g = game2();
    let drake = put(&mut g, 0, "Thunderclap Drake");
    g.commander_casts = Default::default();
    g.commander_casts[0] = 2;
    g.commander_casts[1] = 5;
    act(&mut g, Action::Activate(drake, 0));
    settle(&mut g);
    assert_eq!(obj(&g, drake).zone, Zone::Graveyard);
    for want in [40 - 9, 40 - 12] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
        assert_eq!(life(&g)[1], want);
    }
    // The discount: Divination costs {1}{U}.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Thunderclap Drake");
    let d = hand(&mut g, 0, "Divination");
    put(&mut g, 0, "Island");
    assert!(!g.legal_actions().contains(&Action::Cast(d)));
    put(&mut g, 0, "Island");
    assert!(g.legal_actions().contains(&Action::Cast(d)));
}

#[test]
fn fury_storm_copies_itself_and_a_spell() {
    let mut g = game2();
    g.commander_casts[0] = 1;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let storm = hand(&mut g, 0, "Fury Storm");
    act(&mut g, Action::Cast(storm));
    // Fury Storm and its copy each copy the Bolt: three Bolts.
    run(&mut g, pick(vec![on(bolt), Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 9);
}

#[test]
fn echo_storm_copies_artifacts_per_commander_cast() {
    let mut g = game2();
    g.commander_casts[0] = 2;
    let a = put(&mut g, 0, "Sky Diamond");
    let b = put(&mut g, 1, "Moss Diamond");
    let c = hand(&mut g, 0, "Echo Storm");
    act(&mut g, Action::Cast(c));
    run(&mut g, in_turn(vec![on(a), on(b), on(b)]));
    assert_eq!(tokens(&g, 0, "Sky Diamond").len(), 1);
    assert_eq!(tokens(&g, 0, "Moss Diamond").len(), 2);
}

#[test]
fn empyrial_storm_makes_an_angel_per_copy() {
    for casts in [0, 3] {
        let mut g = game2();
        g.commander_casts[0] = casts;
        let c = hand(&mut g, 0, "Empyrial Storm");
        cast_with(&mut g, c, first);
        let t = tokens(&g, 0, "Angel");
        assert_eq!(t.len(), 1 + casts as usize);
        assert_eq!((g.power(t[0]), g.keywords(t[0]).has(Keywords::FLYING)), (4, true));
    }
}

#[test]
fn hatut_zeraze_strike_forces_copies_are_tokens_that_enter() {
    let mut g = game2();
    g.commander_casts[0] = 1;
    let a = put(&mut g, 1, "Sky Diamond");
    let b = put(&mut g, 1, "Moss Diamond");
    let c = hand(&mut g, 0, "Hatut Zeraze Strike Force");
    act(&mut g, Action::Cast(c));
    run(&mut g, in_turn(vec![on(a), on(b)]));
    assert_eq!(named(&g, 0, "Hatut Zeraze Strike Force").len(), 2);
    assert_eq!(tokens(&g, 0, "Hatut Zeraze Strike Force").len(), 1);
    assert_eq!(obj(&g, a).zone, Zone::Graveyard);
    assert_eq!(obj(&g, b).zone, Zone::Graveyard);
}

#[test]
fn photon_blast_barrage_is_copied_x_times() {
    let mut g = game2();
    let a = put(&mut g, 1, "Swab Goblin");
    let b = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Photon Blast Barrage");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, in_turn(vec![on(a), on(b), on(b), on(a)]));
    assert_eq!(obj(&g, a).zone, Zone::Graveyard);
    assert_eq!(obj(&g, b).damage, 2);
}

/// `card` in exile, which `p` may play this turn.
fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Exile);
    g.objects[id.0 as usize].playable = Some((p, u32::MAX));
    id
}

#[test]
fn double_down_copies_outlaw_spells_into_tokens() {
    let mut g = game2();
    put(&mut g, 0, "Double Down");
    let ghost = hand(&mut g, 0, "Ghost, Spectral Saboteur"); // a Rogue
    cast_with(&mut g, ghost, first);
    // The legend rule takes one of the two.
    assert_eq!(g.objects.iter().filter(|o| o.copy_token).count(), 1);
    let elf = hand(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, elf, first);
    assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    // No copy is left on the stack once it's a token.
    assert!(!g.objects.iter().any(|o| o.zone == Zone::Stack));
}

#[test]
fn owlin_spiralmancer_copies_the_first_x_spell_with_its_x() {
    let mut g = game2();
    put(&mut g, 0, "Owlin Spiralmancer");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, yes_pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37); // no {X}
    let h = hand(&mut g, 0, "Mistcutter Hydra");
    act(&mut g, Action::CastX(h, 3));
    run(&mut g, yes_or_first);
    let t = tokens(&g, 0, "Mistcutter Hydra");
    assert_eq!(t.len(), 1);
    assert_eq!((obj(&g, t[0]).counters, obj(&g, h).counters), (3, 3));
    let h = hand(&mut g, 0, "Mistcutter Hydra");
    act(&mut g, Action::CastX(h, 2));
    run(&mut g, yes_or_first);
    assert_eq!(tokens(&g, 0, "Mistcutter Hydra").len(), 1); // the second {X} spell
}

#[test]
fn sevinne_copies_the_first_spell_from_your_graveyard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sevinne, the Chronoclasm");
    let n = g.players[0].hand.len();
    let t = hand(&mut g, 0, "Think Twice");
    cast_with(&mut g, t, first); // from hand: one card
    assert_eq!(g.players[0].hand.len(), n + 1);
    for more in [2, 1] {
        let n = g.players[0].hand.len();
        let t = graveyard(&mut g, 0, "Think Twice");
        act(&mut g, Action::CastFlashback(t));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), n + more);
    }
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![on(s)]));
    assert_eq!((obj(&g, s).zone, obj(&g, s).damage), (Zone::Battlefield, 0));
}

#[test]
fn nalfeshnee_copies_spells_cast_from_exile() {
    let mut g = game2();
    put(&mut g, 0, "Nalfeshnee");
    let bolt = exiled(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
    let elf = exiled(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, elf, first);
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::HASTE) && !g.keywords(elf).has(Keywords::HASTE));
    // What it gained isn't copied.
    let q = hand(&mut g, 0, "Quantum Misalignment");
    cast_with(&mut g, q, pick(vec![on(t[0])]));
    let all = tokens(&g, 0, "Fire Elemental");
    assert_eq!(all.len(), 2);
    assert_eq!(
        all.iter()
            .filter(|&&x| g.keywords(x).has(Keywords::HASTE))
            .count(),
        1
    );
    // From hand: not copied.
    let gob = hand(&mut g, 0, "Swab Goblin");
    cast_with(&mut g, gob, first);
    assert!(tokens(&g, 0, "Swab Goblin").is_empty());
    turn_of(&mut g, 4, 1);
    assert!(!named(&g, 0, "Fire Elemental").contains(&t[0]));
    assert_eq!(named(&g, 0, "Fire Elemental").len(), 2);
}

#[test]
fn zada_copies_for_each_other_creature_the_spell_could_target() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zada, Hedron Grinder");
    let a = put(&mut g, 0, "Fire Elemental");
    let b = put(&mut g, 0, "Swab Goblin");
    let theirs = put(&mut g, 1, "Highborn Vampire");
    let before: Vec<i32> = [z, a, b, theirs].iter().map(|&x| g.power(x)).collect();
    let c = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, c, pick(vec![on(z)]));
    let after: Vec<i32> = [z, a, b, theirs].iter().map(|&x| g.power(x)).collect();
    assert_eq!(after, [before[0] + 3, before[1] + 3, before[2] + 3, before[3]]);
    // Not when it targets another creature.
    let c = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, c, pick(vec![on(a)]));
    assert_eq!((g.power(a), g.power(b)), (before[1] + 6, before[2] + 3));
}

#[test]
fn mirrorwing_dragon_copies_for_the_caster_at_four_seats() {
    let mut g = game_n(4);
    let d = put(&mut g, 0, "Mirrorwing Dragon");
    let mine = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 2, "Fire Elemental");
    let other = put(&mut g, 3, "Fire Elemental");
    turn_of(&mut g, 5, 2);
    let c = hand(&mut g, 2, "Giant Growth");
    cast_with(&mut g, c, pick(vec![on(d)]));
    let p: Vec<i32> = [d, mine, theirs, other].iter().map(|&x| g.power(x)).collect();
    assert_eq!(p, [7, 5, 8, 5]);
}

#[test]
fn radiate_copies_for_each_other_permanent_or_player() {
    let mut g = game_n(4);
    let a = put(&mut g, 1, "Fire Elemental");
    let b = put(&mut g, 3, "Fire Elemental");
    // Growth's targets are creatures only; Bolt's players too.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    let r = hand(&mut g, 0, "Radiate");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![on(bolt)]));
    assert_eq!(life(&g), [37, 37, 37, 37]);
    assert_eq!((obj(&g, a).damage, obj(&g, b).damage), (3, 3));
}

#[test]
fn increasing_vengeance_copies_twice_from_the_graveyard() {
    for from_graveyard in [false, true] {
        let mut g = game2();
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        let v = if from_graveyard {
            graveyard(&mut g, 0, "Increasing Vengeance")
        } else {
            hand(&mut g, 0, "Increasing Vengeance")
        };
        let cast = if from_graveyard {
            Action::CastFlashback(v)
        } else {
            Action::Cast(v)
        };
        act(&mut g, cast);
        run(&mut g, pick(vec![on(bolt), Target::Player(1)]));
        assert_eq!(life(&g)[1], if from_graveyard { 31 } else { 34 });
    }
}

#[test]
fn kitsa_copies_only_with_power_three() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kitsa, Otterball Elite");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!g.legal_actions().contains(&Action::Activate(k, 1)));
    let growth = hand(&mut g, 0, "Giant Growth"); // prowess twice, and +3/+3
    act(&mut g, Action::Cast(growth));
    act(&mut g, Action::Target(on(k)));
    while !g.legal_actions().contains(&Action::Activate(k, 1)) {
        assert!(!g.items.is_empty());
        act(&mut g, Action::PassPriority);
    }
    assert!(g.power(k) >= 3);
    act(&mut g, Action::Activate(k, 1));
    run(&mut g, pick(vec![on(bolt), Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn bygone_marvels_is_copied_twice_with_eight_permanent_cards() {
    for n in [7, 8] {
        let mut g = game2();
        let cards: Vec<ObjId> = (0..n).map(|_| graveyard(&mut g, 0, "Plains")).collect();
        graveyard(&mut g, 0, "Shock");
        let c = hand(&mut g, 0, "Bygone Marvels");
        act(&mut g, Action::Cast(c));
        run(&mut g, in_turn(vec![on(cards[0]), on(cards[1]), on(cards[2])]));
        let back = cards.iter().filter(|&&x| obj(&g, x).zone == Zone::Hand).count();
        assert_eq!(back, if n == 8 { 3 } else { 1 });
        assert_eq!(obj(&g, c).zone, Zone::Exile);
    }
}

/// Casts everything a free-cast window offers, aiming at `t`; else as `yes_or_first`.
fn cast_free_at(t: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let copy = l.iter().find(|a| matches!(a, Action::Cast(_)));
        match (g.pending, copy) {
            (Pending::FreeCast(_), Some(&a)) => a,
            _ if l.contains(&Action::Target(t)) => Action::Target(t),
            _ => yes_or_first(g),
        }
    }
}

#[test]
fn eye_of_the_storm_gives_each_caster_every_exiled_card_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Eye of the Storm");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, cast_free_at(Target::Player(1)));
    assert_eq!(obj(&g, bolt).zone, Zone::Exile);
    assert_eq!(life(&g), [40, 37, 40, 40]); // the copy only
    turn_of(&mut g, 5, 2);
    let shock = hand(&mut g, 2, "Shock");
    act(&mut g, Action::Cast(shock));
    let mut casters = Vec::new();
    let mut f = cast_free_at(Target::Player(3));
    run(&mut g, |g| {
        if let Pending::FreeCast(p) = g.pending {
            casters.push(p);
        }
        f(g)
    });
    assert!(casters.iter().all(|&p| p == 2));
    assert_eq!(obj(&g, shock).zone, Zone::Exile);
    assert_eq!(life(&g), [40, 37, 40, 35]); // both cards' copies
}

#[test]
fn curse_of_echoes_lets_each_other_player_copy_at_four_seats() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let c = hand(&mut g, 0, "Curse of Echoes");
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        // Another player's spell: nothing.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g)[q], 37);
        turn_of(&mut g, 2 + n as u32, q);
        let bolt = hand(&mut g, q, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let mut asked = Vec::new();
        run(&mut g, |g| match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                if p == 1 && n == 4 {
                    Action::No
                } else {
                    Action::Yes
                }
            }
            Pending::ChooseTarget(p) if p != q => Action::Target(Target::Player(q)),
            _ => Action::Target(Target::Player(0)),
        });
        assert_eq!(asked, (0..q).collect::<Vec<_>>());
        assert_eq!(life(&g)[0], 37);
        assert_eq!(life(&g)[q], 37 - 3 * if n == 4 { 2 } else { 1 });
    }
}

#[test]
fn jackal_copies_a_creature_spell_of_its_power() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jackal, Genius Geneticist");
    g.objects[j.0 as usize].counters = 2; // power 3
    let ghost = hand(&mut g, 0, "Ghost, Spectral Saboteur"); // legendary, mana value 3
    cast_with(&mut g, ghost, first);
    let all = named(&g, 0, "Ghost, Spectral Saboteur");
    assert_eq!(all.len(), 2); // no legend rule
    let t = tokens(&g, 0, "Ghost, Spectral Saboteur");
    assert!(t.len() == 1 && !g.types_of(t[0]).legendary);
    assert_eq!(g.power(j), 4);
    let ghost = hand(&mut g, 1, "Ghost, Spectral Saboteur");
    assert_eq!(obj(&g, ghost).zone, Zone::Hand);
    let gob = hand(&mut g, 0, "Swab Goblin"); // mana value 2
    cast_with(&mut g, gob, first);
    assert_eq!((tokens(&g, 0, "Swab Goblin").len(), g.power(j)), (0, 4));
}

#[test]
fn lumarets_favor_is_copied_after_gaining_life() {
    for gained in [0, 1] {
        let mut g = game2();
        let a = put(&mut g, 0, "Fire Elemental");
        let b = put(&mut g, 0, "Swab Goblin");
        g.life_gained_this_turn[0] = gained;
        let c = hand(&mut g, 0, "Lumaret's Favor");
        act(&mut g, Action::Cast(c));
        run(&mut g, in_turn(vec![on(a), on(b)]));
        assert_eq!((g.power(a), g.toughness(a)), (7, 8));
        assert_eq!(g.power(b), if gained > 0 { 4 } else { 2 });
    }
}

#[test]
fn choreographed_sparks_copies_a_spell_or_a_creature_spell() {
    let mut g = game2();
    let elf = hand(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(elf));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let c = hand(&mut g, 0, "Choreographed Sparks");
    act(&mut g, Action::CastModal(c, 2)); // both
    run(&mut g, pick(vec![on(bolt), on(elf), Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
    let t = tokens(&g, 0, "Fire Elemental");
    assert!(t.len() == 1 && g.keywords(t[0]).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(named(&g, 0, "Fire Elemental"), [elf]);
}

#[test]
fn hour_of_eternity_makes_zombies_of_x_cards() {
    let mut g = game_with(2, 6);
    let a = graveyard(&mut g, 0, "Fire Elemental");
    let b = graveyard(&mut g, 0, "Swab Goblin");
    let c = graveyard(&mut g, 0, "Highborn Vampire");
    let theirs = graveyard(&mut g, 1, "Fire Elemental");
    let h = hand(&mut g, 0, "Hour of Eternity");
    act(&mut g, Action::CastX(h, 2));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, in_turn(vec![on(a), on(b)]));
    assert_eq!((obj(&g, a).zone, obj(&g, b).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(obj(&g, c).zone, Zone::Graveyard);
    for name in ["Fire Elemental", "Swab Goblin"] {
        let t = tokens(&g, 0, name);
        assert_eq!(t.len(), 1);
        assert_eq!((g.power(t[0]), g.toughness(t[0])), (4, 4));
        assert_eq!(g.def_of(t[0]).subtypes, ["Zombie"]);
    }
}

#[test]
fn theoretical_duplication_copies_opponents_creatures_this_turn_at_four_seats() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Theoretical Duplication");
    cast_with(&mut g, c, first);
    for (p, name) in [(0, "Swab Goblin"), (2, "Fire Elemental"), (3, "Highborn Vampire")] {
        let x = hand(&mut g, p, name);
        g.move_card(x, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, name).len(), usize::from(p != 0), "{name}");
    }
    assert!((1..4).all(|p| g.permanents(p).all(|x| !g.is_token(x))));
    turn_of(&mut g, 4, 1);
    let x = hand(&mut g, 2, "Fire Elemental");
    g.move_card(x, Zone::Battlefield);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 1); // that turn only
}

#[test]
fn bramble_sovereign_gives_the_token_to_the_creatures_controller() {
    let mut g = game_n(4);
    put(&mut g, 0, "Bramble Sovereign");
    for (p, name) in [(0, "Swab Goblin"), (2, "Fire Elemental")] {
        let x = hand(&mut g, p, name);
        g.move_card(x, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        run(&mut g, yes_or_first);
        for q in 0..4 {
            assert_eq!(tokens(&g, q, name).len(), usize::from(p == q), "{name} {q}");
        }
    }
}

#[test]
fn multiversal_incursion_copies_your_nontoken_creatures() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let gob = put(&mut g, 0, "Swab Goblin");
    token_of(&mut g, 0, gob);
    put(&mut g, 1, "Highborn Vampire");
    let c = hand(&mut g, 0, "Multiversal Incursion");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Swab Goblin").len(), 2);
    let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
    assert!(t.len() == 1 && !g.types_of(t[0]).legendary);
    assert_eq!(obj(&g, y).zone, Zone::Battlefield);
    assert!(named(&g, 0, "Highborn Vampire").is_empty());
}

#[test]
fn saheelis_artistry_copies_an_artifact_and_a_creature() {
    let mut g = game2();
    let d = put(&mut g, 1, "Sky Diamond");
    let elf = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Saheeli's Artistry");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, in_turn(vec![on(d), on(elf)]));
    assert_eq!(tokens(&g, 0, "Sky Diamond").len(), 1);
    let t = tokens(&g, 0, "Fire Elemental");
    assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature);
}

#[test]
fn ember_island_production_makes_a_hero_or_a_coward() {
    let mut g = game_with(4, 6);
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let elf = put(&mut g, 2, "Fire Elemental");
    for (mode, x, name, sub, n) in [
        (0, y, "Yargle, Goliath of Otaria", "Hero", 4),
        (1, elf, "Fire Elemental", "Coward", 2),
    ] {
        let c = hand(&mut g, 0, "Ember Island Production");
        act(&mut g, Action::CastModal(c, mode));
        assert_eq!(object_targets(&g), [x]);
        run(&mut g, pick(vec![on(x)]));
        let t = tokens(&g, 0, name);
        assert_eq!((t.len(), g.power(t[0]), g.toughness(t[0])), (1, n, n));
        assert!(has(&g, t[0], sub) && !g.types_of(t[0]).legendary);
    }
}

#[test]
fn flamerush_rider_copies_another_attacker_until_end_of_combat() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let r = put(&mut g, 0, "Flamerush Rider");
        let elf = put(&mut g, 0, "Fire Elemental");
        put(&mut g, 0, "Highborn Vampire"); // stays home
        put(&mut g, q, "Swab Goblin");
        attack(&mut g, &[r, elf], q);
        assert_eq!(object_targets(&g), [elf]);
        while !matches!(g.pending, Pending::DeclareBlockers(_)) {
            let l = g.legal_actions();
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ if l.contains(&Action::ChoosePlayer(q)) => Action::ChoosePlayer(q),
                _ => l[0],
            };
            act(&mut g, a);
        }
        let t = tokens(&g, 0, "Fire Elemental");
        assert!(t.len() == 1 && obj(&g, t[0]).tapped && attackers(&g).contains(&t[0]));
        advance(&mut g, |g| g.step == Step::Main2);
        assert!(tokens(&g, 0, "Fire Elemental").is_empty());
        for p in 1..n {
            assert_eq!(life(&g)[p], if p == q { 40 - 3 - 5 - 5 } else { 40 });
        }
    }
    // Dash: haste, and back to hand at the end step.
    let mut g = game2();
    let r = hand(&mut g, 0, "Flamerush Rider");
    act(&mut g, Action::CastAlternative(r));
    settle(&mut g);
    assert!(g.keywords(r).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(obj(&g, r).zone, Zone::Hand);
}

#[test]
fn mirror_universe_intrusion_copies_one_or_all_at_four_seats() {
    for kicked in [false, true] {
        let mut g = game_with(4, 9);
        let elf = put(&mut g, 2, "Fire Elemental");
        put(&mut g, 2, "Swab Goblin");
        put(&mut g, 3, "Highborn Vampire");
        let c = hand(&mut g, 0, "Mirror Universe Intrusion");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            },
        );
        assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
        run(&mut g, pick(vec![on(elf), Target::Player(2)]));
        let t = tokens(&g, 0, "Fire Elemental");
        assert!(t.len() == 1 && g.keywords(t[0]).has(Keywords::MENACE));
        assert_eq!(tokens(&g, 0, "Swab Goblin").len(), usize::from(kicked));
        assert!(tokens(&g, 0, "Highborn Vampire").is_empty());
    }
}

#[test]
fn waxen_shapethief_copies_your_artifact_or_creature() {
    let mut g = game2();
    let d = put(&mut g, 0, "Sky Diamond");
    let theirs = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Waxen Shapethief");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(theirs)));
        Action::Pick(d)
    });
    assert_eq!(g.def_of(c).name, "Sky Diamond");
    assert!(g.types_of(c).artifact && !g.types_of(c).creature);
}

#[test]
fn kimahri_taps_a_creature_and_becomes_it_with_its_own_ability() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kimahri, Valiant Guardian");
    let elf = put(&mut g, 1, "Fire Elemental");
    attack_step(&mut g, elf);
    assert!(obj(&g, elf).tapped);
    assert_eq!(g.def_of(k).name, "Kimahri, Valiant Guardian");
    assert_eq!((g.power(k), obj(&g, k).counters), (6, 1));
    assert!(g.keywords(k).has(Keywords::VIGILANCE));
    turn_of(&mut g, 5, 0);
    attack_step(&mut g, elf);
    assert_eq!((g.power(k), obj(&g, k).counters), (7, 2));
}

#[test]
fn ancestral_communion_is_copied_while_you_control_your_commander() {
    for commander in [false, true] {
        let mut g = game2();
        let a = graveyard(&mut g, 0, "Fire Elemental");
        let b = graveyard(&mut g, 0, "Plains");
        let shock = graveyard(&mut g, 0, "Shock");
        if commander {
            let own = |o: &&bolt_core::game::Object| o.zone == Zone::Command && o.owner == 0;
            let c = g.objects.iter().find(own).expect("a commander").id;
            g.move_card(c, Zone::Battlefield);
        }
        let c = hand(&mut g, 0, "Ancestral Communion");
        act(&mut g, Action::Cast(c));
        assert!(!object_targets(&g).contains(&shock));
        act(&mut g, Action::Target(on(a)));
        if commander {
            let c = named(&g, 0, "Bello, Bard of the Brambles")[0];
            g.move_card(c, Zone::Hand); // gone in response: it was cast while you had it
        }
        run(&mut g, in_turn(vec![on(b)]));
        assert_eq!(obj(&g, a).zone, Zone::Hand);
        let want = if commander { Zone::Hand } else { Zone::Graveyard };
        assert_eq!(obj(&g, b).zone, want);
    }
}

#[test]
fn donal_copies_one_flying_creature_spell_each_turn() {
    let mut g = game2();
    put(&mut g, 0, "Donal, Herald of Wings");
    let elf = hand(&mut g, 0, "Fire Elemental"); // no flying
    cast_with(&mut g, elf, yes_or_first);
    assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    for _ in 0..2 {
        let s = hand(&mut g, 0, "Sphinx of False Conclusions");
        cast_with(&mut g, s, yes_or_first);
        let t = tokens(&g, 0, "Sphinx of False Conclusions");
        assert_eq!((t.len(), g.power(t[0]), g.toughness(t[0])), (1, 1, 1));
        assert!(has(&g, t[0], "Spirit") && has(&g, t[0], "Sphinx") && g.keywords(t[0]).has(Keywords::FLYING));
    }
}

#[test]
fn a_copied_kicked_or_cloning_creature_spell_keeps_its_choices() {
    // A copy of a clone spell wasn't cast, and still may enter as a copy (CR 707.10f).
    let mut g = game2();
    put(&mut g, 0, "Donal, Herald of Wings");
    let bird = put(&mut g, 1, "Sphinx of False Conclusions");
    let c = hand(&mut g, 0, "Malleable Impostor"); // flash, flying
    assert!(g.def_of(c).keywords.has(Keywords::FLYING));
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        let of = Action::Pick(bird);
        if l.contains(&of) {
            of
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(c).name, "Sphinx of False Conclusions");
    assert_eq!(tokens(&g, 0, "Sphinx of False Conclusions").len(), 1);
}

/// Plays the combat out (no blocks), answering with `f`, to the second main phase.
fn finish_combat(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn bloodthirsty_adversary_counts_its_payments_and_casts_that_many_copies() {
    let mut g = game_with(2, 6);
    let a = hand(&mut g, 0, "Bloodthirsty Adversary");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let shock = graveyard(&mut g, 0, "Shock");
    let big = graveyard(&mut g, 0, "Clone Legion"); // mana value 9
    let theirs = graveyard(&mut g, 1, "Shock");
    act(&mut g, Action::Cast(a));
    let mut paid = 0;
    let mut free = cast_free_at(Target::Player(1));
    let mut want = vec![on(shock), on(bolt)];
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::MayPay { .. })) {
            paid += 1;
            return if paid <= 2 { Action::Yes } else { Action::No };
        }
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(on(big))) && !l.contains(&Action::Target(on(theirs))));
        if want.last().is_some_and(|&t| l.contains(&Action::Target(t))) {
            return Action::Target(want.pop().expect("a target"));
        }
        free(g)
    });
    assert_eq!(paid, 3);
    assert_eq!(obj(&g, a).counters, 2);
    assert_eq!(
        (obj(&g, bolt).zone, obj(&g, shock).zone),
        (Zone::Exile, Zone::Exile)
    );
    assert_eq!(life(&g)[1], 40 - 3 - 2);
    // Not paid at all: nothing happens.
    let mut g = game2();
    let a = hand(&mut g, 0, "Bloodthirsty Adversary");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, a, no_or_first);
    assert_eq!((obj(&g, a).counters, obj(&g, bolt).zone), (0, Zone::Graveyard));
}

#[test]
fn sword_of_wealth_and_power_protects_and_copies_the_next_spell_at_four_seats() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Sword of Wealth and Power");
    let elf = put(&mut g, 0, "Fire Elemental");
    let other = put(&mut g, 0, "Swab Goblin");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![on(elf)]));
    assert_eq!((g.power(elf), g.toughness(elf)), (7, 6));
    // Protection from instants: only the other creature can be hit.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&other) && !object_targets(&g).contains(&elf));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 40, 37]); // not copied yet
    attack(&mut g, &[elf], 2);
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 40, 33, 37]);
    assert_eq!(named(&g, 0, "Treasure").len(), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 33, 31]); // twice
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g)[3], 28); // the next one only
}

#[test]
fn an_unequipped_creature_is_not_protected_from_instants() {
    let mut g = game2();
    put(&mut g, 0, "Sword of Wealth and Power");
    let elf = put(&mut g, 0, "Fire Elemental");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&elf));
}

#[test]
fn impostor_syndrome_copies_each_nontoken_creature_that_hits_a_player() {
    let mut g = multi(4);
    put(&mut g, 0, "Impostor Syndrome");
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let gob = put(&mut g, 0, "Swab Goblin");
    let t = token_of(&mut g, 0, gob);
    attack(&mut g, &[y, t], 2);
    finish_combat(&mut g, first);
    let made = tokens(&g, 0, "Yargle, Goliath of Otaria");
    assert!(made.len() == 1 && !g.types_of(made[0]).legendary);
    assert_eq!(obj(&g, y).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Swab Goblin").len(), 1); // a token's hit doesn't count
    assert!((1..4).all(|p| tokens(&g, p, "Yargle, Goliath of Otaria").is_empty()));
}

#[test]
fn phantom_steed_attacks_with_a_copy_of_the_exiled_card() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let elf = put(&mut g, 0, "Fire Elemental");
        let h = hand(&mut g, 0, "Phantom Steed");
        cast_with(&mut g, h, pick(vec![on(elf)]));
        assert_eq!(obj(&g, elf).zone, Zone::Exile);
        turn_of(&mut g, 3 + n as u32, 0);
        attack(&mut g, &[h], q);
        let mut illusion = false;
        while g.step != Step::Main2 {
            let t = tokens(&g, 0, "Fire Elemental");
            illusion |= t.len() == 1 && has(&g, t[0], "Illusion") && attackers(&g).contains(&t[0]);
            let l = g.legal_actions();
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ if l.contains(&Action::ChoosePlayer(q)) => Action::ChoosePlayer(q),
                _ => l[0],
            };
            act(&mut g, a);
        }
        assert!(illusion && tokens(&g, 0, "Fire Elemental").is_empty());
        for p in 1..n {
            assert_eq!(life(&g)[p], if p == q { 40 - 4 - 5 } else { 40 });
        }
        g.move_card(h, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(obj(&g, elf).zone, Zone::Battlefield);
    }
}

#[test]
fn applied_geometry_makes_a_six_counter_fractal() {
    let mut g = game2();
    let d = put(&mut g, 0, "Sky Diamond");
    let elf = put(&mut g, 0, "Fire Elemental");
    let aura = put(&mut g, 0, "Endless Evil");
    g.objects[aura.0 as usize].attached_to = Some((elf, obj(&g, elf).zcc));
    let c = hand(&mut g, 0, "Applied Geometry");
    act(&mut g, Action::Cast(c));
    let l = object_targets(&g);
    assert!(l.contains(&d) && l.contains(&elf) && !l.contains(&aura));
    run(&mut g, pick(vec![on(d)]));
    let t = tokens(&g, 0, "Sky Diamond");
    assert_eq!((t.len(), g.power(t[0]), g.toughness(t[0])), (1, 6, 6));
    assert!(g.types_of(t[0]).artifact && g.types_of(t[0]).creature && has(&g, t[0], "Fractal"));
}

#[test]
fn shredder_attacks_each_other_opponent_and_halves_their_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Shredder, Shadow Master");
        attack(&mut g, &[s], n - 2 + usize::from(n == 2));
        let mut most = 0;
        while g.step != Step::Main2 {
            let t = tokens(&g, 0, "Shredder, Shadow Master");
            most = most.max(t.len());
            assert!(t.iter().all(|&x| !g.types_of(x).legendary && obj(&g, x).tapped));
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(most, n - 2);
        assert_eq!(named(&g, 0, "Shredder, Shadow Master"), [s]);
        // Five damage, then half of 35, rounded up.
        assert!((1..n).all(|p| life(&g)[p] == 17), "{:?}", life(&g));
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn volrath_copies_a_creature_with_a_counter_until_your_next_turn_at_four_seats() {
    let mut g = game_n(4);
    let v = put(&mut g, 0, "Volrath, the Shapestealer");
    let elf = put(&mut g, 2, "Fire Elemental");
    let gob = put(&mut g, 2, "Swab Goblin");
    attack_step(&mut g, elf);
    assert_eq!(obj(&g, elf).counters, -1);
    advance(&mut g, |g| g.step == Step::Main2);
    act(&mut g, Action::Activate(v, 0));
    assert!(!object_targets(&g).contains(&gob));
    run(&mut g, pick(vec![on(elf)]));
    assert_eq!(g.def_of(v).name, "Fire Elemental");
    assert_eq!((g.power(v), g.toughness(v)), (7, 5));
    assert!(g.legal_actions().contains(&Action::Activate(v, 0))); // it has this ability
    turn_of(&mut g, 6, 3);
    assert_eq!(g.def_of(v).name, "Fire Elemental");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.def_of(v).name, "Volrath, the Shapestealer");
}

#[test]
fn lazav_becomes_a_card_with_mana_value_x_and_can_again() {
    let mut g = game2();
    let z = hand(&mut g, 0, "Lazav, the Multifarious");
    cast_with(&mut g, z, no_or_first);
    let gob = graveyard(&mut g, 0, "Swab Goblin"); // 2
    let elf = graveyard(&mut g, 0, "Fire Elemental"); // 5
    for (card, x, power) in [(gob, 2, 2), (elf, 5, 5)] {
        let a = Action::ActivateX {
            id: z,
            n: 0,
            victim: None,
            x,
        };
        assert!(g.legal_actions().contains(&a), "{:?}", g.legal_actions());
        act(&mut g, a);
        assert_eq!(object_targets(&g), [card]);
        run(&mut g, pick(vec![on(card)]));
        assert_eq!(
            (g.def_of(z).name.as_str(), g.power(z)),
            ("Lazav, the Multifarious", power)
        );
        assert!(g.types_of(z).legendary && obj(&g, card).zone == Zone::Graveyard);
    }
}

#[test]
fn estrids_invocation_copies_an_enchantment_and_may_flicker_to_copy_another() {
    let mut g = game2();
    let a = put(&mut g, 0, "Impostor Syndrome");
    let theirs = put(&mut g, 1, "Double Vision");
    let c = hand(&mut g, 0, "Estrid's Invocation");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::Pick(theirs)));
        Action::Pick(a)
    });
    assert_eq!(g.def_of(c).name, "Impostor Syndrome");
    let d = put(&mut g, 0, "Double Vision");
    let mut flickered = false;
    while (g.turn, g.step) != (5, Step::Draw) {
        let l = g.legal_actions();
        let act_ = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ if l.contains(&Action::Pick(d)) => {
                flickered = true;
                Action::Pick(d)
            }
            _ => yes_or_first(&g),
        };
        act(&mut g, act_);
    }
    assert!(flickered);
    assert_eq!(named(&g, 0, "Double Vision").len(), 2);
}

#[test]
fn osgood_copies_itself_as_it_is_cast_and_its_mana_is_for_artifacts() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Osgood, Operation Double");
    act(&mut g, Action::Cast(o));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(obj(&g, o).zone, Zone::Stack); // the token first
    let t = tokens(&g, 0, "Osgood, Operation Double");
    assert!(t.len() == 1 && !g.types_of(t[0]).legendary);
    settle(&mut g);
    assert_eq!(named(&g, 0, "Osgood, Operation Double").len(), 2);
    // Paradox: both of them, for a spell cast from exile or a graveyard.
    let s = graveyard(&mut g, 0, "Lingering Souls");
    act(&mut g, Action::CastFlashback(s));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Clue").len(), 2);
}

#[test]
fn social_snub_is_copied_only_while_you_control_a_creature_at_four_seats() {
    for mine in [false, true] {
        let mut g = game_n(4);
        if mine {
            put(&mut g, 0, "Swab Goblin");
        }
        for p in 1..4 {
            for _ in 0..3 {
                put(&mut g, p, "Fire Elemental");
            }
        }
        let c = hand(&mut g, 0, "Social Snub");
        cast_with(&mut g, c, yes_or_first);
        let times = if mine { 2 } else { 1 };
        for p in 1..4 {
            assert_eq!(named(&g, p, "Fire Elemental").len(), 3 - times);
            assert_eq!(life(&g)[p], 40 - times as i32);
        }
        assert_eq!(life(&g)[0], 40 + times as i32);
        assert!(named(&g, 0, "Swab Goblin").is_empty());
    }
}

#[test]
fn shaun_makes_an_attacking_synth_and_takes_them_along() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Shaun, Father of Synths");
        let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
        let gob = put(&mut g, 0, "Swab Goblin");
        attack(&mut g, &[y, gob], q);
        assert_eq!(object_targets(&g), [y]);
        finish_combat(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::ChoosePlayer(q)) {
                Action::ChoosePlayer(q)
            } else {
                yes_or_first(g)
            }
        });
        let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
        assert!(t.len() == 1 && has(&g, t[0], "Synth") && g.types_of(t[0]).artifact);
        assert!(!g.types_of(t[0]).legendary && obj(&g, t[0]).tapped);
        for p in 1..n {
            assert_eq!(life(&g)[p], if p == q { 40 - 3 - 3 - 2 } else { 40 });
        }
        g.move_card(s, Zone::Graveyard);
        settle(&mut g);
        assert!(tokens(&g, 0, "Yargle, Goliath of Otaria").is_empty());
        assert_eq!(obj(&g, y).zone, Zone::Battlefield);
    }
}

#[test]
fn muddle_becomes_a_myriad_copy_until_end_of_turn_at_four_seats() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Muddle, the Ever-Changing");
    let elf = put(&mut g, 0, "Fire Elemental");
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Player(1))) || !l.contains(&Action::Target(on(y))));
        match l.contains(&Action::Target(Target::Player(1))) {
            true => Action::Target(Target::Player(1)),
            false => Action::Target(on(elf)),
        }
    });
    assert_eq!(g.def_of(m).name, "Fire Elemental");
    attack(&mut g, &[m], 2);
    finish_combat(&mut g, yes_or_first);
    assert_eq!(life(&g), [40, 40 - 3 - 5, 35, 35]); // myriad
    turn_of(&mut g, 4, 1);
    assert_eq!(g.def_of(m).name, "Muddle, the Ever-Changing");
}

#[test]
fn dominion_infiltration_borrows_x_changelings_for_the_turn_at_four_seats() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Highborn Vampire");
    let a = put(&mut g, 1, "Fire Elemental");
    let b = put(&mut g, 3, "Swab Goblin");
    let c = hand(&mut g, 0, "Dominion Infiltration");
    act(&mut g, Action::CastX(c, 2));
    assert!(!object_targets(&g).contains(&mine));
    run(&mut g, in_turn(vec![on(a), on(b)]));
    for name in ["Fire Elemental", "Swab Goblin"] {
        let t = tokens(&g, 0, name);
        assert_eq!(t.len(), 1);
        assert!(g.has_subtype(t[0], "Sliver") && g.keywords(t[0]).has(Keywords::HASTE));
    }
    turn_of(&mut g, 4, 1);
    assert!(tokens(&g, 0, "Fire Elemental").is_empty() && tokens(&g, 0, "Swab Goblin").is_empty());
}

#[test]
fn the_notary_hobbits_come_in_three_and_make_mana_for_each_halfling() {
    let mut g = game_with(2, 1);
    let h = hand(&mut g, 0, "The Notary Hobbits");
    g.move_card(h, Zone::Battlefield);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    let t = tokens(&g, 0, "The Notary Hobbits");
    assert_eq!((t.len(), named(&g, 0, "The Notary Hobbits").len()), (2, 3));
    turn_of(&mut g, 5, 0);
    // Five lands and {C}{C}{C} from each of the three; one each would be eight mana.
    let w = hand(&mut g, 0, "Skitterbeam Battalion"); // {9}
    assert!(g.legal_actions().contains(&Action::Cast(w)));
}

#[test]
fn fin_fang_foom_copies_a_spell_aimed_at_an_artifact_or_land() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fin Fang Foom");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((life(&g)[1], obj(&g, f).counters), (37, 0));
    let a = put(&mut g, 1, "Sky Diamond");
    let b = put(&mut g, 1, "Mirrorworks");
    let s = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(s));
    run(&mut g, in_turn(vec![on(a), on(b)]));
    assert_eq!(
        (obj(&g, a).zone, obj(&g, b).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(obj(&g, f).counters, 2);
}

#[test]
fn the_sixth_doctor_copies_the_first_historic_spell_each_turn() {
    let mut g = game_with(2, 6);
    put(&mut g, 0, "The Sixth Doctor");
    let gob = hand(&mut g, 0, "Swab Goblin");
    cast_with(&mut g, gob, first);
    assert!(tokens(&g, 0, "Swab Goblin").is_empty()); // not historic
    let y = hand(&mut g, 0, "Yargle, Goliath of Otaria");
    cast_with(&mut g, y, first);
    let t = tokens(&g, 0, "Yargle, Goliath of Otaria");
    assert!(t.len() == 1 && !g.types_of(t[0]).legendary);
    let d = hand(&mut g, 0, "Sky Diamond");
    cast_with(&mut g, d, first);
    assert!(tokens(&g, 0, "Sky Diamond").is_empty()); // once each turn
}

#[test]
fn absorbing_man_becomes_a_permanent_and_stays_a_four_four_at_four_seats() {
    let mut g = game_n(4);
    let m = put(&mut g, 1, "Absorbing Man");
    let d = put(&mut g, 2, "Sky Diamond");
    let elf = put(&mut g, 2, "Fire Elemental");
    let mut f = pick(vec![on(d)]);
    while !(g.turn == 4 && g.step == Step::Main1 && g.def_of(m).types.artifact) {
        assert!(g.turn < 5 && !object_targets(&g).contains(&elf));
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.def_of(m).name, "Absorbing Man");
    assert_eq!((g.power(m), g.toughness(m)), (4, 4));
    assert!(g.types_of(m).legendary && g.types_of(m).creature && has(&g, m, "Villain"));
    assert!(g.keywords(m).has(Keywords::VIGILANCE));
    turn_of(&mut g, 7, 0);
    assert!(g.types_of(m).artifact);
    advance(&mut g, |g| (g.turn, g.step) == (8, Step::Draw));
    assert!(!g.types_of(m).artifact); // its controller's next turn
}

#[test]
fn callidus_assassin_enters_tapped_as_a_copy_and_destroys_the_original() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Fire Elemental");
    let gob = put(&mut g, 1, "Swab Goblin");
    let c = hand(&mut g, 0, "Callidus Assassin");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(on(gob))));
        if l.contains(&Action::Pick(elf)) {
            Action::Pick(elf)
        } else {
            Action::Target(on(elf))
        }
    });
    assert!(g.def_of(c).name == "Fire Elemental" && obj(&g, c).tapped);
    assert_eq!(
        (obj(&g, elf).zone, obj(&g, gob).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn zygon_infiltrator_is_a_copy_while_the_creature_stays_tapped() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zygon Infiltrator");
    let elf = put(&mut g, 1, "Fire Elemental");
    act(&mut g, Action::Activate(z, 0));
    assert_eq!(object_targets(&g), [elf]);
    run(&mut g, pick(vec![on(elf)]));
    assert!(obj(&g, elf).tapped && g.def_of(z).name == "Fire Elemental");
    turn_of(&mut g, 4, 1); // the stun counter goes instead
    assert!(obj(&g, elf).tapped && g.def_of(z).name == "Fire Elemental");
    turn_of(&mut g, 6, 1);
    assert!(!obj(&g, elf).tapped && g.def_of(z).name == "Zygon Infiltrator");
}

#[test]
fn colorstorm_stallion_copies_itself_for_a_five_mana_spell() {
    let mut g = game2();
    let c = put(&mut g, 0, "Colorstorm Stallion");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!((g.power(c), named(&g, 0, "Colorstorm Stallion").len()), (4, 1));
    let s = hand(&mut g, 0, "Multiversal Incursion"); // copies it too
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    let spent = g.def_of(s).cost.mana_value();
    let want = if spent >= 5 { 2 } else { 1 };
    assert_eq!((g.power(c), named(&g, 0, "Colorstorm Stallion").len()), (5, want));
}

#[test]
fn existing_cards_are_unchanged_when_casting_targeting_and_hitting() {
    // The cast, spell-copy, target, protection and combat-damage hooks, with none of this lane's
    // cards in the game.
    let mut g = game2();
    let elf = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Swab Goblin");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    let l = object_targets(&g);
    assert!(l.contains(&elf) && l.contains(&theirs));
    run(&mut g, pick(vec![Target::Player(1)]));
    attack(&mut g, &[elf], 1);
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 40 - 3 - 5]);
    assert!(!g.w3cc.on && g.w3cc.forms.is_empty() && g.triggered.is_empty());
}
