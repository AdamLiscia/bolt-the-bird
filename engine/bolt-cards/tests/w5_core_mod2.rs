//! Push 5 core, lane mod2: library-search locks and records, nonbasic lands becoming Islands, the
//! lane's counts, scope and effects (bolt-core game/w5c_mod2.rs), each tested on a made-up card that
//! opts in. The real cards are in tests/w5_mod2.rs. Helpers copied from tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Scope, Static, Trigger, When, Who};
use bolt_core::game::w3c_a::{W3cACount, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCount};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ManaCost, ManaSource, ObjId, Pending,
    SearchFor, SearchTo, Step, Target, W5cMod2Count, W5cMod2Effect, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at seat `active`'s first main phase
/// on turn 3, every player with `k` of each basic land. Every priority stop is visible.
fn game_at(n: usize, k: usize, active: usize) -> Game {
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
    g.start_turn(3, active);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game_with(n: usize, k: usize) -> Game {
    game_at(n, k, 0)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Hand)
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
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

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

/// A {0} instant "Search your library for a card, put it into your hand, then shuffle."
fn tutor(g: &mut Game) -> usize {
    let search = Effect::Search {
        what: SearchFor::Any,
        to: SearchTo::Hand,
        n: 1,
        kicked_n: None,
    };
    made_up(
        g,
        CardDef::spell("Test Tutor", "{0}", true, Ability::new(vec![], vec![search])),
    )
}

/// `p` casts a Test Tutor; whether the search offered any library card (it takes the first one).
fn tutor_finds(g: &mut Game, p: usize) -> bool {
    let t = tutor(g);
    let c = hand_def(g, p, t);
    let before = g.players[p].hand.len();
    let mut offered = false;
    act(g, Action::Cast(c));
    run(g, |g: &Game| {
        let l = g.legal_actions();
        let lib = l
            .iter()
            .copied()
            .find(|a| matches!(*a, Action::Pick(x) if g.objects[x.0 as usize].zone == Zone::Library));
        if let Some(a) = lib {
            offered = true;
            a
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[p].hand.len(), before - 1 + usize::from(offered));
    offered
}

/// Passes priority until `p` has it (with the stack as it is).
fn give_priority(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 20, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cmod2.on);
    let mut d = CardDef::creature("Test Seer", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.opponents_cant_search_own = true;
    let x = made_up(&mut g, d);
    put_def(&mut g, 1, x);
    assert!(g.w5cmod2.on);
}

// ---- library searches ----

fn lock_card(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Seer", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.opponents_cant_search_own = true;
    made_up(g, d)
}

#[test]
fn an_opponents_lock_stops_your_own_search_not_theirs() {
    // Four seats: the lock is seat 2's (not adjacent to seat 0).
    let mut g = game_with(4, 1);
    let l = lock_card(&mut g);
    put_def(&mut g, 2, l);
    assert!(
        !tutor_finds(&mut g, 0),
        "seat 0's own spell can't make seat 0 search"
    );
    assert!(
        g.w5cmod2.searched_turn[0] != g.turn,
        "a search that couldn't be made isn't one"
    );
    // The lock's controller searches freely.
    let mut g = game_at(4, 1, 2);
    let l = lock_card(&mut g);
    put_def(&mut g, 2, l);
    assert!(tutor_finds(&mut g, 2));
    assert_eq!(g.w5cmod2.searched_turn[2], g.turn);
}

#[test]
fn a_search_the_locks_controller_causes_still_happens() {
    // Seat 1 controls the lock and casts Path to Exile on seat 0's creature: seat 0 may search.
    let mut g = game_with(2, 1);
    let l = lock_card(&mut g);
    put_def(&mut g, 1, l);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let path = g.add_card(1, cid("Path to Exile"), Zone::Hand);
    give_priority(&mut g, 1);
    act(&mut g, Action::Cast(path));
    let mut offered = false;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bear))) {
            return Action::Target(Target::Object(bear));
        }
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        match l.iter().copied().find(|a| matches!(a, Action::Pick(_))) {
            Some(a) => {
                offered = true;
                a
            }
            None => l[0],
        }
    });
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert!(
        offered,
        "Path's controller made seat 0 search: Ashiok doesn't stop it"
    );
}

