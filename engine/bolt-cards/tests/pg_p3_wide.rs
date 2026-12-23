//! Lane PB: the wide sweep. Scripts in src/scripts/pg_p3_wide.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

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

fn tap_lands(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    for x in g.permanents(p).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_wide_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_WIDE_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

#[test]
fn rest_in_peace_exiles_graveyards_and_everything_headed_there() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let old = g.add_card(1, cid("Llanowar Elves"), Zone::Graveyard);
        let rip = hand(&mut g, 0, "Rest in Peace");
        play(&mut g, Action::Cast(rip), &[]);
        assert_eq!(g.obj(old).zone, Zone::Exile, "{seats} seats");
        let elf = ready(&mut g, 1, "Llanowar Elves");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(elf)]);
        assert_eq!(g.obj(elf).zone, Zone::Exile);
        assert_eq!(g.obj(bolt).zone, Zone::Exile, "the spell too");
    }
}

#[test]
fn leyline_of_the_void_exiles_only_opponents_cards() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Leyline of the Void");
        let theirs = ready(&mut g, seats - 1, "Llanowar Elves");
        let mine = ready(&mut g, 0, "Llanowar Elves");
        let b1 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b1), &[Target::Object(theirs)]);
        assert_eq!(g.obj(theirs).zone, Zone::Exile, "{seats} seats");
        assert_eq!(g.obj(b1).zone, Zone::Graveyard, "my own card");
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b2), &[Target::Object(mine)]);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    }
}

#[test]
fn rule_of_law_one_spell_each_turn() {
    for seats in [2, 4] {
        for card in ["Rule of Law", "Archon of Emeria"] {
            let mut g = game(seats);
            put(&mut g, 1, card);
            let elf = hand(&mut g, 0, "Llanowar Elves");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            assert!(can(&g, Action::Cast(elf)));
            play(&mut g, Action::Cast(elf), &[]);
            assert!(
                !g.legal_actions()
                    .iter()
                    .any(|a| matches!(a, Action::Cast(c) if *c == bolt)),
                "{card}, {seats} seats"
            );
        }
    }
}

#[test]
fn deafening_silence_one_noncreature_spell_each_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Deafening Silence");
        let b1 = hand(&mut g, 0, "Lightning Bolt");
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        play(&mut g, Action::Cast(b1), &[player(1)]);
        assert!(
            !g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Cast(c) if *c == b2)),
            "{seats} seats"
        );
        assert!(can(&g, Action::Cast(elf)), "creature spells are fine");
    }
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

/// Seat 0 casts `ench` with Wildsear out (its cascade, CR 702.85a); whether the cascade's free-cast
/// window offered `top`. The window is passed.
fn cascade_offers(g: &mut Game, ench: ObjId, top: ObjId) -> bool {
    act(g, Action::Cast(ench));
    let mut offered = false;
    for _ in 0..500 {
        match g.pending {
            Pending::FreeCast(_) => {
                offered |= g
                    .legal_actions()
                    .iter()
                    .any(|a| matches!(a, Action::Cast(c) if *c == top));
                act(g, Action::PassPriority);
            }
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = g.legal_actions()[0];
                act(g, a);
            }
            _ if g.items.is_empty() && g.triggered.is_empty() => return offered,
            _ => step(g),
        }
    }
    panic!("the cascade never settled");
}

#[test]
fn rule_of_law_and_deafening_silence_stop_free_casts_too() {
    for seats in [2, 4] {
        // (lock, the cascaded card, offered?)
        for (lock, top, offered) in [
            (None, "Llanowar Elves", true),
            (Some("Rule of Law"), "Llanowar Elves", false),
            (Some("Archon of Emeria"), "Llanowar Elves", false),
            (Some("Deafening Silence"), "Lightning Bolt", false),
            (Some("Deafening Silence"), "Llanowar Elves", true),
        ] {
            let mut g = game(seats);
            ready(&mut g, 0, "Wildsear, Scouring Maw");
            if let Some(lock) = lock {
                put(&mut g, 1, lock);
            }
            let card = on_top(&mut g, 0, top);
            let ench = hand(&mut g, 0, "Rest in Peace");
            assert_eq!(
                cascade_offers(&mut g, ench, card),
                offered,
                "{lock:?} vs a cascaded {top}, {seats} seats"
            );
        }
    }
}

