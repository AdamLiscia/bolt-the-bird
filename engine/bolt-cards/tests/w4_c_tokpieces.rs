//! Cards push 4, engine lane "tokpieces". Scripts in src/scripts/w4_c_tokpieces.rs; the engine's
//! part is bolt-core game/w4c_tokpieces.rs. Helpers copied from tests/w3_c_b.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

/// The card number in the pool of the grown token `key`: the one row with its definition.
fn token_number(key: &str) -> usize {
    let want = bolt_cards::scripts::grown_token_def(key).unwrap_or_else(|| panic!("{key}"));
    let defs = &set("CMD").unwrap().defs;
    let same: Vec<usize> = (0..defs.len())
        .filter(|&i| {
            let d = &defs[i];
            d.token
                && d.name == want.name
                && d.colors == want.colors
                && d.mana_ext == want.mana_ext
                && d.triggers.len() == want.triggers.len()
                && (d.power, d.toughness) == (want.power, want.toughness)
        })
        .collect();
    assert_eq!(same.len(), 1, "{key}: {same:?}");
    same[0]
}

fn put_token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, token_number(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Passes to the declaration of attackers of seat `p`.
fn to_attackers(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
}

/// `c`'s attack on `q`, in the form the game offers.
fn attack(g: &Game, c: ObjId, q: usize) -> Action {
    let two = Action::Attack(c);
    if g.legal_actions().contains(&two) {
        two
    } else {
        Action::AttackPlayer(c, q)
    }
}

fn may_finish(g: &Game) -> bool {
    g.legal_actions().contains(&Action::FinishAttacks)
}

#[test]
fn every_lane_tokpieces_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TOKPIECES_SCRIPTED {
        supported(name);
    }
}

#[test]
fn the_tokens_are_as_printed() {
    let defs = &set("CMD").unwrap().defs;
    let red = [false, false, false, true, false];
    for (key, name, sub, pt, colors) in [
        (
            "goblin_1_1_red_attack_each_combat",
            "Goblin",
            "Goblin",
            (1, 1),
            red,
        ),
        (
            "elemental_0_1_red_returns_rekindling_phoenix",
            "Elemental",
            "Elemental",
            (0, 1),
            red,
        ),
        ("pilot_1_1_colorless_crews", "Pilot", "Pilot", (1, 1), [false; 5]),
    ] {
        let d = &defs[token_number(key)];
        assert!(
            d.types.creature && !d.types.artifact && !d.types.legendary,
            "{key}"
        );
        assert_eq!((d.name.as_str(), d.subtypes.join(" ").as_str()), (name, sub));
        assert_eq!(((d.power, d.toughness), d.colors), (pt, colors), "{key}");
        assert!(d.keywords == Keywords::NONE, "{key}");
    }
    let d = &defs[token_number("smoke_blessing")];
    assert!(d.types.enchantment && !d.types.creature && d.aura && d.colors == red);
    assert_eq!(
        (d.name.as_str(), d.subtypes.join(" ").as_str()),
        ("Smoke Blessing", "Aura")
    );
}

#[test]
fn games_without_these_cards_leave_the_hooks_off() {
    let g = multi(4);
    assert!(!g.w4c_tok.rally && !g.w4c_tok.crews && !g.w4c_tok.first_main);
}

