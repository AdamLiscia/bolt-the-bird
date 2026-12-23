//! Push 4, lane modified: "modified" (CR 700.9) counts every kind of counter. The rule is
//! `lph_is_modified` in game/lp_h.rs. Helpers copied from tests/w3_s18.rs and tests/w3_c_k.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Answers the first of `want` offered; once none is, stops choosing optional targets (No, or
/// passing) if it can, else the first legal answer.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .or_else(|| {
                [Action::No, Action::PassPriority]
                    .into_iter()
                    .find(|a| l.contains(a))
            })
            .unwrap_or(l[0])
    }
}

/// How many mana `id` can make for `p` now.
fn mana_from(g: &Game, p: usize, id: ObjId) -> usize {
    g.mana_sources(p).iter().filter(|e| e.0 == id).count()
}

/// The seat tests act against: not next to seat 0 at four seats.
fn far(seats: usize) -> usize {
    if seats > 2 {
        2
    } else {
        1
    }
}

/// Whether `c` is modified (CR 700.9), as a live card reads it: Kodama of the West Tree under its
/// controller gives it trample. Asked of a copy of the game, so nothing changes in `g`.
fn modified(g: &Game, c: ObjId) -> bool {
    let mut h = g.clone();
    assert!(!h.keywords(c).has(Keywords::TRAMPLE), "no trample of its own");
    let p = h.obj(c).controller;
    put(&mut h, p, "Kodama of the West Tree");
    h.keywords(c).has(Keywords::TRAMPLE)
}

/// Activates the ability `card` offers and resolves it on `target`.
fn activate_on(g: &mut Game, card: ObjId, target: ObjId) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == card))
        .expect("an ability to activate");
    act(g, a);
    run(g, only(vec![Target::Object(target)]));
}

fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

// ---- Each kind of counter a live card puts on a creature ----

#[test]
fn a_shield_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, far(seats), "Grizzly Bears");
        let plain = put(&mut g, 0, "Grizzly Bears");
        assert!(!modified(&g, a) && !modified(&g, b));
        let pm = hand(&mut g, 0, "Protection Magic");
        cast_with(&mut g, pm, only(vec![Target::Object(a), Target::Object(b)]));
        assert_eq!((g.obj(a).shield_counters, g.obj(b).shield_counters), (1, 1));
        assert!(modified(&g, a) && modified(&g, b), "{seats} seats");
        assert!(!modified(&g, plain), "{seats} seats");
    }
}

#[test]
fn a_slime_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let tox = put(&mut g, far(seats), "Toxrill, the Corrosive");
        let angel = put(&mut g, 0, "Serra Angel");
        assert!(!modified(&g, angel));
        advance(&mut g, |g| g.obj(angel).slime > 0);
        assert!(modified(&g, angel), "{seats} seats");
        assert!(!modified(&g, tox), "{seats} seats: it slimes only the others'");
    }
}

#[test]
fn a_corpse_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears = graveyard(&mut g, far(seats), "Grizzly Bears");
        let c = hand(&mut g, 0, "From the Catacombs");
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert_eq!(
            (g.obj(bears).zone, g.obj(bears).controller),
            (Zone::Battlefield, 0)
        );
        assert!(g.obj(bears).corpse_counter);
        assert!(modified(&g, bears), "{seats} seats");
    }
}

#[test]
fn a_time_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let h = hand(&mut g, 0, "Deep Forest Hermit");
        cast_with(&mut g, h, first);
        assert_eq!(g.obj(h).time_counters, 3);
        assert!(modified(&g, h), "{seats} seats: vanishing");
        let squirrels = tokens(&g, 0, "Squirrel");
        assert_eq!(squirrels.len(), 4);
        assert!(!modified(&g, squirrels[0]), "{seats} seats");
    }
}

#[test]
fn a_counter_of_a_cards_own_kind_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let w = hand(&mut g, 0, "Woolly Razorback");
        cast_with(&mut g, w, first);
        assert_eq!(g.obj(w).kind_counters, 3, "ice counters");
        assert!(modified(&g, w), "{seats} seats");
        g.objects[w.0 as usize].kind_counters = 0;
        assert!(!modified(&g, w), "{seats} seats: thawed");
    }
}

#[test]
fn a_quest_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let v = hand(&mut g, 0, "Overseer of Vault 76");
        cast_with(&mut g, v, first);
        assert_eq!(g.obj(v).quest, 1, "itself");
        assert!(modified(&g, v), "{seats} seats");
    }
}