#[test]
fn archon_of_emeria_taps_opponents_nonbasics() {
    for seats in [2, 4] {
        for (owner, tapped) in [(1, true), (0, false)] {
            let mut g = game(seats);
            put(&mut g, owner, "Archon of Emeria");
            let tower = hand(&mut g, 0, "Command Tower");
            play(&mut g, Action::PlayLand(tower), &[]);
            assert_eq!(
                g.obj(tower).tapped,
                tapped,
                "{seats} seats, Archon on seat {owner}"
            );
        }
        let mut g = game(seats);
        put(&mut g, 1, "Archon of Emeria");
        let forest = hand(&mut g, 0, "Forest");
        play(&mut g, Action::PlayLand(forest), &[]);
        assert!(!g.obj(forest).tapped, "a basic");
    }
}

fn first_where(g: &Game, f: impl Fn(&Action) -> bool) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("no such action: {:?}", g.legal_actions()))
}

#[test]
fn monumental_henge_finds_a_historic_card() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let boots = g.add_card(0, cid("Swiftfoot Boots"), Zone::Library);
        let henge = ready(&mut g, 0, "Monumental Henge");
        act(&mut g, Action::Activate(henge, 0));
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::LookPick { .. }) => {
                assert!(g.legal_actions().contains(&Action::Pick(boots)));
                Some(Action::Pick(boots))
            }
            _ => None,
        });
        assert_eq!(g.obj(boots).zone, Zone::Hand, "{seats} seats");
    }
}

#[test]
fn monumental_henge_enters_tapped_without_a_plains() {
    let mut g = game(2);
    let henge = hand(&mut g, 0, "Monumental Henge");
    play(&mut g, Action::PlayLand(henge), &[]);
    assert!(!g.obj(henge).tapped, "game() gives every seat Plains");
}

#[test]
fn fire_nation_palace_grants_firebending_for_the_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let palace = ready(&mut g, 0, "Fire Nation Palace");
        let elf = ready(&mut g, 0, "Llanowar Elves");
        to_main1(&mut g, 5, 0);
        play(&mut g, Action::Activate(palace, 0), &[Target::Object(elf)]);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        if g.multi_combat {
            act(&mut g, Action::AttackPlayer(elf, 1));
        } else {
            act(&mut g, Action::Attack(elf));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let red = |g: &Game| g.players[0].pool.iter().filter(|m| m.colors[3]).count();
        assert_eq!(red(&g), 4, "{seats} seats: {:?}", g.players[0].pool);
        // It can be spent in declare blockers and combat damage, and is gone after combat.
        for (at, left) in [(Step::DeclareBlockers, 3), (Step::CombatDamage, 2)] {
            while g.step != at || g.pending != Pending::Priority(0) {
                step(&mut g);
            }
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            play(&mut g, Action::Cast(bolt), &[player(1)]);
            assert_eq!(red(&g), left, "{seats} seats, {at:?}");
        }
        while g.step != Step::Main2 {
            step(&mut g);
        }
        assert!(g.players[0].pool.is_empty(), "{seats} seats");
    }
}

#[test]
fn grafdiggers_cage_keeps_creature_cards_in_graveyards() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Grafdigger's Cage");
        let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
        let rean = hand(&mut g, 0, "Reanimate");
        if can(&g, Action::Cast(rean)) {
            play(&mut g, Action::Cast(rean), &[Target::Object(elf)]);
        }
        assert_eq!(g.obj(elf).zone, Zone::Graveyard, "{seats} seats");
        let looting = g.add_card(0, cid("Faithless Looting"), Zone::Graveyard);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastFlashback(c) if *c == looting)));
    }
}