#[test]
fn no_searches_this_turn_stops_every_search_until_the_turn_ends() {
    let mut g = game_with(2, 1);
    let doubt = made_up(
        &mut g,
        sorcery(
            "Test Doubt",
            "{0}",
            vec![],
            vec![Effect::LaneW5cMod2(W5cMod2Effect::NoSearchesThisTurn)],
        ),
    );
    let c = hand_def(&mut g, 0, doubt);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(!tutor_finds(&mut g, 0));
    let mut g2 = g.clone();
    g2.start_turn(4, 1);
    while g2.step != Step::Main1 {
        act(&mut g2, Action::PassPriority);
    }
    assert!(tutor_finds(&mut g2, 1), "next turn, searching works again");
}

#[test]
fn the_alternative_cost_needs_an_opponent_to_have_searched_this_turn() {
    let mut g = game_with(4, 1);
    let mut d = CardDef::spell("Test Trap", "{5}", true, Ability::new(vec![], vec![]));
    d.alt_cost = Some((ManaCost::default(), 0));
    d.lp_pb.w5c_mod2.alt_cost_if_opponent_searched = true;
    let trap = made_up(&mut g, d);
    let c = hand_def(&mut g, 0, trap);
    assert!(!g.legal_actions().contains(&Action::CastAlternative(c)));
    // Seat 0's own search doesn't count.
    assert!(tutor_finds(&mut g, 0));
    assert!(!g.legal_actions().contains(&Action::CastAlternative(c)));
    // Seat 2 searches (on seat 0's turn, at instant speed).
    let t = tutor(&mut g);
    let x = hand_def(&mut g, 2, t);
    give_priority(&mut g, 2);
    act(&mut g, Action::Cast(x));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(g.w5cmod2.searched_turn[2], g.turn);
    assert!(g.legal_actions().contains(&Action::CastAlternative(c)));
}

// ---- nonbasic lands are Islands ----

fn islands_card(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Tide", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.nonbasic_lands_are_islands = true;
    made_up(g, d)
}

fn mana_of(g: &Game, p: usize, land: ObjId) -> Option<ManaSource> {
    g.mana_sources(p).into_iter().find(|e| e.0 == land).map(|e| e.1)
}

#[test]
fn nonbasic_lands_are_islands_with_blue_mana_and_the_newest_wins() {
    let mut g = game_with(2, 0);
    let vents = put(&mut g, 1, "Steam Vents");
    let wastes = put(&mut g, 1, "Wastes");
    let tide = islands_card(&mut g);
    put_def(&mut g, 0, tide);
    assert!(g.has_subtype(vents, "Island"));
    assert!(!g.has_subtype(vents, "Mountain"));
    assert_eq!(
        mana_of(&g, 1, vents),
        Some(ManaSource::of(&[bolt_core::Color::Blue]))
    );
    assert!(!g.has_subtype(wastes, "Island"), "basic lands keep their types");
    // A newer Blood Moon: Mountains.
    let moon = put(&mut g, 0, "Blood Moon");
    assert!(g.has_subtype(vents, "Mountain") && !g.has_subtype(vents, "Island"));
    assert_eq!(
        mana_of(&g, 1, vents),
        Some(ManaSource::of(&[bolt_core::Color::Red]))
    );
    // A newer one of these again: Islands.
    let tide2 = put_def(&mut g, 0, tide);
    assert!(g.has_subtype(vents, "Island"));
    g.objects[tide2.0 as usize].zone = Zone::Graveyard;
    g.battlefield.retain(|&x| x != tide2);
    assert!(g.has_subtype(vents, "Mountain"));
    let _ = moon;
}

// ---- counts ----

static COLORLESS_LANDS: W3cACount = W3cACount::W5cMod2(W5cMod2Count::OpponentLandsMakingColorless);

/// A {5}{R} creature that costs {1} less per land opponents control that could produce {C}, in
/// seat 0's hand; seat 0 has two Mountains. Whether it can be cast: the reduction is at least 4.
fn charmer(g: &mut Game) -> ObjId {
    let mut d = CardDef::creature("Test Charmer", "{5}{R}", 4, 4, Keywords::NONE);
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cMod2(&COLORLESS_LANDS), 1));
    let x = made_up(g, d);
    put(g, 0, "Mountain");
    put(g, 0, "Mountain");
    hand_def(g, 0, x)
}

fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().contains(&Action::Cast(c))
}