#[test]
fn goblin_spymaster_gives_each_opponent_a_goblin_that_makes_their_team_attack() {
    let mut g = multi(4);
    put(&mut g, 0, "Goblin Spymaster");
    let lions = put(&mut g, 2, "Savannah Lions");
    let other = put(&mut g, 1, "Savannah Lions");
    // Its controller's own end step makes nothing; each opponent's makes that player one.
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!((0..4).map(|p| tokens(&g, p, "Goblin").len()).sum::<usize>(), 0);
    // Without a Goblin yet, nobody has to attack.
    to_attackers(&mut g, 1);
    assert!(may_finish(&g));
    advance(&mut g, |g| g.active == 2 && g.step == Step::Main1);
    let count = |g: &Game| (0..4).map(|p| tokens(g, p, "Goblin").len()).collect::<Vec<_>>();
    assert_eq!(count(&g), [0, 1, 0, 0]);
    // Seat 1's Goblin doesn't bind seat 2.
    to_attackers(&mut g, 2);
    assert!(may_finish(&g));
    advance(&mut g, |g| g.active == 3 && g.step == Step::Main1);
    assert_eq!(count(&g), [0, 1, 1, 0]);
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
    assert_eq!(count(&g), [0, 1, 1, 1]);
    // Seat 1's next turn: the Lions and the Goblin both attack, whoever they like.
    to_attackers(&mut g, 1);
    let goblin = tokens(&g, 1, "Goblin")[0];
    assert!(!may_finish(&g), "both must attack");
    let l = g.legal_actions();
    for q in [0, 2, 3] {
        assert!(l.contains(&Action::AttackPlayer(other, q)), "{l:?}");
    }
    act(&mut g, Action::AttackPlayer(other, 3));
    assert!(!may_finish(&g), "the Goblin too");
    act(&mut g, Action::AttackPlayer(goblin, 0));
    assert!(!g.obj(lions).tapped);
}

#[test]
fn the_goblin_binds_a_two_player_opponent_too() {
    let mut g = game2();
    put_token(&mut g, 1, "goblin_1_1_red_attack_each_combat");
    let mine = put(&mut g, 0, "Savannah Lions");
    to_attackers(&mut g, 0);
    assert!(may_finish(&g), "not its opponent's creatures");
    assert!(!g.obj(mine).tapped);
    let theirs = put(&mut g, 1, "Savannah Lions");
    to_attackers(&mut g, 1);
    assert!(!may_finish(&g));
    let goblin = tokens(&g, 1, "Goblin")[0];
    for c in [theirs, goblin] {
        assert!(!may_finish(&g));
        let a = attack(&g, c, 0);
        act(&mut g, a);
    }
}

#[test]
fn rekindling_phoenix_comes_back_for_its_elemental() {
    for n in [2, 4] {
        let mut g = multi(n);
        let phoenix = put(&mut g, 0, "Rekindling Phoenix");
        let lions = graveyard(&mut g, 0, "Savannah Lions");
        let theirs = graveyard(&mut g, 1, "Rekindling Phoenix");
        murder(&mut g, phoenix, first);
        assert_eq!(g.obj(phoenix).zone, Zone::Graveyard);
        let elemental = tokens(&g, 0, "Elemental");
        assert_eq!(elemental.len(), 1);
        assert_eq!((g.power(elemental[0]), g.toughness(elemental[0])), (0, 1));
        advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
        assert_eq!(g.obj(phoenix).zone, Zone::Graveyard, "your upkeep only");
        advance(&mut g, |g| {
            g.active == 0 && (matches!(g.pending, Pending::ChooseTarget(_)) || g.step == Step::Main1)
        });
        assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
        assert_eq!(object_targets(&g), [phoenix], "only your card with that name");
        settle(&mut g);
        assert_eq!(g.obj(phoenix).zone, Zone::Battlefield, "{n} seats");
        assert!(g.keywords(phoenix).has(Keywords::HASTE));
        assert!(tokens(&g, 0, "Elemental").is_empty(), "sacrificed");
        for c in [lions, theirs] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
        // Haste until end of turn.
        advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
        assert!(!g.keywords(phoenix).has(Keywords::HASTE));
    }
}

#[test]
fn rekindling_phoenix_comes_back_even_if_the_elemental_is_killed_in_response() {
    let mut g = multi(4);
    let phoenix = graveyard(&mut g, 0, "Rekindling Phoenix");
    let elemental = put_token(&mut g, 0, "elemental_0_1_red_returns_rekindling_phoenix");
    to_upkeep_target(&mut g, 7, 0);
    act(&mut g, Action::Target(Target::Object(phoenix)));
    assert_eq!(g.items.len(), 1, "its trigger, on the stack");
    murder(&mut g, elemental, first);
    assert!(tokens(&g, 0, "Elemental").is_empty());
    assert_eq!(g.obj(phoenix).zone, Zone::Battlefield);
    assert!(g.keywords(phoenix).has(Keywords::HASTE));
}