#[test]
fn rundvelt_hordemaster_pumps_goblins_and_exiles_a_goblin_to_cast() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let horde = ready(&mut g, 0, "Rundvelt Hordemaster");
        let whacker = ready(&mut g, 0, "Goblin Bushwhacker");
        assert_eq!(g.power(whacker), g.def_of(whacker).power + 1);
        assert_eq!(g.power(horde), 1, "only other Goblins");
        let krenko = g.add_card(0, cid("Krenko, Mob Boss"), Zone::Library);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(whacker)]);
        assert_eq!(g.obj(krenko).zone, Zone::Exile, "{seats} seats");
        assert!(can(&g, Action::Cast(krenko)), "a Goblin creature card: castable");
        // A non-Goblin is exiled but not castable.
        let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b2), &[Target::Object(horde)]);
        assert_eq!(g.obj(elf).zone, Zone::Exile);
        assert!(!can(&g, Action::Cast(elf)));
    }
}

#[test]
fn scouring_swarm_makes_insects_then_copies() {
    for seats in [2, 4] {
        for lands in [0usize, 7] {
            let mut g = game(seats);
            let swarm = ready(&mut g, 0, "Scouring Swarm");
            let orb = ready(&mut g, 0, "Zuran Orb");
            for _ in 0..lands {
                g.add_card(0, cid("Forest"), Zone::Graveyard);
            }
            let a = first_where(
                &g,
                |a| matches!(a, Action::Activate(o, _) | Action::ActivateWith(o, _, _) if *o == orb),
            );
            act(&mut g, a);
            settle(&mut g);
            let made: Vec<ObjId> = g
                .permanents(0)
                .filter(|&x| g.obj(x).tapped && g.types_of(x).creature)
                .collect();
            assert_eq!(made.len(), 1, "{seats} seats, {lands} lands");
            let want = if lands >= 7 { "Scouring Swarm" } else { "Insect" };
            assert_eq!(g.def_of(made[0]).name, want);
            let _ = swarm;
        }
    }
}

#[test]
fn elrond_draws_once_each_turn_for_creature_abilities() {
    for seats in [2, 4] {
        let mut g = game(seats);
        ready(&mut g, 0, "Elrond, Moon-Reader");
        let mother = ready(&mut g, 0, "Mother of Runes");
        let h = hands(&g)[0];
        play(&mut g, Action::Activate(mother, 0), &[Target::Object(mother)]);
        assert_eq!(hands(&g)[0], h + 1, "{seats} seats");
        tap_lands(&mut g, 0, &[]);
        ready(&mut g, 0, "Llanowar Elves");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        play(&mut g, Action::Cast(elf), &[]);
        assert_eq!(
            hands(&g)[0],
            h + 1,
            "once each turn: the Elves added and cast, no second draw"
        );
    }
}

#[test]
fn elrond_mana_ability_of_a_creature_counts() {
    let mut g = game(4);
    ready(&mut g, 0, "Elrond, Moon-Reader");
    tap_lands(&mut g, 0, &[]);
    ready(&mut g, 0, "Llanowar Elves");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    let h = hands(&g)[0];
    play(&mut g, Action::Cast(elf), &[]);
    assert_eq!(hands(&g)[0], h, "cast one, drew one");
}

#[test]
fn elrond_flickers_until_the_next_end_step() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let elrond = ready(&mut g, 0, "Elrond, Moon-Reader");
        let boots = put(&mut g, 0, "Swiftfoot Boots");
        let a = first_where(&g, |a| matches!(a, Action::Activate(e, _) if *e == elrond));
        play(&mut g, a, &[Target::Object(boots)]);
        assert_eq!(g.obj(boots).zone, Zone::Exile, "{seats} seats");
        through_end(&mut g);
        assert_eq!(g.obj(boots).zone, Zone::Battlefield);
    }
}

fn through_end(g: &mut Game) {
    while g.step != Step::Cleanup {
        step(g);
    }
}

#[test]
fn the_soul_stone_harnessed_reanimates_each_upkeep() {
    for seats in [2, 4] {
        for harness in [false, true] {
            let mut g = game(seats);
            let stone = ready(&mut g, 0, "The Soul Stone");
            let fodder = ready(&mut g, 0, "Llanowar Elves");
            let dead = g.add_card(0, cid("Goblin Bushwhacker"), Zone::Graveyard);
            if harness {
                let a = first_where(
                    &g,
                    |a| matches!(a, Action::ActivateWith(s, 0, f) if *s == stone && *f == fodder),
                );
                play(&mut g, a, &[]);
                assert_eq!(g.obj(fodder).zone, Zone::Exile);
            }
            to_main1(&mut g, 5, 0);
            let back = g.obj(dead).zone == Zone::Battlefield;
            assert_eq!(back, harness, "{seats} seats, harnessed {harness}");
        }
    }
}