#[test]
fn a_cost_reduction_per_opponents_land_that_could_produce_colorless() {
    let mut g = game_with(4, 0);
    let c = charmer(&mut g);
    // Your own {C} lands don't count; a Steam Vents doesn't; Reflecting Pool without a {C} land
    // beside it doesn't.
    let mine = put(&mut g, 0, "Wastes");
    g.objects[mine.0 as usize].tapped = true; // (not paying for the test card)
    put(&mut g, 3, "Steam Vents");
    put(&mut g, 3, "Reflecting Pool");
    let w = put(&mut g, 2, "Wastes");
    g.objects[w.0 as usize].tapped = true; // tapped still could produce
    put(&mut g, 2, "Eldrazi Temple");
    put(&mut g, 2, "Ancient Tomb");
    assert!(!castable(&g, c), "3 of them: {{2}}{{R}} left, two Mountains");
    // Seat 2's Reflecting Pool counts through seat 2's Wastes.
    put(&mut g, 2, "Reflecting Pool");
    assert!(castable(&g, c));
}

#[test]
fn islands_dont_count_as_could_produce_colorless() {
    let mut g = game_with(2, 0);
    let c = charmer(&mut g);
    for name in ["Eldrazi Temple", "Ancient Tomb", "Urza's Tower", "Wastes"] {
        put(&mut g, 1, name);
    }
    assert!(castable(&g, c));
    let tide = islands_card(&mut g);
    put_def(&mut g, 0, tide);
    assert!(
        !castable(&g, c),
        "nonbasic ones are Islands with only {{T}}: Add {{U}}: one counts"
    );
}

#[test]
fn domain_counts_basic_land_types() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Brawler", "{1}", 0, 3, Keywords::NONE);
    d.subsystems.w3c_a.cda = Some((Some(W3cACount::W5cMod2(W5cMod2Count::Domain)), None));
    let x = made_up(&mut g, d);
    let b = put_def(&mut g, 0, x);
    assert_eq!((g.power(b), g.toughness(b)), (0, 3));
    put(&mut g, 0, "Steam Vents"); // Island Mountain
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    put(&mut g, 1, "Plains");
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
}

// ---- scope ----

#[test]
fn other_creatures_of_any_listed_type_get_it_once() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Matron", "{1}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Cat".into()];
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::W5cMod2OtherYourAnyOf(&["Cat", "Beast"]),
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::VIGILANCE,
        set_colors: None,
        becomes_land: false,
    });
    let x = made_up(&mut g, d);
    let m = put_def(&mut g, 0, x);
    let mut cb = CardDef::creature("Test Catbeast", "{1}", 2, 2, Keywords::NONE);
    cb.subtypes = vec!["Cat".into(), "Beast".into()];
    let cb = made_up(&mut g, cb);
    let both = put_def(&mut g, 0, cb);
    let theirs = put_def(&mut g, 1, cb);
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(both), g.toughness(both)), (3, 3), "once, not per type");
    assert!(g.keywords(both).has(Keywords::VIGILANCE));
    assert_eq!(g.power(m), 1, "not itself");
    assert_eq!(g.power(theirs), 2, "only yours");
    assert_eq!(g.power(bear), 2);
}

// ---- effects ----

#[test]
fn opponent_exiles_greatest_mana_value_their_choice_among_ties() {
    let mut g = game_with(4, 0);
    let opp = Filter {
        controller: bolt_core::effect::Controller::Opponent,
        ..Filter::PLAYER
    };
    let hunt = made_up(
        &mut g,
        sorcery(
            "Test Hunt",
            "{0}",
            vec![opp],
            vec![Effect::LaneW5cMod2(W5cMod2Effect::OpponentExilesGreatestMv(0))],
        ),
    );
    let a = put(&mut g, 2, "Colossal Dreadmaw"); // 6
    let b = put(&mut g, 2, "Colossal Dreadmaw");
    let small = put(&mut g, 2, "Grizzly Bears");
    let walker = put(&mut g, 2, "Karn, the Great Creator"); // 4
    g.objects[walker.0 as usize].loyalty = 5;
    let c = hand_def(&mut g, 0, hunt);
    act(&mut g, Action::Cast(c));
    let mut asked = None;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            return Action::Target(Target::Player(2));
        }
        if let Pending::Decide(p) = g.pending {
            asked = Some((p, l.clone()));
        }
        if l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else {
            l[0]
        }
    });
    let (p, offered) = asked.expect("asked");
    assert_eq!(p, 2, "the opponent chooses");
    assert_eq!(offered.len(), 2);
    assert!(offered.contains(&Action::Pick(a)) && offered.contains(&Action::Pick(b)));
    assert_eq!(zone(&g, b), Zone::Exile);
    assert_eq!(
        (zone(&g, a), zone(&g, small), zone(&g, walker)),
        (Zone::Battlefield, Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn a_dies_trigger_puts_the_card_on_the_bottom() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Rider", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Dies,
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cMod2(W5cMod2Effect::SourceFromGraveyardToBottom)],
        ),
    });
    let x = made_up(&mut g, d);
    let r = put_def(&mut g, 0, x);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(r));
        if l.contains(&t) {
            t
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, r), Zone::Library);
    assert_eq!(g.players[0].library[0], r, "the bottom");
}

