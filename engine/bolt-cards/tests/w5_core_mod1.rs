//! Push 5 core, lane mod1: exiled-instead by color, delirium attack requirements, same-name
//! searches, a target check, search kinds, each player's basic land search, a keyword choice, the
//! no-colored-mana cast trigger, damage by color, a hand look-and-bottom (bolt-core
//! game/w5c_mod1.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_mod1.rs. Helpers copied from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{
    Condition, Filter, Recipient, SearchFor, SearchTo, StaticCondition, Trigger, When, Who,
};
use bolt_core::game::w5c_small::W5cSmallKinds;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, W5cMod1Check, W5cMod1Effect, W5cMod1Search, W5cMod1When, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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

fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn lane(e: W5cMod1Effect) -> Effect {
    Effect::LaneW5cMod1(e)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// Casts made-up card `def` from `p`'s hand, answering targets with `want` and everything else
/// with `f`.
fn cast_def(
    g: &mut Game,
    p: usize,
    def: usize,
    want: Vec<Target>,
    mut f: impl FnMut(&Game) -> Action,
) -> ObjId {
    let c = g.add_card(p, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if let Some(a) = want.iter().map(|&t| Action::Target(t)).find(|a| l.contains(a)) {
            return a;
        }
        f(g)
    });
    c
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5cmod1.on);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5cmod1.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Sanctifier en-Vec"), Zone::Hand);
    assert!(g.w5cmod1.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Void Mirror"), Zone::Library);
    assert!(g.w5cmod1.on, "a trigger alone turns it on");
}

/// With the gate forced on and no lane text in play, the same game plays out the same.
#[test]
fn the_hooks_change_nothing_for_existing_cards() {
    let play = |on: bool| {
        let mut g = game_with(2, 2);
        g.w5cmod1.on = on;
        let hawk = put(&mut g, 1, "Vampire Nighthawk");
        let c = g.add_card(0, cid("Murder"), Zone::Hand);
        act(&mut g, Action::Cast(c));
        run(&mut g, |g: &Game| {
            if can(g, Action::Target(Target::Object(hawk))) {
                Action::Target(Target::Object(hawk))
            } else {
                first(g)
            }
        });
        let m = g.add_card(0, cid("Memnite"), Zone::Hand);
        act(&mut g, Action::Cast(m));
        run(&mut g, first);
        (
            zone(&g, hawk),
            zone(&g, c),
            zone(&g, m),
            g.players[0].life,
            g.players[1].life,
        )
    };
    assert_eq!(play(false), play(true));
    assert_eq!(play(true).0, Zone::Graveyard);
}

// ---- exiled instead, by color ----

#[test]
fn a_permanent_with_exile_colors_instead_exiles_objects_of_those_colors() {
    let mut g = game_with(2, 8); // four Murders' {B}{B}
    let mut d = CardDef::creature("Green Warden", "{G}", 1, 1, Keywords::NONE);
    d.colors = [false, false, false, false, true];
    d.lp_pb.w5c_mod1.exile_colors_instead = 1 << 4; // green
    let def = made_up(&mut g, d);
    g.w5cmod1.on = true;
    let warden = put_def(&mut g, 1, def);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hawk = put(&mut g, 0, "Vampire Nighthawk");
    let murder = |g: &mut Game, x: ObjId| {
        let c = g.add_card(0, cid("Murder"), Zone::Hand);
        act(g, Action::Cast(c));
        run(g, |g: &Game| {
            if can(g, Action::Target(Target::Object(x))) {
                Action::Target(Target::Object(x))
            } else {
                first(g)
            }
        });
    };
    murder(&mut g, bears);
    murder(&mut g, hawk);
    assert_eq!(zone(&g, bears), Zone::Exile, "green, whoever controls it");
    assert_eq!(zone(&g, hawk), Zone::Graveyard);
    // Gone, it stops.
    murder(&mut g, warden);
    assert_eq!(zone(&g, warden), Zone::Exile, "itself green: exiled as it leaves");
    let elves = put(&mut g, 0, "Llanowar Elves");
    murder(&mut g, elves);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
}

// ---- attacks each combat if able ----