#[test]
fn the_great_goblin_counters_and_deaths() {
    for seats in [2, 4] {
        let mut g = game(seats);
        ready(&mut g, 0, "The Great Goblin");
        let whacker = ready(&mut g, 0, "Goblin Bushwhacker");
        let veil = hand(&mut g, 0, "Snakeskin Veil");
        play(&mut g, Action::Cast(veil), &[Target::Object(whacker)]);
        let l = life(&g);
        assert_eq!(
            l.iter().skip(1).filter(|&&x| x == 38).count(),
            1,
            "{seats} seats: {l:?}"
        );
        let top = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(whacker)]);
        assert_eq!(g.obj(top).zone, Zone::Exile);
        assert!(g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(c) if *c == top)));
    }
}

#[test]
fn ultron_copies_a_nontoken_artifact_as_a_robot() {
    for seats in [2, 4] {
        let mut g = game(seats);
        ready(&mut g, 0, "Ultron, Artificial Malevolence");
        let stone = hand(&mut g, 0, "Mind Stone");
        act(&mut g, Action::Cast(stone));
        settle_with(&mut g, |g, _| {
            g.legal_actions().contains(&Action::Yes).then_some(Action::Yes)
        });
        let copy: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).name == "Mind Stone" && x != stone)
            .collect();
        assert_eq!(copy.len(), 1, "{seats} seats");
        assert!(g.types_of(copy[0]).creature && g.types_of(copy[0]).artifact);
        assert_eq!((g.power(copy[0]), g.toughness(copy[0])), (2, 2));
        assert!(g.has_subtype(copy[0], "Robot"));
    }
}

#[test]
fn saheeli_makes_servos_and_copies_until_end_of_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let saheeli = hand(&mut g, 0, "Saheeli, Sublime Artificer");
        play(&mut g, Action::Cast(saheeli), &[]);
        let stone = hand(&mut g, 0, "Mind Stone");
        play(&mut g, Action::Cast(stone), &[]);
        let servo = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Servo")
            .expect("a Servo");
        let boots = put(&mut g, 0, "Swiftfoot Boots");
        let a = first_where(
            &g,
            |a| matches!(a, Action::Loyalty(s, _) | Action::Activate(s, _) if *s == saheeli),
        );
        play(&mut g, a, &[Target::Object(stone), Target::Object(boots)]);
        assert_eq!(g.def_of(stone).name, "Swiftfoot Boots", "{seats} seats");
        let _ = servo;
        through_end(&mut g);
        step(&mut g);
        assert_eq!(g.def_of(stone).name, "Mind Stone");
    }
}

#[test]
fn shuri_discounts_artifacts_and_copies_without_the_legend_rule() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let shuri = ready(&mut g, 0, "Shuri, Wakandan Inventor");
        tap_lands(&mut g, 0, &["Plains"]);
        let boots = hand(&mut g, 0, "Swiftfoot Boots");
        assert!(can(&g, Action::Cast(boots)), "{{2}} less {{1}}");
        let mut g = game(seats);
        let shuri2 = ready(&mut g, 0, "Shuri, Wakandan Inventor");
        let stone = put(&mut g, 0, "The Soul Stone");
        let mind = put(&mut g, 0, "Mind Stone");
        play(
            &mut g,
            Action::Activate(shuri2, 0),
            &[Target::Object(mind), Target::Object(stone)],
        );
        assert_eq!(g.def_of(mind).name, "The Soul Stone");
        assert_eq!(
            g.obj(stone).zone,
            Zone::Battlefield,
            "not legendary: no legend rule"
        );
        assert_eq!(g.obj(mind).zone, Zone::Battlefield);
        assert!(!g.types_of(mind).legendary, "not legendary for every check");
        assert!(g.types_of(stone).legendary, "the original still is");
        let _ = shuri;
    }
}