#[test]
fn shuffle_source_and_graveyard_into_library() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Elixir", "{0}", 0, 1, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d.activated.push(bolt_core::Activated {
        mana: ManaCost::parse("{0}").unwrap(),
        tap: true,
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cMod2(
                W5cMod2Effect::ShuffleSourceAndGraveyardIntoLibrary,
            )],
        ),
        ..Default::default()
    });
    let x = made_up(&mut g, d);
    let e = put_def(&mut g, 0, x);
    let gy = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let theirs = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    let lib = g.players[0].library.len();
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, first);
    assert_eq!((zone(&g, e), zone(&g, gy)), (Zone::Library, Zone::Library));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib + 2);
}

// ---- batch 2+: statics, triggers and effects ----

fn lane(e: W5cMod2Effect) -> Effect {
    Effect::LaneW5cMod2(e)
}

/// Picks `want` when it's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn artifact(name: &str, effects: Vec<Effect>, targets: Vec<Filter>) -> CardDef {
    let mut d = CardDef::creature(name, "{0}", 0, 1, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d.activated.push(bolt_core::Activated {
        mana: ManaCost::parse("{0}").unwrap(),
        ability: Ability::new(targets, effects),
        ..Default::default()
    });
    d
}

#[test]
fn protection_from_colored_spells_not_colorless_ones() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Titan", "{1}", 5, 5, Keywords::NONE);
    d.lp_pb.w5c_mod2.protection_from_colored_spells = true;
    let x = made_up(&mut g, d);
    let t = put_def(&mut g, 1, x);
    let red = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(red));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Object(t))));
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Titan", "{1}", 5, 5, Keywords::NONE);
    d.lp_pb.w5c_mod2.protection_from_colored_spells = true;
    let x = made_up(&mut g, d);
    let t = put_def(&mut g, 1, x);
    let colorless = made_up(
        &mut g,
        sorcery(
            "Test Ray",
            "{1}",
            vec![Filter::CREATURE],
            vec![Effect::Destroy(0)],
        ),
    );
    let c = hand_def(&mut g, 0, colorless);
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::Target(Target::Object(t))]));
    assert_eq!(zone(&g, t), Zone::Graveyard, "a colorless spell");
}

#[test]
fn protection_from_colored_spells_not_from_a_colored_spells_cast_trigger() {
    let mut g = game_with(4, 1);
    let mut d = CardDef::creature("Test Titan", "{1}", 5, 5, Keywords::NONE);
    d.lp_pb.w5c_mod2.protection_from_colored_spells = true;
    let x = made_up(&mut g, d);
    let t = put_def(&mut g, 2, x);
    // A red creature spell: "When you cast this spell, it deals 3 damage to target creature."
    let mut c = CardDef::creature("Test Caster", "{R}", 1, 1, Keywords::NONE);
    c.colors = [false, false, false, true, false];
    let hit = Effect::Damage {
        amount: 3,
        kicked: None,
        to: bolt_core::effect::Recipient::Target(0),
    };
    c.triggers.push(Trigger {
        when: When::CastThisSpell,
        ability: Ability::new(vec![Filter::CREATURE], vec![hit]),
    });
    let y = made_up(&mut g, c);
    let h = hand_def(&mut g, 0, y);
    act(&mut g, Action::Cast(h));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.iter().any(|a| matches!(a, Action::Target(_))) {
            assert!(
                l.contains(&Action::Target(Target::Object(t))),
                "an ability can target it"
            );
            return Action::Target(Target::Object(t));
        }
        first(g)
    });
    assert_eq!(
        g.objects[t.0 as usize].damage, 3,
        "the trigger's damage isn't prevented"
    );
}