#[test]
fn attacks_if_delirium_is_a_requirement_only_with_four_card_types() {
    let mk = |types: &[&str]| {
        let mut g = game_with(2, 1);
        let mut d = CardDef::creature("Delirious Brute", "{R}", 2, 2, Keywords::NONE);
        d.lp_pb.w5c_mod1.attacks_if_delirium = true;
        let def = made_up(&mut g, d);
        g.w5cmod1.on = true;
        let brute = put_def(&mut g, 0, def);
        for t in types {
            g.add_card(0, cid(t), Zone::Graveyard);
        }
        let mut guard = 0;
        while g.pending != Pending::DeclareAttackers(0) {
            guard += 1;
            assert!(guard < 50);
            act(&mut g, Action::PassPriority);
        }
        (g, brute)
    };
    let (g, _) = mk(&["Plains", "Grizzly Bears", "Lightning Bolt"]);
    assert!(can(&g, Action::FinishAttacks), "three card types");
    let (g, brute) = mk(&["Plains", "Grizzly Bears", "Lightning Bolt", "Mind Stone"]);
    assert!(!can(&g, Action::FinishAttacks), "four card types");
    assert!(can(&g, Action::Attack(brute)));
    // An opponent's graveyard doesn't count.
    let (mut g, _) = mk(&[]);
    for t in ["Plains", "Grizzly Bears", "Lightning Bolt", "Mind Stone"] {
        g.add_card(1, cid(t), Zone::Graveyard);
    }
    assert!(can(&g, Action::FinishAttacks));
}

// ---- a target check ----

#[test]
fn not_basic_land_card_rejects_only_basic_lands() {
    let mut g = game_with(2, 1);
    let f = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        w5c_mod1: W5cMod1Check::NotBasicLandCard,
        ..Filter::ANY
    };
    let def = made_up(
        &mut g,
        sorcery("Picky Eraser", "{1}", vec![f], vec![Effect::Exile(0)]),
    );
    let (plains, field, bolt) = (
        g.add_card(1, cid("Plains"), Zone::Graveyard),
        g.add_card(1, cid("Field of Ruin"), Zone::Graveyard),
        g.add_card(1, cid("Lightning Bolt"), Zone::Graveyard),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&field) && t.contains(&bolt) && !t.contains(&plains));
}

// ---- search kinds ----

#[test]
fn search_kinds_find_instants_flash_and_cheap_kinds() {
    let mut g = game_with(2, 1);
    let found = |g: &mut Game, what: W5cMod1Search| -> Vec<ObjId> {
        let find = Effect::Search {
            what: SearchFor::W5cMod1(what),
            to: SearchTo::Hand,
            n: 1,
            kicked_n: None,
        };
        let def = made_up(g, sorcery("Seeker", "{0}", vec![], vec![find]));
        let c = g.add_card(0, def, Zone::Hand);
        act(g, Action::Cast(c));
        let mut seen = Vec::new();
        run(g, |g: &Game| {
            if let Some(Decision::Search { .. }) = &g.decision {
                seen = picks(g);
                return Action::No;
            }
            first(g)
        });
        seen.sort();
        seen
    };
    let opt = g.add_card(0, cid("Opt"), Zone::Library);
    let snap = g.add_card(0, cid("Snapcaster Mage"), Zone::Library);
    let memnite = g.add_card(0, cid("Memnite"), Zone::Library);
    let pacifism = g.add_card(0, cid("Pacifism"), Zone::Library);
    let mut want = vec![opt, snap];
    want.sort();
    assert_eq!(found(&mut g, W5cMod1Search::InstantOrFlash), want);
    let kinds = W5cSmallKinds {
        artifact: true,
        enchantment: true,
        ..W5cSmallKinds::default()
    };
    assert_eq!(
        found(&mut g, W5cMod1Search::KindsMvAtMost(kinds, 1)),
        vec![memnite]
    );
    let mut want = vec![memnite, pacifism];
    want.sort();
    assert_eq!(found(&mut g, W5cMod1Search::KindsMvAtMost(kinds, 2)), want);
}

// ---- each player searches ----

#[test]
fn each_player_searches_for_one_basic_in_turn_order() {
    let mut g = game_with(3, 0);
    g.start_turn(4, 1); // seat 1 is active
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    let effects = (0..4u8)
        .map(|k| lane(W5cMod1Effect::EachPlayerSearchesBasicLand(k)))
        .collect();
    let def = made_up(&mut g, sorcery("Land Grant For All", "{0}", vec![], effects));
    let mut order = Vec::new();
    cast_def(&mut g, 1, def, vec![], |g: &Game| {
        if let Some(Decision::Search { left, .. }) = &g.decision {
            assert_eq!(*left, 1);
            if let Pending::Decide(q) = g.pending {
                order.push(q);
            }
            return picks(g).first().map_or(Action::No, |&c| Action::Pick(c));
        }
        first(g)
    });
    assert_eq!(order, vec![1, 2, 0], "from the active player");
    for p in 0..3 {
        assert_eq!(
            g.permanents(p).filter(|&x| g.def_of(x).name == "Plains").count(),
            1
        );
    }
}