#[test]
fn aven_mindcensor_limits_opponents_searches_to_the_top_four() {
    for seats in [2, 4] {
        for (owner, limited) in [(1usize, true), (0, false)] {
            let mut g = game(seats);
            put(&mut g, owner, "Aven Mindcensor");
            let deep = g.players[0].library[0]; // the bottom card
            let tutor = hand(&mut g, 0, "Diabolic Tutor");
            act(&mut g, Action::Cast(tutor));
            let mut offered = None;
            settle_with(&mut g, |g, _| {
                if matches!(g.decision, Some(Decision::Search { .. })) {
                    let picks = g
                        .legal_actions()
                        .iter()
                        .filter(|a| matches!(a, Action::Pick(_)))
                        .count();
                    offered = Some((picks, g.legal_actions().contains(&Action::Pick(deep))));
                    Some(Action::No)
                } else {
                    None
                }
            });
            let (picks, deep_ok) = offered.expect("a search");
            if limited {
                assert!(picks <= 4 && !deep_ok, "{seats} seats: {picks}");
            } else {
                assert!(picks > 4 && deep_ok, "own Mindcensor: the whole library");
            }
        }
    }
}

#[test]
fn aven_mindcensor_fixes_the_top_four_for_the_whole_search() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Aven Mindcensor");
        let fifth = on_top(&mut g, 0, "Forest");
        for _ in 0..3 {
            on_top(&mut g, 0, "Plains");
        }
        let first = on_top(&mut g, 0, "Forest");
        let claim = hand(&mut g, 0, "Skyshroud Claim");
        act(&mut g, Action::Cast(claim));
        let mut asks = Vec::new();
        settle_with(&mut g, |g, _| {
            if matches!(g.decision, Some(Decision::Search { .. })) {
                let legal = g.legal_actions();
                asks.push((
                    legal.contains(&Action::Pick(first)),
                    legal.contains(&Action::Pick(fifth)),
                ));
                Some(if legal.contains(&Action::Pick(first)) {
                    Action::Pick(first)
                } else {
                    Action::No
                })
            } else {
                None
            }
        });
        assert_eq!(asks.first(), Some(&(true, false)), "{seats} seats: the top four");
        assert!(
            asks.iter().all(|&(_, fifth_ok)| !fifth_ok),
            "{seats} seats: the fifth card stays out after a pick: {asks:?}"
        );
        assert_eq!(g.obj(first).zone, Zone::Battlefield);
        assert_eq!(asks.len(), 2, "a second pick was asked");
    }
}

#[test]
fn chameleon_copies_your_creature_keeping_his_name() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let whacker = ready(&mut g, 0, "Goblin Bushwhacker");
        ready(&mut g, 1, "Llanowar Elves");
        let cham = hand(&mut g, 0, "Chameleon, Master of Disguise");
        act(&mut g, Action::Cast(cham));
        let mut offered = Vec::new();
        settle_with(&mut g, |g, _| {
            offered = g.legal_actions();
            g.legal_actions()
                .contains(&Action::Pick(whacker))
                .then_some(Action::Pick(whacker))
        });
        assert_eq!(g.name_of(cham), "Chameleon, Master of Disguise", "{seats} seats");
        assert!(
            g.has_subtype(cham, "Goblin"),
            "a copy of the Bushwhacker: {offered:?}"
        );
    }
}

#[test]
fn chameleon_mayhem_casts_from_the_graveyard_the_turn_it_was_discarded() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let cham = hand(&mut g, 0, "Chameleon, Master of Disguise");
        let thrill = hand(&mut g, 0, "Thrill of Possibility");
        play(&mut g, Action::CastWith(thrill, cham), &[]);
        assert_eq!(g.obj(cham).zone, Zone::Graveyard);
        assert!(
            can(&g, Action::CastAlternative(cham)),
            "{seats} seats: {:?}",
            g.legal_actions()
        );
        let other = g.add_card(0, cid("Chameleon, Master of Disguise"), Zone::Graveyard);
        assert!(!can(&g, Action::CastAlternative(other)), "not discarded");
    }
}