#[test]
fn spells_only_during_their_casters_own_turn() {
    let mut g = game_with(4, 1);
    let mut d = CardDef::creature("Test Monk", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.spells_only_own_turn = true;
    let x = made_up(&mut g, d);
    put_def(&mut g, 2, x);
    let mine = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let theirs = g.add_card(2, cid("Lightning Bolt"), Zone::Hand);
    assert!(
        g.legal_actions().contains(&Action::Cast(mine)),
        "the active player"
    );
    give_priority(&mut g, 2);
    assert!(
        !g.legal_actions().contains(&Action::Cast(theirs)),
        "even the static's controller"
    );
}

#[test]
fn a_delayed_dies_trigger_about_the_creatures_controller() {
    let mut g = game_with(4, 1);
    let later = Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 0 };
    let mut d = sorcery(
        "Test Sear",
        "{0}",
        vec![Filter::CREATURE],
        vec![later, Effect::Destroy(0)],
    );
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![lane(W5cMod2Effect::DamageAboutPlayer(3))]),
    });
    d.lp_pb.w5c_mod2.delayed_dies_about_controller = true;
    let x = made_up(&mut g, d);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand_def(&mut g, 0, x);
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::Target(Target::Object(bear))]));
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    assert_eq!(life, vec![40, 40, 37, 40]);
}

#[test]
fn reveal_top_land_and_reveal_until_land() {
    let mut g = game_with(4, 0);
    let top = lane(W5cMod2Effect::RevealTopLandToHand(Who::TargetPlayer(0)));
    let x = made_up(&mut g, artifact("Test Lens", vec![top], vec![Filter::PLAYER]));
    let a = put_def(&mut g, 0, x);
    let plains = *g.players[2].library.last().unwrap();
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Player(2))]));
    assert_eq!(zone(&g, plains), Zone::Hand);
    // Until a land: the nonlands above it and the land.
    let mut g = game_with(4, 0);
    let until = lane(W5cMod2Effect::RevealUntilLandToGraveyard(Who::TargetPlayer(0)));
    let x = made_up(&mut g, artifact("Test Drain", vec![until], vec![Filter::PLAYER]));
    let a = put_def(&mut g, 0, x);
    let bear = g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    let lib = g.players[2].library.len();
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Player(2))]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.players[2].library.len(), lib - 2);
    assert_eq!(g.players[2].graveyard.len(), 2);
}

#[test]
fn artifacts_become_base_creatures_until_end_of_turn() {
    let mut g = game_with(2, 0);
    let x = made_up(
        &mut g,
        artifact(
            "Test Forge",
            vec![lane(W5cMod2Effect::ArtifactsBecomeCreaturesEot(5, 5))],
            vec![],
        ),
    );
    let a = put_def(&mut g, 0, x);
    let bird = put(&mut g, 0, "Ornithopter");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, first);
    assert_eq!((g.power(a), g.toughness(a)), (5, 5));
    assert_eq!((g.power(bird), g.toughness(bird)), (5, 5));
}

#[test]
fn second_creature_spell_returns_the_card_from_its_graveyard() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Vine", "{9}", 4, 3, Keywords::NONE);
    d.lp_pb.w5c_mod2.returns_on_second_creature_spell = true;
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![lane(W5cMod2Effect::ReturnSourceFromGraveyard)]),
    });
    let x = made_up(&mut g, d);
    let v = g.add_card(0, x, Zone::Graveyard);
    for name in ["Memnite", "Ornithopter"] {
        let c = g.add_card(0, cid(name), Zone::Hand);
        act(&mut g, Action::Cast(c));
        run(&mut g, first);
    }
    assert_eq!(zone(&g, v), Zone::Battlefield);
}

#[test]
fn a_free_spell_triggers_about_its_caster() {
    let mut g = game_at(4, 1, 2);
    let mut d = CardDef::creature("Test Vortex", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.punishes_free_spells = true;
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![lane(W5cMod2Effect::DamageAboutPlayer(5))]),
    });
    let x = made_up(&mut g, d);
    put_def(&mut g, 0, x);
    let m = g.add_card(2, cid("Memnite"), Zone::Hand);
    act(&mut g, Action::Cast(m));
    run(&mut g, first);
    assert_eq!(g.players[2].life, 35);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn opponents_cant_gain_life_this_turn() {
    let mut g = game_with(4, 1);
    let x = made_up(
        &mut g,
        artifact(
            "Test Curse",
            vec![lane(W5cMod2Effect::OpponentsCantGainLifeThisTurn)],
            vec![],
        ),
    );
    let a = put_def(&mut g, 0, x);
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, first);
    let gain = vec![
        Effect::GainLife { who: Who::You, n: 4 },
        Effect::GainLife {
            who: Who::EachOpponent,
            n: 4,
        },
    ];
    let x = made_up(&mut g, artifact("Test Feast", gain, vec![]));
    let f = put_def(&mut g, 0, x);
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, first);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    assert_eq!(life, vec![44, 40, 40, 40]);
}