// ---- a keyword choice ----

#[test]
fn keyword_choice_grants_the_chosen_one_until_end_of_turn() {
    for (answer, has, hasnt) in [
        (Action::Mode(0), Keywords::FLYING, Keywords::TRAMPLE),
        (Action::Mode(1), Keywords::TRAMPLE, Keywords::FLYING),
    ] {
        let mut g = game_with(2, 1);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let e = W5cMod1Effect::KeywordChoice {
            slot: 0,
            a: Keywords::FLYING,
            b: Keywords::TRAMPLE,
        };
        let def = made_up(
            &mut g,
            sorcery("Pick a Trick", "{0}", vec![Filter::CREATURE], vec![lane(e)]),
        );
        cast_def(&mut g, 0, def, vec![Target::Object(bears)], |g: &Game| {
            assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
            assert_eq!(g.pending, Pending::Decide(0), "the controller chooses");
            answer
        });
        assert!(g.keywords(bears).has(has) && !g.keywords(bears).has(hasnt));
    }
}

// ---- the no-colored-mana cast trigger ----

#[test]
fn the_no_colored_mana_trigger_fires_only_without_colored_mana_and_counters() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Wastes");
        put(&mut g, 0, "Forest");
    }
    let mut d = CardDef::creature("Mirror Gremlin", "{2}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cMod1(W5cMod1When::AnyPlayerCastsNoColoredMana),
        ability: Ability::new(vec![], vec![lane(W5cMod1Effect::CounterExtraIfNoColoredMana)]),
    });
    let def = made_up(&mut g, d);
    g.w5cmod1.on = true;
    put_def(&mut g, 1, def); // the opponent's: "a player"
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Hand);
    act(&mut g, Action::Cast(bears));
    assert!(
        g.triggered.is_empty() && g.items.len() == 1,
        "green spent: no trigger"
    );
    run(&mut g, first);
    let m = g.add_card(0, cid("Memnite"), Zone::Hand);
    act(&mut g, Action::Cast(m));
    assert_eq!(g.triggered.len() + g.items.len(), 2, "the trigger waits");
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, m), Zone::Graveyard);
}

// ---- damage by color ----

#[test]
fn damage_more_if_colors_reads_the_targets_colors() {
    let mut g = game_with(2, 1);
    let e = W5cMod1Effect::DamageMoreIfColors {
        slot: 0,
        base: 1,
        more: 3,
        colors: 1 << 4,
    };
    let def = made_up(
        &mut g,
        sorcery("Green Seeker", "{0}", vec![Filter::CREATURE], vec![lane(e)]),
    );
    let (bears, hawk) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Vampire Nighthawk"),
    );
    cast_def(&mut g, 0, def, vec![Target::Object(bears)], first);
    assert_eq!(zone(&g, bears), Zone::Graveyard, "green: 3");
    cast_def(&mut g, 0, def, vec![Target::Object(hawk)], first);
    assert_eq!(g.objects[hawk.0 as usize].damage, 1);
}

// ---- a hand look-and-bottom ----

#[test]
fn choose_nonland_to_bottom_works_on_your_own_hand_too() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        sorcery(
            "Mirror Look",
            "{0}",
            vec![Filter::PLAYER],
            vec![lane(W5cMod1Effect::ChooseNonlandToBottomTheyDraw(0))],
        ),
    );
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    let n = g.players[0].hand.len();
    cast_def(&mut g, 0, def, vec![Target::Player(0)], |g: &Game| {
        if picks(g).contains(&bolt) {
            Action::Pick(bolt)
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].library[0], bolt);
    assert_eq!(
        g.players[0].hand.len(),
        n,
        "the spell left, a card was drawn, the Bolt left"
    );
    // A hand with only lands asks nothing.
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        sorcery(
            "Mirror Look",
            "{0}",
            vec![Filter::PLAYER],
            vec![lane(W5cMod1Effect::ChooseNonlandToBottomTheyDraw(0))],
        ),
    );
    g.players[1].hand.clear();
    g.add_card(1, cid("Plains"), Zone::Hand);
    cast_def(&mut g, 0, def, vec![Target::Player(1)], |g: &Game| {
        panic!("asked {:?}", g.decision);
    });
}

// ---- +1/+1 counters on a player's creatures ----