#[test]
fn a_lore_counter_modifies_a_saga_creature() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let s = hand(&mut g, 0, "Summon: Primal Garuda");
        cast_with(&mut g, s, first);
        assert_eq!((g.obj(s).zone, g.obj(s).lore), (Zone::Battlefield, 1));
        assert!(modified(&g, s), "{seats} seats");
    }
}

#[test]
fn a_vow_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears: Vec<ObjId> = (0..seats).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        assert!(bears.iter().all(|&b| !modified(&g, b)));
        let c = hand(&mut g, 0, "Promise of Loyalty");
        cast_with(&mut g, c, first);
        for &b in &bears {
            assert!(g.vowed_against(b, 0), "{seats} seats");
            assert!(modified(&g, b), "{seats} seats");
        }
        let late = put(&mut g, 0, "Grizzly Bears");
        assert!(!modified(&g, late), "{seats} seats");
    }
}

#[test]
fn a_duty_counter_modifies_for_the_creatures_own_controller() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = far(seats);
        let bears = graveyard(&mut g, foe, "Grizzly Bears");
        let c = hand(&mut g, 0, "Immortal Obligation");
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert_eq!(
            (g.obj(bears).zone, g.obj(bears).controller),
            (Zone::Battlefield, foe)
        );
        assert!(modified(&g, bears), "{seats} seats");
        // Another player's "modified creatures you control" doesn't reach it.
        put(&mut g, 0, "Kodama of the West Tree");
        assert!(!g.keywords(bears).has(Keywords::TRAMPLE), "{seats} seats");
    }
}

#[test]
fn a_divinity_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let angel = put(&mut g, 0, "Serra Angel");
        let other = put(&mut g, 0, "Serra Angel");
        let boon = hand(&mut g, 0, "Kindred Boon");
        cast_with(&mut g, boon, |g: &Game| match &g.decision {
            Some(Decision::ChooseCreatureType { options, .. }) => {
                Action::Mode(options.iter().position(|t| t == "Angel").expect("Angel") as u8)
            }
            _ => first(g),
        });
        assert!(!modified(&g, angel));
        activate_on(&mut g, boon, angel);
        assert!(g.keywords(angel).has(Keywords::INDESTRUCTIBLE));
        assert!(modified(&g, angel), "{seats} seats");
        assert!(!modified(&g, other), "{seats} seats");
    }
}

#[test]
fn an_enlightened_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let book = put(&mut g, 0, "The Book of Exalted Deeds");
        let angel = put(&mut g, 0, "Serra Angel");
        assert!(!modified(&g, angel));
        activate_on(&mut g, book, angel);
        assert_eq!(g.obj(book).zone, Zone::Exile);
        assert!(modified(&g, angel), "{seats} seats");
    }
}

#[test]
fn a_fate_counter_modifies_only_that_object() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let stone = put(&mut g, 0, "Oblivion Stone");
        let bears = put(&mut g, 0, "Grizzly Bears");
        activate_on(&mut g, stone, bears);
        assert!(g.lppc_has_fate(bears));
        assert!(modified(&g, bears), "{seats} seats");
        let shift = hand(&mut g, 0, "Cloudshift");
        cast_with(&mut g, shift, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert!(!modified(&g, bears), "{seats} seats: a new object (CR 400.7)");
    }
}

#[test]
fn a_toughness_counter_modifies() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let sphere = put(&mut g, 1, "Shield Sphere");
        assert!(!modified(&g, sphere));
        declare(&mut g, &[(bears, 1)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
        act(
            &mut g,
            Action::Block {
                blocker: sphere,
                attacker: bears,
            },
        );
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.obj(sphere).zone, Zone::Battlefield);
        assert_eq!(g.toughness(sphere), 5, "a -0/-1 counter");
        assert!(modified(&g, sphere), "{seats} seats");
    }
}

// ---- Orochi Merge-Keeper ----

#[test]
fn merge_keeper_sees_every_kind_of_counter() {
    type Put = fn(&mut Game, usize);
    let kinds: [(&str, Put); 9] = [
        ("-1/-1", |g, i| g.objects[i].counters = -1),
        ("stun", |g, i| g.objects[i].stun = 1),
        ("finality", |g, i| g.objects[i].finality = true),
        ("flying", |g, i| g.objects[i].keyword_counters = Keywords::FLYING),
        ("shield", |g, i| g.objects[i].shield_counters = 1),
        ("time", |g, i| g.objects[i].time_counters = 1),
        ("slime", |g, i| g.objects[i].slime = 1),
        ("corpse", |g, i| g.objects[i].corpse_counter = true),
        ("quest", |g, i| g.objects[i].quest = 1),
    ];
    for seats in [2, 4] {
        for (kind, f) in kinds {
            let mut g = multi(seats);
            let keeper = put(&mut g, 0, "Orochi Merge-Keeper");
            assert_eq!(mana_from(&g, 0, keeper), 1, "{seats} seats");
            f(&mut g, keeper.0 as usize);
            assert_eq!(mana_from(&g, 0, keeper), 2, "{seats} seats, {kind}");
        }
    }
}