#[test]
fn uncast_creatures_are_exiled_for_the_rest_of_the_turn() {
    let mut g = game_with(2, 1);
    let x = made_up(
        &mut g,
        artifact(
            "Test Mist",
            vec![lane(W5cMod2Effect::ExileUncastCreaturesThisTurn)],
            vec![],
        ),
    );
    let a = put_def(&mut g, 0, x);
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, first);
    let dead = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    let r = g.add_card(0, cid("Reanimate"), Zone::Hand);
    act(&mut g, Action::Cast(r));
    run(&mut g, prefer(vec![Action::Target(Target::Object(dead))]));
    assert_eq!(zone(&g, dead), Zone::Exile, "put onto the battlefield, not cast");
    let cast = g.add_card(0, cid("Memnite"), Zone::Hand);
    act(&mut g, Action::Cast(cast));
    run(&mut g, first);
    assert_eq!(zone(&g, cast), Zone::Battlefield);
}

#[test]
fn shuffle_source_and_target_into_their_owners_libraries() {
    let mut g = game_with(4, 1);
    let x = made_up(
        &mut g,
        artifact(
            "Test Tide",
            vec![lane(W5cMod2Effect::ShuffleSourceAndTargetIntoLibraries(0))],
            vec![Filter::CREATURE],
        ),
    );
    let a = put_def(&mut g, 0, x);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let (l0, l2) = (g.players[0].library.len(), g.players[2].library.len());
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Object(bear))]));
    assert_eq!((zone(&g, a), zone(&g, bear)), (Zone::Library, Zone::Library));
    assert_eq!(
        (g.players[0].library.len(), g.players[2].library.len()),
        (l0 + 1, l2 + 1)
    );
}

#[test]
fn cards_exiled_with_the_source_count_while_it_stays() {
    let mut g = game_with(2, 1);
    let mut d = artifact(
        "Test Hearse",
        vec![Effect::ExileCardWithSource(0)],
        vec![bolt_core::Filter {
            players: false,
            creatures: false,
            planeswalkers: false,
            graveyard: Some(false),
            ..Filter::ANY
        }],
    );
    let count = W3cACount::W5cMod2(W5cMod2Count::ExiledWithSource);
    d.types.creature = true;
    d.subsystems.w3c_a.cda = Some((Some(count), Some(count)));
    let x = made_up(&mut g, d);
    let h = put_def(&mut g, 0, x);
    let gy = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Object(gy))]));
    assert_eq!(zone(&g, gy), Zone::Exile);
    assert_eq!(g.power(h), 1);
}

fn prison(g: &mut Game) -> usize {
    let mut d = artifact(
        "Test Prison",
        vec![lane(W5cMod2Effect::SacrificeSourceUnlessPayEnergy(1))],
        vec![],
    );
    d.activated[0].mana = ManaCost::parse("{0}").unwrap();
    made_up(g, d)
}

#[test]
fn sacrifice_unless_you_pay_energy() {
    for (energy, answer, kept, left) in [
        (1, Action::Yes, true, 0),
        (1, Action::No, false, 1),
        (0, Action::Yes, false, 0),
    ] {
        let mut g = game_with(2, 0);
        let x = prison(&mut g);
        let p = put_def(&mut g, 0, x);
        g.players[0].energy = energy;
        act(&mut g, Action::Activate(p, 0));
        run(&mut g, prefer(vec![answer]));
        assert_eq!(zone(&g, p) == Zone::Battlefield, kept, "{energy} {answer:?}");
        assert_eq!(g.players[0].energy, left);
    }
}