#[test]
fn plus_counter_each_creature_of_player_counts_only_that_player() {
    let mut g = game_with(3, 1);
    let (a, b) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let def = made_up(
        &mut g,
        sorcery(
            "Rally One",
            "{0}",
            vec![Filter::PLAYER],
            vec![lane(W5cMod1Effect::PlusCounterEachCreatureOfPlayer(0))],
        ),
    );
    cast_def(&mut g, 0, def, vec![Target::Player(2)], first);
    assert_eq!((g.power(a), g.power(b)), (3, 2));
}

// ---- same-name searches ----

fn eraser(g: &mut Game) -> usize {
    let f = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        ..Filter::ANY
    };
    made_up(
        g,
        sorcery(
            "Name Eraser",
            "{0}",
            vec![f],
            vec![lane(W5cMod1Effect::ExileSameNameFromGraveyardHandLibrary(0))],
        ),
    )
}

#[test]
fn same_name_exile_offers_every_zone_and_exiles_together_at_the_end() {
    let mut g = game_with(2, 1);
    let def = eraser(&mut g);
    let t = g.add_card(1, cid("Opt"), Zone::Graveyard);
    let h = g.add_card(1, cid("Opt"), Zone::Hand);
    let l = g.add_card(1, cid("Opt"), Zone::Library);
    let mine = g.add_card(0, cid("Opt"), Zone::Library);
    let mut rounds = Vec::new();
    cast_def(&mut g, 0, def, vec![Target::Object(t)], |g: &Game| {
        let p = picks(g);
        rounds.push(p.clone());
        // Nothing is exiled until the search ends.
        assert!([t, h, l].iter().all(|&x| zone(g, x) != Zone::Exile));
        match p.first() {
            Some(&x) => Action::Pick(x),
            None => first(g),
        }
    });
    assert_eq!(rounds.iter().map(|r| r.len()).collect::<Vec<_>>(), vec![3, 2, 1]);
    assert!(!rounds[0].contains(&mine), "only the owner's zones");
    for x in [t, h, l] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    assert_eq!(g.w5cmod1.search.as_ref().map(|s| s.chosen.len()), None, "done");
}

#[test]
fn a_chosen_card_keeps_its_identity_while_the_search_goes_on() {
    let mut g = game_with(2, 1);
    let def = eraser(&mut g);
    let t = g.add_card(1, cid("Opt"), Zone::Graveyard);
    let h = g.add_card(1, cid("Opt"), Zone::Hand);
    let _l = g.add_card(1, cid("Opt"), Zone::Library);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if can(g, Action::Pick(h)) {
            return Action::Pick(h);
        }
        if can(g, Action::Target(Target::Object(t))) {
            return Action::Target(Target::Object(t));
        }
        if g.decision.is_some() {
            // Mid-search, seat 0 to choose: determinize keeps the chosen hand card an Opt.
            for seed in 0..20 {
                let mut d = g.clone();
                d.determinize(0, seed);
                assert_eq!(d.def_of(h).name, "Opt");
            }
            return Action::No;
        }
        first(g)
    });
    assert_eq!(zone(&g, h), Zone::Exile);
}

#[test]
fn counter_same_name_exile_draws_for_each_card_from_the_hand() {
    let mut g = game_with(2, 2);
    let f = Filter {
        spell_instant_or_sorcery: true,
        players: false,
        creatures: false,
        planeswalkers: false,
        spells: true,
        ..Filter::ANY
    };
    let def = made_up(
        &mut g,
        CardDef::spell(
            "Name Counter",
            "{0}",
            true,
            Ability::new(
                vec![f],
                vec![lane(W5cMod1Effect::CounterExileSameNameFromGraveyardHandLibrary(
                    0,
                ))],
            ),
        ),
    );
    let opt = g.add_card(0, cid("Opt"), Zone::Hand);
    let h1 = g.add_card(0, cid("Opt"), Zone::Hand);
    let h2 = g.add_card(0, cid("Opt"), Zone::Hand);
    act(&mut g, Action::Cast(opt));
    let mut guard = 0;
    while g.pending != Pending::Priority(1) {
        guard += 1;
        assert!(guard < 10);
        act(&mut g, Action::PassPriority);
    }
    let n = g.players[0].hand.len();
    let c = g.add_card(1, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if can(g, Action::Target(Target::Object(opt))) {
            return Action::Target(Target::Object(opt));
        }
        match picks(g).first() {
            Some(&x) => Action::Pick(x),
            None => first(g),
        }
    });
    for x in [opt, h1, h2] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    assert_eq!(g.players[0].hand.len(), n, "two exiled from the hand, two drawn");
}