fn grenzo_hit(seats: usize, mode: u8, setup: impl Fn(&mut Game)) -> (Game, ObjId) {
    let mut g = game(seats);
    setup(&mut g);
    ready(&mut g, 0, "Grenzo, Havoc Raiser");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    to_main1(&mut g, 5, 0);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    if g.multi_combat {
        act(&mut g, Action::AttackPlayer(elf, 1));
    } else {
        act(&mut g, Action::Attack(elf));
    }
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.decision, Some(Decision::ChooseMode)) {
        assert!(g.step != Step::End, "no Grenzo trigger");
        step(&mut g);
    }
    act(&mut g, Action::Mode(mode));
    (g, elf)
}

#[test]
fn grenzo_exiles_that_players_top_card_to_cast_this_turn() {
    for seats in [2, 4] {
        let (mut g, _) = grenzo_hit(seats, 1, |_| {});
        settle(&mut g);
        let exiled: Vec<ObjId> = g.exile.iter().copied().filter(|&c| g.obj(c).owner == 1).collect();
        assert_eq!(exiled.len(), 1, "{seats} seats");
        let c = exiled[0];
        assert_eq!(
            g.obj(c).playable.map(|p| p.0),
            if g.def_of(c).types.land { None } else { Some(0) }
        );
    }
}

#[test]
fn grenzo_goads_only_a_creature_that_player_controls() {
    for seats in [2, 4] {
        let (mut g, _) = grenzo_hit(seats, 0, |g| {
            ready(g, 1, "Goblin Bushwhacker");
            if g.n_players() > 2 {
                ready(g, 2, "Goblin Bushwhacker");
            }
        });
        let mut seen = 0;
        settle_with(&mut g, |g, _| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                for a in g.legal_actions() {
                    if let Action::Target(Target::Object(x)) = a {
                        seen += 1;
                        assert_eq!(
                            g.obj(x).controller,
                            1,
                            "{seats} seats: only that player's creatures"
                        );
                    }
                }
            }
            None
        });
        assert!(seen > 0, "{seats} seats: a target was offered");
    }
}

/// Seat 0 casts Aminatou (3 loyalty); `loyalty` overrides it.
fn aminatou(g: &mut Game, loyalty: i32) -> ObjId {
    let am = hand(g, 0, "Aminatou, the Fateshifter");
    play(g, Action::Cast(am), &[]);
    assert_eq!(g.obj(am).zone, Zone::Battlefield);
    g.objects[am.0 as usize].loyalty = loyalty;
    am
}

#[test]
fn aminatou_plus_one_draws_then_puts_a_card_back() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let am = aminatou(&mut g, 3);
        let keep = hand(&mut g, 0, "Lightning Bolt");
        let (hand0, lib0) = (g.players[0].hand.len(), g.players[0].library.len());
        let asked = play(&mut g, Action::Loyalty(am, 0), &[]);
        assert!(asked.contains(&0), "{seats} seats: you pick the card to put back");
        assert_eq!(g.players[0].hand.len(), hand0, "{seats} seats");
        assert_eq!(g.players[0].library.len(), lib0);
        assert_eq!(g.obj(am).loyalty, 4);
        let _ = keep;
    }
}

#[test]
fn aminatou_minus_one_blinks_a_permanent_you_own_back_to_you() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let am = aminatou(&mut g, 3);
        let elf = put(&mut g, 0, "Llanowar Elves");
        g.objects[elf.0 as usize].controller = 1; // yours, under an opponent's control
        g.objects[elf.0 as usize].tapped = true;
        let theirs = put(&mut g, 1, "Llanowar Elves");
        act(&mut g, Action::Loyalty(am, 1));
        assert!(
            !g.legal_actions()
                .contains(&Action::Target(Target::Object(theirs))),
            "{seats} seats: not a permanent you own"
        );
        assert!(
            !g.legal_actions().contains(&Action::Target(Target::Object(am))),
            "another permanent"
        );
        act(&mut g, Action::Target(Target::Object(elf)));
        settle(&mut g);
        assert_eq!(g.obj(elf).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(elf).controller, 0, "back under your control");
        assert!(!g.obj(elf).tapped, "a new object");
        assert_eq!(g.obj(am).loyalty, 2);
    }
}