#[test]
fn the_last_mode_needs_a_permanent_card_into_your_graveyard_this_turn() {
    let mut g = game_with(2, 1);
    let mut d = sorcery("Test Collapse", "{0}", vec![], vec![]);
    d.spell = None;
    let gain = |n| Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n }]);
    d.modes = vec![gain(1), gain(2), gain(3)];
    d.lp_pb.w5c_mod2.last_mode_needs_descended = true;
    let x = made_up(&mut g, d);
    let c = hand_def(&mut g, 0, x);
    assert!(!g.legal_actions().contains(&Action::CastModal(c, 2)));
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 2)),
        "an instant isn't a permanent card"
    );
    let _ = bolt;
    let mine = put(&mut g, 0, "Memnite");
    let kill = made_up(
        &mut g,
        sorcery(
            "Test Kill",
            "{0}",
            vec![Filter::CREATURE],
            vec![Effect::Destroy(0)],
        ),
    );
    let k = hand_def(&mut g, 0, kill);
    act(&mut g, Action::Cast(k));
    run(&mut g, prefer(vec![Action::Target(Target::Object(mine))]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert!(g.legal_actions().contains(&Action::CastModal(c, 2)));
}

#[test]
fn may_sacrifice_a_subtype_then_a_reflexive_trigger() {
    let mut g = game_with(4, 0);
    let mut d = artifact("Test Altar", vec![], vec![]);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(
            vec![Filter::ANY],
            vec![Effect::Damage {
                amount: 3,
                kicked: None,
                to: bolt_core::effect::Recipient::Target(0),
            }],
        ),
    });
    d.activated[0].ability = Ability::new(
        vec![],
        vec![lane(W5cMod2Effect::MaySacrificeSubtypeThen {
            subtype: "Bear",
            trigger: 0,
        })],
    );
    let x = made_up(&mut g, d);
    let a = put_def(&mut g, 0, x);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Memnite");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(other)), "not a Bear");
        prefer(vec![Action::Pick(bear), Action::Target(Target::Player(2))])(g)
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.players[2].life, 37);
    // No: nothing happens.
    let mut g = game_with(4, 0);
    let mut d = artifact("Test Altar", vec![], vec![]);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(
            vec![Filter::ANY],
            vec![Effect::Damage {
                amount: 3,
                kicked: None,
                to: bolt_core::effect::Recipient::Target(0),
            }],
        ),
    });
    d.activated[0].ability = Ability::new(
        vec![],
        vec![lane(W5cMod2Effect::MaySacrificeSubtypeThen {
            subtype: "Bear",
            trigger: 0,
        })],
    );
    let x = made_up(&mut g, d);
    let a = put_def(&mut g, 0, x);
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, prefer(vec![Action::No]));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(g.players[2].life, 40);
}

#[test]
fn may_put_a_creature_card_of_a_subtype_from_hand() {
    let mut g = game_with(2, 0);
    let x = made_up(
        &mut g,
        artifact(
            "Test Den",
            vec![lane(W5cMod2Effect::MayPutSubtypeCreatureFromHand("Bear"))],
            vec![],
        ),
    );
    let a = put_def(&mut g, 0, x);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    let other = g.add_card(0, cid("Memnite"), Zone::Hand);
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        assert!(!g.legal_actions().contains(&Action::Pick(other)));
        prefer(vec![Action::Pick(bear)])(g)
    });
    assert_eq!((zone(&g, bear), zone(&g, other)), (Zone::Battlefield, Zone::Hand));
}