#[test]
fn merge_keeper_sees_a_shield_counter_from_a_spell() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let keeper = put(&mut g, 0, "Orochi Merge-Keeper");
        let pm = hand(&mut g, 0, "Protection Magic");
        cast_with(&mut g, pm, only(vec![Target::Object(keeper)]));
        assert_eq!(mana_from(&g, 0, keeper), 2, "{seats} seats");
    }
}

#[test]
fn merge_keeper_counts_anyones_equipment_but_only_your_auras() {
    for seats in [2, 4] {
        let foe = far(seats);
        for (card, whose, want) in [
            ("Lightning Greaves", 0, 2),
            ("Lightning Greaves", foe, 2),
            ("Blanchwood Armor", 0, 2),
            ("Blanchwood Armor", foe, 1),
        ] {
            let mut g = multi(seats);
            let keeper = put(&mut g, 0, "Orochi Merge-Keeper");
            let x = put(&mut g, whose, card);
            assert_eq!(mana_from(&g, 0, keeper), 1, "not attached");
            attach(&mut g, x, keeper);
            assert_eq!(
                mana_from(&g, 0, keeper),
                want,
                "{seats} seats, {card} of seat {whose}"
            );
        }
    }
}

// ---- The other live cards that ask ----

#[test]
fn red_xiii_and_hot_spring_see_a_shield_counter() {
    for seats in [2, 4] {
        for (card, gives) in [
            ("Red XIII, Proud Warrior", Keywords::VIGILANCE),
            ("Invigorating Hot Spring", Keywords::HASTE),
        ] {
            let mut g = multi(seats);
            put(&mut g, 0, card);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let plain = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, far(seats), "Grizzly Bears");
            for x in [bears, theirs] {
                g.objects[x.0 as usize].shield_counters = 1;
            }
            assert!(g.keywords(bears).has(gives), "{seats} seats, {card}");
            assert!(!g.keywords(plain).has(gives), "{seats} seats, {card}");
            assert!(!g.keywords(theirs).has(gives), "{seats} seats, {card}");
        }
    }
}

#[test]
fn raiju_counts_a_creature_with_a_shield_counter() {
    for seats in [2, 4] {
        for shields in [0, 1] {
            let mut g = multi(seats);
            let foe = far(seats);
            let raiju = put(&mut g, 0, "Thundering Raiju");
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[bears.0 as usize].shield_counters = shields;
            attack(&mut g, &[(raiju, foe)], pick(vec![Target::Object(raiju)]));
            for q in 1..seats {
                let combat = if q == foe { g.power(raiju) } else { 0 };
                assert_eq!(
                    life(&g)[q],
                    40 - combat - i32::from(shields),
                    "{seats} seats, seat {q}"
                );
            }
        }
    }
}

#[test]
fn spdr_draws_for_a_creature_with_a_shield_counter() {
    for seats in [2, 4] {
        for shields in [0, 1] {
            let mut g = multi(seats);
            put(&mut g, 0, "SP//dr, Piloted by Peni");
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[bears.0 as usize].shield_counters = shields;
            let n = hand_len(&g, 0);
            attack(&mut g, &[(bears, far(seats))], first);
            assert_eq!(hand_len(&g, 0), n + shields as usize, "{seats} seats");
        }
    }
}

#[test]
fn arana_exiles_for_a_creature_with_a_shield_counter() {
    for seats in [2, 4] {
        for shields in [0, 1] {
            let mut g = multi(seats);
            put(&mut g, 0, "Ara\u{f1}a, Heart of the Spider");
            let (bears, other) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
            g.objects[bears.0 as usize].shield_counters = shields;
            let n = g.players[0].library.len();
            let foe = far(seats);
            // The attack trigger's +1/+1 counter goes on the other attacker, which counts itself.
            attack(
                &mut g,
                &[(bears, foe), (other, foe)],
                pick(vec![Target::Object(other)]),
            );
            assert_eq!(
                n - g.players[0].library.len(),
                1 + shields as usize,
                "{seats} seats"
            );
        }
    }
}