#[test]
fn the_elemental_stays_without_a_phoenix_to_return() {
    let mut g = game2();
    put_token(&mut g, 0, "elemental_0_1_red_returns_rekindling_phoenix");
    graveyard(&mut g, 0, "Savannah Lions");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
    assert_eq!(
        tokens(&g, 0, "Elemental").len(),
        1,
        "no target, so it does nothing"
    );
}

#[test]
fn prodigys_prototype_makes_pilots_that_crew_it_alone() {
    let mut g = multi(4);
    let ship = put(&mut g, 0, "Prodigy's Prototype");
    let pilot = put_token(&mut g, 0, "pilot_1_1_colorless_crews");
    let n = g
        .def_of(ship)
        .activated
        .iter()
        .position(|a| a.crew == 2)
        .expect("crew 2");
    assert_eq!(g.power(pilot), 1);
    act(&mut g, Action::ActivateWith(ship, n, pilot));
    settle(&mut g);
    assert!(g.obj(pilot).tapped && g.types_of(ship).creature);
    to_attackers(&mut g, 0);
    let a = attack(&g, ship, 2);
    act(&mut g, a);
    if g.pending == Pending::DeclareAttackers(0) {
        act(&mut g, Action::FinishAttacks);
    }
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Pilot").len(), 2, "one more");
}

#[test]
fn an_attack_without_a_vehicle_makes_no_pilot() {
    let mut g = game2();
    put(&mut g, 0, "Prodigy's Prototype");
    let lions = put(&mut g, 0, "Savannah Lions");
    to_attackers(&mut g, 0);
    let a = attack(&g, lions, 1);
    act(&mut g, a);
    if g.pending == Pending::DeclareAttackers(0) {
        act(&mut g, Action::FinishAttacks);
    }
    settle(&mut g);
    assert!(tokens(&g, 0, "Pilot").is_empty());
}