#[test]
fn a_creature_hits_any_other_target_then_is_sacrificed() {
    let mut g = game_with(4, 0);
    let other = bolt_core::Filter {
        w5c_mod2_other_than_first: true,
        ..Filter::ANY
    };
    let yours = Filter::CREATURE.controlled_by(bolt_core::effect::Controller::You);
    let burn = lane(W5cMod2Effect::SlotDamagesTargetThenSacrificeIt { from: 0, to: 1 });
    let x = made_up(
        &mut g,
        sorcery("Test Burn", "{0}", vec![yours, other], vec![burn]),
    );
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand_def(&mut g, 0, x);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert!(!g.legal_actions().contains(&Action::Target(Target::Object(bear))));
    run(&mut g, prefer(vec![Action::Target(Target::Player(2))]));
    assert_eq!(g.players[2].life, 38);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn a_spell_gains_a_leave_trigger_only_if_it_exiled_something() {
    for exile in [true, false] {
        let mut g = game_with(4, 1);
        let mut d = CardDef::creature("Test Thief", "{0}", 1, 1, Keywords::NONE);
        let draw = Effect::Draw {
            who: Who::TargetPlayer(0),
            n: 1,
        };
        let opp = Filter {
            controller: bolt_core::effect::Controller::Opponent,
            ..Filter::PLAYER
        };
        d.triggers.push(Trigger {
            when: When::Never,
            ability: Ability::new(vec![opp], vec![draw]),
        });
        let gains = lane(W5cMod2Effect::GainLeaveTriggerIfExiled { slot: 0, trigger: 0 });
        let mut cast = Ability::new(vec![Filter::CREATURE], vec![Effect::Exile(0), gains]);
        cast.min_targets = Some(0);
        d.triggers.push(Trigger {
            when: When::CastThisSpell,
            ability: cast,
        });
        let x = made_up(&mut g, d);
        let bear = put(&mut g, 2, "Grizzly Bears");
        let t = hand_def(&mut g, 0, x);
        act(&mut g, Action::Cast(t));
        let want = if exile {
            Action::Target(Target::Object(bear))
        } else {
            Action::No
        };
        run(&mut g, prefer(vec![want]));
        assert_eq!(zone(&g, t), Zone::Battlefield);
        let before = g.players[2].hand.len();
        let kill = made_up(
            &mut g,
            sorcery(
                "Test Kill",
                "{0}",
                vec![Filter::CREATURE],
                vec![Effect::Destroy(0)],
            ),
        );
        let k = hand_def(&mut g, 0, kill);
        act(&mut g, Action::Cast(k));
        run(
            &mut g,
            prefer(vec![
                Action::Target(Target::Object(t)),
                Action::Target(Target::Player(2)),
            ]),
        );
        assert_eq!(
            g.players[2].hand.len(),
            before + usize::from(exile),
            "exiled: {exile}"
        );
    }
}

#[test]
fn artifact_or_creature_cards_leaving_a_graveyard_trigger_once_per_batch_any_turn() {
    let mut g = game_at(2, 0, 1);
    let mut d = CardDef::creature("Test Watcher", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_mod2.artifact_or_creature_cards_leave_graveyard = Some(0);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let x = made_up(&mut g, d);
    put_def(&mut g, 0, x);
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    g.add_card(0, cid("Memnite"), Zone::Graveyard);
    let land = g.add_card(0, cid("Plains"), Zone::Graveyard);
    let wipe = made_up(
        &mut g,
        artifact(
            "Test Bomb",
            vec![Effect::ExileGraveyard {
                who: Who::TargetPlayer(0),
            }],
            vec![Filter::PLAYER],
        ),
    );
    let b = put_def(&mut g, 1, wipe);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Player(0))]));
    assert_eq!(zone(&g, land), Zone::Exile);
    assert_eq!(g.players[0].life, 41, "once, on the other player's turn");
}

#[test]
fn mill_then_take_an_artifact_creature_or_land() {
    let mut g = game_with(2, 0);
    let x = made_up(
        &mut g,
        artifact(
            "Test Insight",
            vec![lane(W5cMod2Effect::MillMayTakeArtifactCreatureOrLand(3))],
            vec![],
        ),
    );
    let a = put_def(&mut g, 0, x);
    let deep = g.add_card(0, cid("Memnite"), Zone::Library);
    let instant = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let _ = deep;
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(instant)));
        prefer(vec![Action::Pick(bear)])(g)
    });
    assert_eq!(
        (zone(&g, bear), zone(&g, instant), zone(&g, deep)),
        (Zone::Hand, Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn an_opening_hand_reveal_asks_in_seat_order_and_sets_up_the_trigger() {
    let plains = vec![cid("Plains"); 60];
    let mut g = Game::new(set("CMD").unwrap().defs.clone(), [&plains, &plains], 7, 0);
    g.auto_pass = false;
    let mut d = CardDef::creature("Test Chancellor", "{9}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 7 }]),
    });
    d.lp_pb.w5c_mod2.opening_hand_reveal = Some((0, bolt_core::W5cMod2Opening::GameFirstUpkeep));
    let x = made_up(&mut g, d);
    g.add_card(0, x, Zone::Hand);
    g.add_card(1, x, Zone::Hand);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    assert_eq!(g.pending, Pending::Decide(0), "the starting player first");
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Action::Yes);
    let start = g.players[1].life;
    let mut guard = 0;
    while !(g.turn == 1 && g.step == Step::Main1) {
        guard += 1;
        assert!(guard < 500);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[1].life, start + 7, "at the first upkeep (seat 0's)");
    assert_eq!(g.players[0].life, start);
}