#[test]
fn mirror_style_master_copies_an_attacker_with_a_shield_counter() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = far(seats);
        let master = put(&mut g, 0, "Mirror-Style Master");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[elf.0 as usize].shield_counters = 1;
        declare(&mut g, &[(master, foe), (elf, foe), (bears, foe)]);
        run(&mut g, first);
        let copies: Vec<&str> = g
            .permanents(0)
            .filter(|&c| g.obj(c).copy_token)
            .map(|c| g.def_of(c).name.as_str())
            .collect();
        assert_eq!(copies, ["Llanowar Elves"], "{seats} seats");
    }
}

#[test]
fn skyscraper_and_guide_bot_see_a_fate_counter() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let stone = put(&mut g, 0, "Oblivion Stone");
        let bot = put(&mut g, 0, "Towashi Guide-Bot");
        let sky = hand(&mut g, 0, "Walking Skyscraper");
        let tapped = |g: &Game| {
            g.permanents(0)
                .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
                .count()
        };
        let costs = |g: &Game| {
            let draw = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Activate(x, _) if *x == bot))
                .expect("the Guide-Bot's ability");
            [Action::Cast(sky), draw].map(|a| {
                let mut h = g.clone();
                let before = tapped(&h);
                act(&mut h, a);
                tapped(&h) - before
            })
        };
        assert_eq!(costs(&g), [8, 4], "{seats} seats");
        activate_on(&mut g, stone, bears);
        assert_eq!(costs(&g), [7, 3], "{seats} seats");
    }
}

#[test]
fn unmodified_creatures_stay_unmodified() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let aura = put(&mut g, far(seats), "Blanchwood Armor");
        assert!(!modified(&g, bears));
        attach(&mut g, aura, bears);
        assert!(!modified(&g, bears), "{seats} seats: another player's Aura");
        let boots = put(&mut g, far(seats), "Lightning Greaves");
        attach(&mut g, boots, bears);
        assert!(modified(&g, bears), "{seats} seats: anyone's Equipment");
        g.objects[boots.0 as usize].attached_to = None;
        g.objects[bears.0 as usize].stun = 1;
        assert!(modified(&g, bears), "{seats} seats: as before");
    }
}

// ---- "A counter on it", which reads the same counters ----

#[test]
fn cards_that_ask_for_a_counter_see_every_kind() {
    type Put = fn(&mut Game, usize);
    let kinds: [(&str, Put); 4] = [
        ("shield", |g, i| g.objects[i].shield_counters = 1),
        ("time", |g, i| g.objects[i].time_counters = 1),
        ("corpse", |g, i| g.objects[i].corpse_counter = true),
        ("own kind", |g, i| g.objects[i].kind_counters = 1),
    ];
    for seats in [2, 4] {
        for (kind, f) in kinds {
            let foe = far(seats);
            let mut g = multi(seats);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let plain = put(&mut g, foe, "Grizzly Bears");
            put(&mut g, 0, "Rishkar, Peema Renegade");
            put(&mut g, 0, "Yathan Tombguard");
            assert_eq!(mana_from(&g, 0, bears), 0, "{seats} seats");
            f(&mut g, bears.0 as usize);
            assert_eq!(mana_from(&g, 0, bears), 1, "{seats} seats, {kind}: Rishkar");
            let n = hand_len(&g, 0);
            attack(&mut g, &[(bears, foe)], first);
            assert_eq!(hand_len(&g, 0), n + 1, "{seats} seats, {kind}: Tombguard");
            let verdict = hand(&mut g, 0, "Damning Verdict");
            for x in g.permanents(0).collect::<Vec<_>>() {
                g.objects[x.0 as usize].tapped = false;
            }
            cast_with(&mut g, verdict, first);
            assert_eq!(g.obj(plain).zone, Zone::Graveyard, "{seats} seats");
            assert_eq!(
                g.obj(bears).zone,
                Zone::Battlefield,
                "{seats} seats, {kind}: Verdict"
            );
        }
    }
}

#[test]
fn gaining_decayed_from_gisa_isnt_a_counter() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = far(seats);
        put(&mut g, 0, "Gisa, Glorious Resurrector");
        let bears = put(&mut g, foe, "Grizzly Bears");
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        advance(&mut g, |g| {
            g.active == 0 && g.step == Step::Main1 && g.obj(bears).zone == Zone::Battlefield
        });
        assert_eq!(g.obj(bears).controller, 0);
        assert!(!g.has_counter(bears) && !modified(&g, bears), "{seats} seats");
        // It has decayed all the same: it's sacrificed at end of combat.
        g.objects[bears.0 as usize].since_turn = 0;
        attack(&mut g, &[(bears, foe)], first);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{seats} seats");
    }
}