/// Casts Smoke Spirits' Aid with this X, naming `targets`, then no more.
fn smoke(g: &mut Game, x: u8, targets: &[ObjId]) {
    let aid = hand(g, 0, "Smoke Spirits' Aid");
    act(g, Action::CastX(aid, x));
    let mut left = targets.to_vec();
    run(g, |g| {
        let l = g.legal_actions();
        if let Some(i) = left
            .iter()
            .position(|&c| l.contains(&Action::Target(Target::Object(c))))
        {
            return Action::Target(Target::Object(left.remove(i)));
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert!(left.is_empty(), "not all targeted: {left:?}");
}

#[test]
fn smoke_spirits_aid_burns_the_controller_and_pays_you() {
    for n in [2, 4] {
        let far = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, far, "Savannah Lions");
        let spare = put(&mut g, 1, "Savannah Lions");
        smoke(&mut g, 2, &[mine, theirs]);
        let auras = tokens(&g, 0, "Smoke Blessing");
        assert_eq!(auras.len(), 2, "{n} seats");
        let on = |c: ObjId| {
            auras
                .iter()
                .filter(|&&a| g.obj(a).attached_to.map(|e| e.0) == Some(c))
                .count()
        };
        assert_eq!((on(mine), on(theirs), on(spare)), (1, 1, 0));
        let before = life(&g);
        murder(&mut g, theirs, first);
        let mut want = before.clone();
        want[far] -= 1;
        assert_eq!(life(&g), want, "its controller");
        let treasures: Vec<usize> = (0..n).map(|p| tokens(&g, p, "Treasure").len()).collect();
        assert_eq!(treasures[0], 1, "yours");
        assert_eq!(treasures.iter().sum::<usize>(), 1);
        assert_eq!(tokens(&g, 0, "Smoke Blessing").len(), 1, "the other stays");
        // Your own creature: you take the damage and still get the Treasure.
        murder(&mut g, mine, first);
        want[0] -= 1;
        assert_eq!(life(&g), want);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    }
}

#[test]
fn smoke_spirits_aid_takes_fewer_targets_than_x() {
    let mut g = game2();
    let a = put(&mut g, 1, "Savannah Lions");
    put(&mut g, 1, "Savannah Lions");
    smoke(&mut g, 2, &[a]);
    assert_eq!(tokens(&g, 0, "Smoke Blessing").len(), 1);
}

#[test]
fn smoke_spirits_aid_offers_no_more_targets_than_x() {
    let mut g = multi(4);
    let lions: Vec<ObjId> = (0..3).map(|p| put(&mut g, p, "Savannah Lions")).collect();
    let aid = hand(&mut g, 0, "Smoke Spirits' Aid");
    act(&mut g, Action::CastX(aid, 2));
    for (i, &c) in lions.iter().enumerate() {
        let offered = object_targets(&g);
        assert_eq!(offered.contains(&c), i < 2, "target {i} of X = 2");
        if i < 2 {
            act(&mut g, Action::Target(Target::Object(c)));
        }
    }
    run(&mut g, no_or_first);
    assert_eq!(tokens(&g, 0, "Smoke Blessing").len(), 2);
}

/// Seat `q`'s Lions with player 0's Smoke Blessing on them, and that Aura.
fn blessed(g: &mut Game, q: usize) -> (ObjId, ObjId) {
    let lions = put(g, q, "Savannah Lions");
    smoke(g, 1, &[lions]);
    (lions, tokens(g, 0, "Smoke Blessing")[0])
}

/// The creature's controller isn't a target (CR 115.10a), so hexproof doesn't matter.
#[test]
fn smoke_blessing_burns_a_player_with_hexproof() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, q, "Spirit of the Hearth"); // "You have hexproof."
        let (lions, _) = blessed(&mut g, q);
        let mut want = life(&g);
        murder(&mut g, lions, first);
        want[q] -= 1;
        assert_eq!(life(&g), want, "{n} seats");
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    }
}