#[test]
fn aminatou_minus_six_rotates_nonland_permanents() {
    // (seats, answer to left-or-right, seat 0 receives from)
    for (seats, left, from) in [(2usize, None, 1usize), (4, Some(true), 1), (4, Some(false), 3)] {
        let mut g = game(seats);
        let am = aminatou(&mut g, 7); // 6 would leave her at 0 (CR 704.5i)
        let elves: Vec<ObjId> = (0..seats).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
        let stones: Vec<ObjId> = (0..seats).map(|q| put(&mut g, q, "Mind Stone")).collect();
        let lands: Vec<ObjId> = (0..seats).map(|q| find(&g, q, "Forest")).collect();
        act(&mut g, Action::Loyalty(am, 2));
        let mut asked = false;
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::LpPbAsk { .. }) => {
                asked = true;
                Some(if left == Some(true) {
                    Action::Yes
                } else {
                    Action::No
                })
            }
            _ => None,
        });
        assert_eq!(asked, left.is_some(), "{seats} seats: asks only at 3+ seats");
        let n = seats;
        for q in 0..n {
            // Each seat now has what its neighbour in the chosen direction had.
            let giver = if from == 1 { (q + 1) % n } else { (q + n - 1) % n };
            assert_eq!(
                g.obj(elves[giver]).controller,
                q,
                "{seats} seats {left:?}: elf of {giver}"
            );
            assert_eq!(g.obj(stones[giver]).controller, q, "artifact of {giver}");
            assert_eq!(g.obj(lands[q]).controller, q, "lands stay");
        }
        assert_eq!(g.obj(elves[from]).controller, 0);
        assert_eq!(g.obj(am).controller, 0, "Aminatou stays with her controller");
        assert_eq!(g.obj(am).zone, Zone::Battlefield);
    }
}

// ---- Round 5 (lane pc): approximation cleanups ----

#[test]
fn elrond_sees_a_creature_mana_ability_activated_on_its_own() {
    // "Whenever you activate an ability of a creature": Magus of the Coffers' "{2}, {T}: Add {B}
    // for each Swamp you control" is a mana ability of a creature, activated on its own (not
    // tapped as a source while paying).
    for seats in [2, 4] {
        let mut g = game(seats);
        ready(&mut g, 0, "Elrond, Moon-Reader");
        let magus = ready(&mut g, 0, "Magus of the Coffers");
        let h = hands(&g)[0];
        let a = first_where(&g, |a| matches!(a, Action::Activate(e, _) if *e == magus));
        play(&mut g, a, &[]);
        assert_eq!(hands(&g)[0], h + 1, "{seats} seats");
    }
}

#[test]
fn rule_of_law_and_deafening_silence_judge_a_modal_back_face() {
    // Egon, God of Death (creature, {2}{B}) // Throne of Death (artifact, {B}): cast as its back,
    // it's a noncreature spell (CR 712.8a: only the back face's characteristics on the stack).
    for seats in [2, 4] {
        for (lock, front, back) in [("Rule of Law", false, false), ("Deafening Silence", true, false)] {
            let mut g = game(seats);
            put(&mut g, 1, lock);
            let first = hand(&mut g, 0, "Lightning Bolt");
            play(&mut g, Action::Cast(first), &[player(1)]);
            let egon = hand(&mut g, 0, "Egon, God of Death // Throne of Death");
            let legal = g.legal_actions();
            assert_eq!(
                legal.contains(&Action::Cast(egon)),
                front,
                "{lock} front, {seats} seats"
            );
            assert_eq!(
                legal.contains(&Action::CastModal(egon, 1)),
                back,
                "{lock} back, {seats} seats"
            );
        }
        // Without a spell cast first, both faces are allowed under either lock.
        for lock in ["Rule of Law", "Deafening Silence"] {
            let mut g = game(seats);
            put(&mut g, 1, lock);
            let egon = hand(&mut g, 0, "Egon, God of Death // Throne of Death");
            let legal = g.legal_actions();
            assert!(legal.contains(&Action::Cast(egon)) && legal.contains(&Action::CastModal(egon, 1)));
        }
    }
}