/// Protection from everything prevents the damage (CR 702.16e), and nothing else.
#[test]
fn smoke_blessing_pays_you_if_the_damage_is_prevented() {
    let mut g = multi(4);
    let (lions, _) = blessed(&mut g, 2);
    g.player_protected_until[2] = Some(g.turn + 4); // The One Ring
    let want = life(&g);
    murder(&mut g, lions, first);
    assert_eq!(life(&g), want);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn smoke_blessing_pays_you_if_the_controller_left() {
    let mut g = multi(4);
    let (lions, aura) = blessed(&mut g, 2);
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(kill));
    act(&mut g, Action::Target(Target::Object(lions)));
    let mut guard = 0;
    while !g.items.iter().any(|i| i.source == aura) {
        guard += 1;
        assert!(guard < 20, "no trigger: {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    g.concede(2);
    let want = life(&g);
    settle(&mut g);
    assert_eq!(life(&g), want);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn smoke_blessing_burns_the_controller_not_the_owner() {
    let mut g = multi(4);
    let (lions, _) = blessed(&mut g, 2);
    let magic = hand(&mut g, 0, "Control Magic");
    cast_with(&mut g, magic, pick(vec![Target::Object(lions)]));
    assert_eq!(g.obj(lions).controller, 0);
    let mut want = life(&g);
    murder(&mut g, lions, first);
    want[0] -= 1;
    assert_eq!(life(&g), want);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

/// Older cards with the same trigger (Angelic Destiny, Nurgle's Rot, Pattern of Rebirth) on the
/// creature of a player with hexproof: `aura` cast on seat `q`'s Lions, which die.
fn aura_dies_with_a_hexproof_players_creature(n: usize, q: usize, aura: &str) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    put(&mut g, q, "Spirit of the Hearth");
    let lions = put(&mut g, q, "Savannah Lions");
    let bears = g.add_card(q, cid("Grizzly Bears"), Zone::Library);
    let aura = hand(&mut g, 0, aura);
    cast_with(&mut g, aura, pick(vec![Target::Object(lions)]));
    assert_eq!(g.obj(aura).attached_to.map(|e| e.0), Some(lions));
    murder(&mut g, lions, |g| {
        let l = g.legal_actions();
        let found = Action::Pick(bears);
        if l.contains(&found) {
            found
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    (g, aura, bears)
}

#[test]
fn angelic_destiny_returns_from_a_hexproof_players_creature() {
    for (n, q) in [(2, 1), (4, 2)] {
        let (g, aura, _) = aura_dies_with_a_hexproof_players_creature(n, q, "Angelic Destiny");
        assert_eq!(g.obj(aura).zone, Zone::Hand, "{n} seats");
    }
}

#[test]
fn nurgles_rot_returns_from_a_hexproof_players_creature() {
    for (n, q) in [(2, 1), (4, 2)] {
        let (g, aura, _) = aura_dies_with_a_hexproof_players_creature(n, q, "Nurgle's Rot");
        assert_eq!(g.obj(aura).zone, Zone::Hand, "{n} seats");
        assert_eq!(tokens(&g, 0, "Plaguebearer of Nurgle").len(), 1);
    }
}

#[test]
fn pattern_of_rebirth_lets_a_hexproof_player_search() {
    for (n, q) in [(2, 1), (4, 2)] {
        let (g, _, bears) = aura_dies_with_a_hexproof_players_creature(n, q, "Pattern of Rebirth");
        let o = g.obj(bears);
        assert_eq!((o.zone, o.controller), (Zone::Battlefield, q), "{n} seats");
    }
}

#[test]
fn thantis_makes_everyone_attack_and_grows_when_attacked() {
    let mut g = multi(4);
    let thantis = put(&mut g, 0, "Thantis, the Warweaver");
    let lions = put(&mut g, 2, "Savannah Lions");
    // Its own controller's creatures too.
    to_attackers(&mut g, 0);
    assert!(!may_finish(&g));
    act(&mut g, Action::AttackPlayer(thantis, 1));
    advance(&mut g, |g| {
        g.active == 2 && g.pending == Pending::DeclareAttackers(2)
    });
    assert!(!may_finish(&g));
    assert_eq!(g.power(thantis), 5);
    act(&mut g, Action::AttackPlayer(lions, 0));
    if g.pending == Pending::DeclareAttackers(2) {
        act(&mut g, Action::FinishAttacks);
    }
    settle(&mut g);
    assert_eq!(g.power(thantis), 6, "a +1/+1 counter");
}

#[test]
fn thantis_grows_for_an_attack_on_your_planeswalker_only() {
    let mut g = multi(4);
    let thantis = put(&mut g, 0, "Thantis, the Warweaver");
    let walkers = [0, 1].map(|p| put(&mut g, p, "Ugin, the Ineffable"));
    for w in walkers {
        g.objects[w.0 as usize].loyalty = 9;
    }
    let lions = put(&mut g, 2, "Savannah Lions");
    g.start_turn(5, 2);
    to_attackers(&mut g, 2);
    for (w, power) in [(walkers[0], 6), (walkers[1], 5)] {
        let mut g = g.clone();
        act(&mut g, Action::AttackPlaneswalker(lions, w));
        if g.pending == Pending::DeclareAttackers(2) {
            act(&mut g, Action::FinishAttacks);
        }
        settle(&mut g);
        assert_eq!(g.power(thantis), power);
    }
}

#[test]
fn curse_of_the_nightly_hunt_binds_the_enchanted_player_only() {
    let mut g = multi(4);
    let curse = hand(&mut g, 0, "Curse of the Nightly Hunt");
    cast_with(&mut g, curse, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(curse).enchanted_player, Some(2));
    put(&mut g, 1, "Savannah Lions");
    let bound = put(&mut g, 2, "Savannah Lions");
    to_attackers(&mut g, 1);
    assert!(may_finish(&g));
    to_attackers(&mut g, 2);
    assert!(!may_finish(&g));
    act(&mut g, Action::AttackPlayer(bound, 1));
}
